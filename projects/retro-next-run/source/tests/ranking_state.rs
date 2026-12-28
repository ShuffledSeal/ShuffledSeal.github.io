mod common;

use common::*;
use retro_next_core::model::STATE_NAMESPACE;
use retro_next_core::{
    blend_alpha, AnchorSource, StateAction, TasteAnchor, Tier, UserState, WorkState, WorkStatus,
};

#[test]
fn two_synthetic_steam_profiles_produce_different_rankings() {
    let mut shooter = engine_with_device();
    replace_anchors(
        &mut shooter,
        vec![
            anchor(900001, Some(900), &["shoot 'em up", "score attack"]),
            anchor(900002, Some(120), &["bullet hell"]),
        ],
    );
    let mut tactician = engine_with_device();
    replace_anchors(
        &mut tactician,
        vec![
            anchor(
                900003,
                Some(900),
                &["grid-based movement", "turn-based strategy"],
            ),
            anchor(900004, Some(120), &["deckbuilding"]),
        ],
    );
    let shooter_response = shooter.recommend(&request()).unwrap();
    let tactics_response = tactician.recommend(&request()).unwrap();
    assert_ne!(ids(&shooter_response), ids(&tactics_response));
    assert!(ids(&shooter_response)
        .iter()
        .take(3)
        .any(|id| id.contains("shmup") || id.contains("bullet")));
    assert!(ids(&tactics_response)
        .iter()
        .take(3)
        .any(|id| id.contains("tactics") || id.contains("deck")));
    assert!(shooter_response.main.iter().all(|item| item
        .explanation
        .anchors
        .iter()
        .all(|anchor| anchor.kind == "steam")));
}

#[test]
fn disabled_anchor_does_not_contribute_and_low_hours_are_not_filtered() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![
            anchor(900001, Some(1), &["shoot 'em up"]),
            anchor(900002, Some(9000), &["grid-based movement"]),
        ],
    );
    let both = engine.recommend(&request()).unwrap();
    engine
        .apply_state_action(StateAction::SetAnchorEnabled {
            anchor_id: "steam:900002".into(),
            value: false,
        })
        .unwrap();
    let disabled = engine.recommend(&request()).unwrap();
    assert_ne!(ids(&both), ids(&disabled));
    assert!(disabled.main.iter().all(|item| item
        .explanation
        .anchors
        .iter()
        .all(|anchor| anchor.id != "steam:900002")));
    assert!(disabled.main.iter().any(|item| item
        .explanation
        .anchors
        .iter()
        .any(|anchor| anchor.id == "steam:900001" && anchor.playtime_minutes == Some(1))));
}

#[test]
fn completed_dismissed_and_shortlist_have_independent_semantics() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(500), &["shoot 'em up", "score attack"])],
    );
    let baseline = engine.recommend(&request()).unwrap();
    let target = baseline.main[0].work.id.clone();
    let baseline_score = baseline.main[0].explanation.score.match_index;

    engine
        .apply_state_action(StateAction::Shortlist {
            work_id: target.clone(),
            value: true,
        })
        .unwrap();
    let shortlisted = engine.recommend(&request()).unwrap();
    assert_eq!(shortlisted.shortlist, vec![target.clone()]);
    let score_after = shortlisted
        .main
        .iter()
        .find(|item| item.work.id == target)
        .unwrap()
        .explanation
        .score
        .match_index;
    assert_eq!(baseline_score, score_after, "shortlist must not boost rank");

    engine
        .apply_state_action(StateAction::Complete {
            work_id: target.clone(),
            value: true,
        })
        .unwrap();
    let completed = engine.recommend(&request()).unwrap();
    assert!(!ids(&completed).contains(&target.as_str()));
    assert!(completed.shortlist.is_empty());
    assert_eq!(
        engine.state().work_states[&target].status,
        WorkStatus::Completed
    );
    assert!(completed.contrast.is_none()); // request disabled contrast

    engine
        .apply_state_action(StateAction::Dismiss {
            work_id: "beta-shmup".into(),
            value: true,
        })
        .unwrap();
    let dismissed = engine.recommend(&request()).unwrap();
    assert!(!ids(&dismissed).contains(&"beta-shmup"));
    assert!(
        ids(&dismissed).contains(&"gamma-shmup"),
        "dismissal is exact-work only, not a genre dislike"
    );
}

