mod common;

use common::*;
use retro_next_core::evaluation::synthetic_catalogue;
use retro_next_core::scanner::{normalize_title, resolve_snapshot};
use retro_next_core::ui::*;
use retro_next_core::{
    DeviceSnapshot, DeviceSystem, DeviceTitle, Engine, Mood, RequestKind, Tier, WorkKind,
    LOCAL_BACKUP_KIND, RETRO_TIER_BACKUP_KIND, STATE_NAMESPACE,
};
use std::collections::BTreeMap;

fn scanner_for(catalogue: &retro_next_core::Catalogue, ids: &[&str]) -> DeviceSnapshot {
    let mut titles = Vec::new();
    let mut systems = BTreeMap::new();
    for (index, id) in ids.iter().enumerate() {
        let work = catalogue.works.iter().find(|work| &work.id == id).unwrap();
        let system = work.releases[0].platform.clone();
        systems.insert(
            system.clone(),
            DeviceSystem {
                name: system.clone(),
                source_root: system.clone(),
                files: 1,
                extensions: BTreeMap::from([(".zip".into(), 1)]),
            },
        );
        titles.push(DeviceTitle {
            id: format!("scan-{index}"),
            title: work.title.clone(),
            original_filename: format!("{} (Synthetic).zip", work.title),
            system,
            extension: ".zip".into(),
            relative_path: format!("synthetic/{index}.zip"),
            title_source: "filename".into(),
            metadata: serde_json::json!({
                "title_key": normalize_title(&work.title),
                "regions": ["Synthetic"]
            }),
        });
    }
    DeviceSnapshot {
        schema_version: "1.0".into(),
        generated_at: "synthetic-no-wall-clock".into(),
        source: serde_json::json!({"synthetic": true}),
        id_scheme: "synthetic stable IDs".into(),
        summary: serde_json::json!({"synthetic": true}),
        systems,
        titles,
    }
}

#[test]
fn scanner_preview_resolves_exact_works_and_commits_by_single_use_handle() {
    let catalogue = synthetic_catalogue();
    let mut engine = Engine::from_catalogue(catalogue.clone()).unwrap();
    let mut scanner = scanner_for(&catalogue, &["beta-shmup", "beta-shmup"]);
    scanner.titles[1].id = "scan-second-disc".into();
    scanner.titles[1].metadata["disc_number"] = serde_json::json!(2);
    scanner.titles[0].metadata["disc_number"] = serde_json::json!(1);
    scanner.titles.push(DeviceTitle {
        id: "unknown".into(),
        title: "Unknown synthetic filename".into(),
        original_filename: "unknown.zip".into(),
        system: "snes".into(),
        extension: ".zip".into(),
        relative_path: "synthetic/unknown.zip".into(),
        title_source: "filename".into(),
        metadata: serde_json::json!({"title_key": "unknown synthetic filename"}),
    });

    let before = engine.export_state_json().unwrap();
    let preview = engine.preview_device_import(&serde_json::to_string(&scanner).unwrap());
    assert_eq!(preview.status, ImportStatus::Ready);
    assert_eq!(preview.summary.added, 1);
    assert!(
        engine.device().is_none(),
        "preview must be side-effect free"
    );
    assert_eq!(engine.export_state_json().unwrap(), before);

    let commit = engine.commit_import(&preview.preview_id).unwrap();
    assert_eq!(commit.status, "committed");
    assert!(engine.commit_import(&preview.preview_id).is_err());
    assert_eq!(engine.get_import_history().len(), 1);
    let response = engine.recommend(&request()).unwrap();
    assert_eq!(ids(&response), vec!["beta-shmup"]);
    assert_eq!(
        response.main[0].explanation.availability.disc_numbers,
        vec![1, 2]
    );
    assert_eq!(
        response.main[0]
            .explanation
            .availability
            .device_variant_count,
        2
    );
    assert_eq!(engine.device().unwrap().entries.len(), 3);
    assert!(engine
        .device()
        .unwrap()
        .entries
        .iter()
        .filter(|entry| entry.recommendation_eligible)
        .all(|entry| entry.canonical_work_id.as_deref() == Some("beta-shmup")));
}