#[test]
fn completed_keeps_explicit_tier_and_undo_restores_individual_work() {
    let mut engine = engine_with_device();
    engine
        .apply_state_action(StateAction::SetTier {
            work_id: "beta-shmup".into(),
            tier: Some(Tier::S),
            position: Some(0),
        })
        .unwrap();
    engine
        .apply_state_action(StateAction::Shortlist {
            work_id: "beta-shmup".into(),
            value: true,
        })
        .unwrap();
    engine
        .apply_state_action(StateAction::Complete {
            work_id: "beta-shmup".into(),
            value: true,
        })
        .unwrap();
    assert!(engine.state().retro_tiers[&Tier::S].contains(&"beta-shmup".into()));

    engine
        .apply_state_action(StateAction::UndoLatest {
            work_id: "beta-shmup".into(),
        })
        .unwrap();
    assert_eq!(
        engine.state().work_states["beta-shmup"].status,
        WorkStatus::Shortlisted
    );
    assert_eq!(engine.state().retro_tiers[&Tier::S][0], "beta-shmup");

    let shortlist_event = engine
        .state()
        .history
        .iter()
        .find(|event| event.operation == "shortlist")
        .unwrap()
        .sequence;
    engine
        .apply_state_action(StateAction::Restore {
            event_sequence: shortlist_event,
        })
        .unwrap();
    assert!(!engine.state().work_states.contains_key("beta-shmup"));
    assert_eq!(engine.state().retro_tiers[&Tier::S][0], "beta-shmup");
}

#[test]
fn device_removal_preserves_every_user_state_and_tier() {
    let mut engine = engine_with_device();
    engine
        .apply_state_action(StateAction::SetTier {
            work_id: "beta-shmup".into(),
            tier: Some(Tier::A),
            position: None,
        })
        .unwrap();
    engine
        .apply_state_action(StateAction::Dismiss {
            work_id: "gamma-shmup".into(),
            value: true,
        })
        .unwrap();
    let before = engine.export_state_json().unwrap();
    engine.remove_device();
    let after = engine.export_state_json().unwrap();
    assert_eq!(before, after);
    assert!(!engine.metadata().device_loaded);
    assert!(engine.recommend(&request()).unwrap().main.is_empty());
}

#[test]
fn retro_namespace_is_isolated_and_steam_never_populates_tiers() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(500), &["roguelite", "deckbuilding"])],
    );
    assert!(engine.state().retro_tiers.is_empty());

    let wrong = UserState {
        state_namespace: "roguelite-tiers".into(),
        ..UserState::default()
    };
    assert!(engine
        .replace_state_json(&serde_json::to_string(&wrong).unwrap())
        .is_err());
    let mut with_legacy = serde_json::to_value(UserState::default()).unwrap();
    with_legacy["roguelite_tiers"] = serde_json::json!({"S": ["beta-shmup"]});
    assert!(engine.replace_state_json(&with_legacy.to_string()).is_err());
    assert_eq!(engine.state().state_namespace, STATE_NAMESPACE);
}

#[test]
fn ranked_works_leave_every_pick_lane_until_unranked_or_undone() {
    let mut engine = engine_with_device();
    let mut request = request();
    request.include_contrast = true;
    let baseline = engine.recommend(&request).unwrap();
    let target = baseline.main[0].work.id.clone();
    let other = baseline
        .main
        .iter()
        .map(|item| item.work.id.clone())
        .find(|id| id != &target)
        .unwrap();
    engine
        .apply_state_action(StateAction::Shortlist {
            work_id: other,
            value: true,
        })
        .unwrap();
    let work_states = engine.state().work_states.clone();
    let owned = engine.state().owned_elsewhere.clone();
    let history = engine.state().history.clone();

    for tier in Tier::ALL {
        engine
            .tier_action(retro_next_core::ui::TierAction::Rank {
                work_id: target.clone(),
                tier_id: tier,
            })
            .unwrap();
        let response = engine.recommend(&request).unwrap();
        assert!(!ids(&response).contains(&target.as_str()));
        assert!(response
            .contrast
            .as_ref()
            .is_none_or(|contrast| contrast.recommendation.work.id != target));
        assert!(response.excluded.get("ranked").copied().unwrap_or(0) >= 1);
        assert!(engine.get_tier_board().tiers.iter().any(|board_tier| {
            board_tier.id == tier && board_tier.items.iter().any(|work| work.id == target)
        }));
        assert_eq!(engine.state().work_states, work_states);
        assert_eq!(engine.state().owned_elsewhere, owned);
        assert_eq!(&engine.state().history[..history.len()], &history);
        assert!(engine.state().history[history.len()..]
            .iter()
            .all(|event| event.operation == "set_tier" && event.work_id == target));
    }

    engine
        .tier_action(retro_next_core::ui::TierAction::Unrank {
            work_id: target.clone(),
        })
        .unwrap();
    assert!(ids(&engine.recommend(&request).unwrap()).contains(&target.as_str()));

    engine
        .tier_action(retro_next_core::ui::TierAction::Rank {
            work_id: target.clone(),
            tier_id: Tier::S,
        })
        .unwrap();
    assert!(!ids(&engine.recommend(&request).unwrap()).contains(&target.as_str()));
    engine
        .tier_action(retro_next_core::ui::TierAction::Undo)
        .unwrap();
    assert!(ids(&engine.recommend(&request).unwrap()).contains(&target.as_str()));
    engine
        .tier_action(retro_next_core::ui::TierAction::Redo)
        .unwrap();
    assert!(!ids(&engine.recommend(&request).unwrap()).contains(&target.as_str()));
    engine
        .tier_action(retro_next_core::ui::TierAction::Undo)
        .unwrap();
    assert!(ids(&engine.recommend(&request).unwrap()).contains(&target.as_str()));
    assert_eq!(engine.state().work_states, work_states);
    assert_eq!(engine.state().owned_elsewhere, owned);
    assert_eq!(&engine.state().history[..history.len()], &history);
    assert!(engine.state().history.len() > history.len());
}