#[test]
fn real_regional_alias_scope_is_exact_and_unmatched_rows_stay_feature_free() {
    let catalogue: retro_next_core::Catalogue =
        serde_json::from_str(include_str!("../data/retro-catalogue.json")).unwrap();
    let mut snapshot = scanner_for(
        &catalogue,
        &["alien-vs-predator-snes", "alien-vs-predator-arcade"],
    );
    // Force the same ambiguous title onto both platform-scoped scanner rows.
    let arcade_system = snapshot.systems.remove("arcade").unwrap();
    snapshot.systems.insert(
        "mame2003plus".into(),
        DeviceSystem {
            source_root: "mame2003plus".into(),
            ..arcade_system
        },
    );
    snapshot.titles[1].system = "mame2003plus".into();
    for title in &mut snapshot.titles {
        title.title = "Alien vs Predator".into();
        title.metadata["title_key"] = serde_json::json!("alien vs predator");
    }
    snapshot.titles.push(DeviceTitle {
        id: "unknown".into(),
        title: "Not a curated work".into(),
        original_filename: "unknown.zip".into(),
        system: "snes".into(),
        extension: ".zip".into(),
        relative_path: "unknown.zip".into(),
        title_source: "filename".into(),
        metadata: serde_json::json!({"title_key": "not a curated work"}),
    });
    let resolved = resolve_snapshot(&catalogue, &snapshot).unwrap();
    let mut ids: Vec<_> = resolved
        .entries
        .iter()
        .filter_map(|entry| entry.catalogue_work_id.as_deref())
        .collect();
    ids.sort();
    assert_eq!(
        ids,
        vec!["alien-vs-predator-arcade", "alien-vs-predator-snes"]
    );
    let unknown = resolved
        .entries
        .iter()
        .find(|entry| entry.device_entry_id == "unknown")
        .unwrap();
    assert_eq!(
        unknown.status,
        retro_next_core::DeviceStatus::ResolvedMetadataOnly
    );
    assert!(!unknown.recommendation_eligible);
    assert!(!resolved
        .entries
        .iter()
        .any(|entry| serde_json::to_value(entry)
            .unwrap()
            .get("mechanics")
            .is_some()));
}

#[test]
fn play_projection_supports_platform_mood_minutes_daily_and_ephemeral_skips() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(1), &["shoot 'em up", "score attack"])],
    );
    let play = PlayRequest {
        request_kind: RequestKind::Daily,
        scope: PlayScope::Device,
        minutes: 15,
        platform: None,
        mood: Mood::Any,
        avoid_work_ids: vec![],
        day_key: Some("2026-12-28".into()),
        lightweight_only: false,
    };
    let first = engine.get_recommendations(&play).unwrap();
    let second = engine.get_recommendations(&play).unwrap();
    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&second).unwrap()
    );
    assert!(first.top.is_some());
    assert_eq!(first.contenders.len(), 3);
    assert!(first.top.iter().chain(&first.contenders).all(|item| {
        item.work.releases.iter().any(|_| true)
            && item.work.session_fit.interruption_tolerance != "low"
            && item.match_index.is_finite()
    }));
    assert!(first.opposite.is_some());
    assert!(first.opposite.unwrap().explanation.contains("contrast"));

    let mut skipped_ids = vec![first.top.unwrap().work.id];
    skipped_ids.extend(first.contenders.iter().map(|item| item.work.id.clone()));
    let another = PlayRequest {
        request_kind: RequestKind::Another,
        avoid_work_ids: skipped_ids.clone(),
        ..play.clone()
    };
    let next = engine.get_recommendations(&another).unwrap();
    assert!(!skipped_ids.contains(&next.top.as_ref().unwrap().work.id));
    assert!(
        engine.state().work_states.is_empty(),
        "skips must not persist"
    );

    let social = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            mood: Mood::Social,
            request_kind: RequestKind::Another,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(social.top.iter().chain(&social.contenders).all(|item| item
        .work
        .mechanics
        .iter()
        .any(|id| id.contains("co-op"))));

    let platform = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("snes".into()),
            request_kind: RequestKind::Another,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(platform
        .top
        .iter()
        .chain(&platform.contenders)
        .all(|item| item
            .work
            .releases
            .iter()
            .any(|release| release.platform == "snes")));
    assert!(engine
        .get_recommendations(&PlayRequest {
            minutes: 7,
            ..PlayRequest::default()
        })
        .is_err());
}

#[test]
fn library_and_tier_pool_are_paged_canonical_native_projections() {
    let mut engine = engine_with_device();
    engine
        .set_work_state("beta-shmup", UiWorkState::Shortlist)
        .unwrap();
    engine
        .set_work_state("gamma-shmup", UiWorkState::Completed)
        .unwrap();
    engine.set_owned_elsewhere("beta-shmup", true).unwrap();
    let library = engine
        .get_library(&LibraryRequest {
            query: "synthetic".into(),
            platform: None,
            collection: LibraryCollection::All,
            page: 1,
            page_size: 5,
        })
        .unwrap();
    assert_eq!(library.items.len(), 5);
    assert_eq!(library.counts.all, 27);
    assert_eq!(library.counts.shortlist, 1);
    assert_eq!(library.counts.completed, 1);
    assert!(library.has_next);
    assert!(!library.has_previous);
    let last = engine
        .get_library(&LibraryRequest {
            query: String::new(),
            platform: None,
            collection: LibraryCollection::All,
            page: 999,
            page_size: 20,
        })
        .unwrap();
    assert_eq!(last.page, 2);
    assert!(last.has_previous);
    assert!(!last.has_next);
    assert_eq!(
        engine.get_work("beta-shmup").unwrap().state,
        UiWorkState::Shortlist
    );
    assert!(engine.get_work("beta-shmup").unwrap().owned_elsewhere);

    engine
        .tier_action(TierAction::Rank {
            work_id: "alpha-rpg".into(),
            tier_id: Tier::S,
        })
        .unwrap();
    let generic = engine
        .get_tier_pool(&TierPoolRequest {
            source: TierPoolSource::Generic,
            query: String::new(),
            platform: None,
            offset: 0,
            limit: 100,
        })
        .unwrap();
    assert_eq!(generic.total, 26);
    assert!(generic
        .items
        .iter()
        .all(|work| work.id != "alpha-rpg" && work.kind == WorkKind::Game));
    let device = engine
        .get_tier_pool(&TierPoolRequest {
            source: TierPoolSource::Device,
            query: String::new(),
            platform: Some("snes".into()),
            offset: 0,
            limit: 100,
        })
        .unwrap();
    assert!(device.items.iter().all(|work| work
        .releases
        .iter()
        .any(|release| release.platform == "snes")));
    engine.remove_device();
    assert_eq!(
        engine
            .get_tier_pool(&TierPoolRequest {
                source: TierPoolSource::Device,
                query: String::new(),
                platform: None,
                offset: 0,
                limit: 20
            })
            .unwrap()
            .total,
        0
    );
}

#[test]
fn global_board_history_clear_and_replacement_are_atomic() {
    let mut engine = engine_with_device();
    assert!(engine
        .get_tier_board()
        .tiers
        .iter()
        .all(|tier| tier.items.is_empty()));
    engine
        .tier_action(TierAction::Rank {
            work_id: "beta-shmup".into(),
            tier_id: Tier::S,
        })
        .unwrap();
    engine
        .tier_action(TierAction::Rank {
            work_id: "gamma-shmup".into(),
            tier_id: Tier::S,
        })
        .unwrap();
    engine
        .tier_action(TierAction::Move {
            work_id: "gamma-shmup".into(),
            direction: MoveDirection::Earlier,
        })
        .unwrap();
    assert_eq!(
        engine.state().retro_tiers[&Tier::S],
        vec!["gamma-shmup", "beta-shmup"]
    );
    let board = engine.tier_action(TierAction::Undo).unwrap();
    assert!(board.board.can_redo);
    assert_eq!(
        engine.state().retro_tiers[&Tier::S],
        vec!["beta-shmup", "gamma-shmup"]
    );
    engine.tier_action(TierAction::Redo).unwrap();
    assert_eq!(engine.state().retro_tiers[&Tier::S][0], "gamma-shmup");

    engine.tier_action(TierAction::Clear).unwrap();
    assert!(engine
        .get_tier_board()
        .tiers
        .iter()
        .all(|tier| tier.items.is_empty()));
    engine.tier_action(TierAction::Undo).unwrap();
    assert_eq!(engine.state().retro_tiers[&Tier::S].len(), 2);

    let exported = engine.export_tiers().unwrap();
    assert!(exported.json.contains(RETRO_TIER_BACKUP_KIND));
    assert!(!exported.json.contains("synthetic/"));
    let preview = engine.preview_tier_import(&exported.json);
    assert!(preview.valid);
    engine.tier_action(TierAction::Clear).unwrap();
    let committed = engine.commit_tier_import(&preview.preview_id).unwrap();
    assert_eq!(committed.board.tiers[0].items.len(), 2);
    assert!(engine.commit_tier_import(&preview.preview_id).is_err());
    let old = engine.preview_tier_import(&exported.json);
    let newer = engine.preview_tier_import(&exported.json);
    assert!(
        engine.commit_tier_import(&old.preview_id).is_err(),
        "later preview expires old handle"
    );
    assert!(engine.commit_tier_import(&newer.preview_id).is_ok());

    let invalid = engine.preview_tier_import(
        &serde_json::json!({
            "schema_version": "1.0", "kind": RETRO_TIER_BACKUP_KIND,
            "tiers": {"S": ["unknown", "unknown"]}
        })
        .to_string(),
    );
    assert!(!invalid.valid);
    assert!(invalid.errors.len() >= 2);
}