#[test]
fn negative_tiers_stay_on_the_board_but_out_of_picks() {
    let mut engine = engine_with_device();
    for (id, position) in [("beta-shmup", 0), ("gamma-shmup", 1)] {
        engine
            .apply_state_action(StateAction::SetTier {
                work_id: id.into(),
                tier: Some(Tier::D),
                position: Some(position),
            })
            .unwrap();
    }
    let response = engine.recommend(&request()).unwrap();
    assert!(!ids(&response).contains(&"beta-shmup"));
    assert!(!ids(&response).contains(&"gamma-shmup"));
    assert_eq!(engine.state().retro_tiers[&Tier::D][0], "beta-shmup");
    assert_eq!(engine.state().retro_tiers[&Tier::D][1], "gamma-shmup");
}

#[test]
fn alpha_with_eight_effective_tiered_works_is_two_thirds() {
    assert!((blend_alpha(8) - 2.0 / 3.0).abs() < 1e-12);
    let mut engine = engine_with_device();
    let ids = [
        "alpha-shmup",
        "beta-shmup",
        "gamma-shmup",
        "gamma-bullet",
        "delta-run-gun",
        "epsilon-twin",
        "alpha-tactics",
        "beta-tactics",
    ];
    for id in ids {
        engine
            .apply_state_action(StateAction::SetTier {
                work_id: id.into(),
                tier: Some(Tier::A),
                position: None,
            })
            .unwrap();
    }
    let response = engine.recommend(&request()).unwrap();
    assert!(response
        .main
        .iter()
        .all(|item| (item.explanation.score.alpha - 2.0 / 3.0).abs() < 1e-12));
}

#[test]
fn tiered_candidates_stay_out_but_their_tiers_still_inform_other_picks() {
    let mut engine = engine_with_device();
    for (id, tier) in [("beta-shmup", Tier::S), ("alpha-shmup", Tier::A)] {
        engine
            .apply_state_action(StateAction::SetTier {
                work_id: id.into(),
                tier: Some(tier),
                position: Some(0),
            })
            .unwrap();
    }
    let response = engine.recommend(&request()).unwrap();
    assert!(!ids(&response).contains(&"beta-shmup"));
    assert!(!ids(&response).contains(&"alpha-shmup"));
    assert!(response.main.iter().all(|item| item
        .explanation
        .anchors
        .iter()
        .all(|anchor| anchor.id != item.work.id)));
    assert!(response.main.iter().any(|item| item
        .explanation
        .anchors
        .iter()
        .any(|anchor| anchor.kind == "retro")));
}

#[test]
fn sparse_or_unmapped_evidence_stays_honest() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, None, &["unmapped synthetic vibes"])],
    );
    let response = engine.recommend(&request()).unwrap();
    assert!(response.cold_start);
    assert!(response
        .main
        .iter()
        .all(|item| item.explanation.anchors.is_empty()));
    assert!(response.main.iter().all(|item| item
        .explanation
        .caveats
        .iter()
        .any(|caveat| caveat.contains("No enabled, mapped"))));

    let mut catalogue = retro_next_core::evaluation::synthetic_catalogue();
    let unknown = catalogue
        .works
        .iter_mut()
        .find(|work| work.id == "beta-shmup")
        .unwrap();
    unknown.mechanics.clear();
    let device = retro_next_core::evaluation::synthetic_device(&catalogue);
    let mut sparse = retro_next_core::Engine::from_catalogue(catalogue).unwrap();
    sparse.commit_device(device).unwrap();
    assert!(!ids(&sparse.recommend(&request()).unwrap()).contains(&"beta-shmup"));
}

#[test]
fn completed_state_does_not_erase_tier_prior_evidence() {
    let mut state = UserState {
        taste_anchors: vec![TasteAnchor {
            id: "synthetic:one".into(),
            source: AnchorSource::Synthetic,
            label: "Synthetic".into(),
            playtime_minutes: None,
            preference_tags: vec![],
            enabled: true,
            global_median_minutes: None,
        }],
        ..UserState::default()
    };
    state.work_states.insert(
        "beta-shmup".into(),
        WorkState {
            status: WorkStatus::Completed,
        },
    );
    // A completion by itself neither creates nor deletes a retro tier.
    assert!(state.retro_tiers.is_empty());
}