#[test]
fn reset_backup_restore_and_full_deletion_have_distinct_scopes() {
    let catalogue = synthetic_catalogue();
    let scanner = scanner_for(&catalogue, &["beta-shmup"]);
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    let preview = engine.preview_device_import(&serde_json::to_string(&scanner).unwrap());
    engine.commit_import(&preview.preview_id).unwrap();
    engine
        .tier_action(TierAction::Rank {
            work_id: "beta-shmup".into(),
            tier_id: Tier::A,
        })
        .unwrap();
    engine
        .set_work_state("gamma-shmup", UiWorkState::Completed)
        .unwrap();
    engine.set_owned_elsewhere("beta-shmup", true).unwrap();
    replace_anchors_without_clearing_device(&mut engine);

    let pending = engine.preview_device_import(&serde_json::to_string(&scanner).unwrap());
    let backup = engine.export_local_data().unwrap();
    assert!(backup.json.contains(LOCAL_BACKUP_KIND));
    assert!(
        backup.json.contains("synthetic/0.zip"),
        "private backup includes committed device evidence"
    );
    engine.reset_recommendations();
    assert!(engine.state().work_states.is_empty());
    assert_eq!(engine.state().retro_tiers[&Tier::A], vec!["beta-shmup"]);
    assert!(engine.device().is_some());
    assert!(!engine.state().taste_anchors.is_empty());

    let mut restored = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    restored.restore_local_data(&backup.json).unwrap();
    assert_eq!(
        restored.state().work_states["gamma-shmup"].status,
        retro_next_core::WorkStatus::Completed
    );
    assert!(restored.device().is_some());
    assert_eq!(restored.get_import_history().len(), 1);
    assert!(
        restored.commit_import(&pending.preview_id).is_err(),
        "pending previews expire on restore/restart"
    );

    let deleted = restored.delete_all_local_data();
    assert!(deleted.message.contains("deleted"));
    assert!(restored.device().is_none());
    assert!(restored.state().retro_tiers.is_empty());
    assert!(restored.state().taste_anchors.is_empty());
    assert!(restored.get_import_history().is_empty());
    assert!(!restored.get_tier_board().can_undo);
    assert!(STATE_NAMESPACE.starts_with("retro-next-run."));
    assert!(Engine::storage_relative_keys()
        .iter()
        .all(|key| !key.starts_with("roguelite")));
}

fn replace_anchors_without_clearing_device(engine: &mut Engine) {
    let mut state = engine.state().clone();
    state.taste_anchors = vec![anchor(900001, Some(20), &["shoot 'em up"])];
    engine
        .replace_state_json(&serde_json::to_string(&state).unwrap())
        .unwrap();
}

#[test]
fn failed_scanner_preview_preserves_prior_commit_and_expires_pending_handle() {
    let catalogue = synthetic_catalogue();
    let scanner = scanner_for(&catalogue, &["beta-shmup"]);
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    let ready = engine.preview_device_import(&serde_json::to_string(&scanner).unwrap());
    let failed = engine.preview_device_import("{\"schema_version\":\"1.0\",\"titles\":[]}");
    assert_eq!(failed.status, ImportStatus::Error);
    assert!(engine.commit_import(&ready.preview_id).is_err());
    assert!(engine.device().is_none());
}

#[test]
fn catalogue_reload_is_atomic_and_preserves_committed_evidence_rules() {
    let catalogue = synthetic_catalogue();
    let catalogue_json = serde_json::to_string(&catalogue).unwrap();
    let demo_json = include_str!("../data/demo.json");
    let mut engine = Engine::from_catalogue(catalogue.clone()).unwrap();
    let before = engine.export_local_data().unwrap().json;
    assert!(engine.reload_catalogue("{", demo_json).is_err());
    assert_eq!(engine.export_local_data().unwrap().json, before);

    let health = engine.reload_catalogue(&catalogue_json, demo_json).unwrap();
    assert!(health.synthetic_demo);
    assert_eq!(engine.state().taste_anchors.len(), 6);
    engine
        .commit_device(retro_next_core::evaluation::synthetic_device(
            engine.catalogue(),
        ))
        .unwrap();
    let entries = engine.device().unwrap().entries.len();
    let health = engine
        .reload_catalogue(include_str!("../data/retro-catalogue.json"), demo_json)
        .unwrap();
    assert!(engine
        .catalogue()
        .catalogue_revision
        .starts_with("2026-12-28"));
    assert_eq!(engine.device().unwrap().entries.len(), entries);
    assert_eq!(health.device_migration.unwrap().files, entries);
}

#[test]
fn dispatch_exposes_health_and_evaluation_without_private_fixtures() {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    let health = engine.dispatch_json("{\"operation\":\"health\"}").unwrap();
    assert!(health.contains("\"api_version\":3"));
    let evaluation = engine
        .dispatch_json("{\"operation\":\"evaluate\"}")
        .unwrap();
    assert!(evaluation.contains("synthetic-evaluation-1.0"));
    assert!(!evaluation.contains("real-private-anchor"));
}
