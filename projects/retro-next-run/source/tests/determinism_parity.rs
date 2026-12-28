mod common;

use common::*;
use retro_next_core::evaluation::{synthetic_catalogue, ParityFixture};
use retro_next_core::features::{cosine, work_features};
use retro_next_core::{
    left_bonus, Engine, RecommendationRequest, ScoreMode, StateAction, Tier, UserState,
};

#[test]
fn real_public_contracts_validate_without_private_inputs() {
    let mut engine =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    assert_eq!(engine.catalogue().schema_version, "1.0");
    assert_eq!(engine.metadata().works, 304);
    engine
        .load_demo_json(include_str!("../data/demo.json"))
        .unwrap();
    assert!(engine.state().retro_tiers.is_empty());
    assert!(engine
        .state()
        .taste_anchors
        .iter()
        .all(|anchor| anchor.id.starts_with("synthetic:")));
    let request = RecommendationRequest {
        availability: vec![retro_next_core::AvailabilityScope::Discover],
        ..RecommendationRequest::default()
    };
    let response = engine.recommend(&request).unwrap();
    assert!(!response.main.is_empty());
    assert!(response.main.iter().all(|item| item
        .explanation
        .anchors
        .iter()
        .all(|anchor| anchor.kind == "synthetic")));
}

#[test]
fn output_is_byte_deterministic_across_state_roundtrip() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(500), &["shoot 'em up", "score attack"])],
    );
    engine
        .apply_state_action(StateAction::SetTier {
            work_id: "alpha-shmup".into(),
            tier: Some(Tier::S),
            position: Some(0),
        })
        .unwrap();
    let first = serde_json::to_string(&engine.recommend(&request()).unwrap()).unwrap();
    let second = serde_json::to_string(&engine.recommend(&request()).unwrap()).unwrap();
    assert_eq!(first, second);

    let saved = engine.export_state_json().unwrap();
    let mut restored = engine_with_device();
    restored.replace_state_json(&saved).unwrap();
    let third = serde_json::to_string(&restored.recommend(&request()).unwrap()).unwrap();
    assert_eq!(first, third);
}

#[test]
fn native_wasm_parity_fixture_replays_exactly() {
    let fixture: ParityFixture =
        serde_json::from_str(include_str!("fixtures/native-wasm-parity.json")).unwrap();
    let mut engine = Engine::from_catalogue(fixture.catalogue.clone()).unwrap();
    engine
        .commit_device(retro_next_core::evaluation::synthetic_device(
            &fixture.catalogue,
        ))
        .unwrap();
    engine
        .replace_state_json(&serde_json::to_string(&fixture.state).unwrap())
        .unwrap();
    let actual = engine.recommend(&fixture.request).unwrap();
    assert_eq!(
        serde_json::to_value(actual).unwrap(),
        serde_json::to_value(fixture.expected).unwrap()
    );
}

#[test]
fn parity_input_is_safe_synthetic_and_dispatch_matches_native() {
    let fixture = retro_next_core::evaluation::parity_fixture().unwrap();
    let encoded = serde_json::to_string(&fixture).unwrap();
    assert!(!encoded.contains("real-personal-work"));
    assert!(!encoded.contains("real-private-anchor"));
    assert!(encoded.contains("Synthetic"));

    let mut native = engine_with_device();
    replace_anchors(
        &mut native,
        vec![anchor(900001, Some(500), &["shoot 'em up"])],
    );
    let direct = serde_json::to_value(native.recommend(&request()).unwrap()).unwrap();
    let dispatched = native
        .dispatch_json(
            &serde_json::json!({
                "operation": "recommend",
                "request": request()
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(
        direct,
        serde_json::from_str::<serde_json::Value>(&dispatched).unwrap()
    );
}

#[test]
fn nearest_and_mmr_ablations_change_deterministic_head() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![
            anchor(900001, Some(800), &["shoot 'em up", "score attack"]),
            anchor(900002, Some(300), &["exploration", "metroidvania"]),
        ],
    );
    let full = engine.recommend(&request()).unwrap();
    let no_nearest = engine
        .recommend_with_mode(&request(), ScoreMode::NoNearest)
        .unwrap();
    let no_mmr = engine
        .recommend_with_mode(&request(), ScoreMode::NoMmr)
        .unwrap();
    assert_ne!(ids(&full), ids(&no_nearest));
    assert_ne!(ids(&full), ids(&no_mmr));
}

#[test]
fn series_cap_and_left_bonus_floor_are_bounded() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(800), &["shoot 'em up", "score attack"])],
    );
    let response = engine.recommend(&request()).unwrap();
    let vector_count = response
        .main
        .iter()
        .filter(|item| item.work.series.as_deref() == Some("Vector"))
        .count();
    assert!(vector_count <= 2);
    assert_eq!(
        (0..8).map(left_bonus).collect::<Vec<_>>(),
        vec![0.08, 0.04, 0.0, -0.04, -0.08, -0.12, -0.12, -0.12]
    );
}

#[test]
fn contrast_has_known_actual_distance_and_remains_eligible() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(800), &["shoot 'em up", "score attack"])],
    );
    let mut request = request();
    request.include_contrast = true;
    let response = engine.recommend(&request).unwrap();
    let contrast = response.contrast.as_ref().unwrap();
    let primary = &response.main[0];
    assert!(!ids(&response).contains(&contrast.recommendation.work.id.as_str()));
    assert!(!contrast.recommendation.work.mechanics.is_empty());
    assert!(contrast.contrast_distance >= 0.45);
    assert!(!contrast.differing_mechanics.is_empty());
    let expected = 1.0
        - cosine(
            &work_features(
                engine
                    .catalogue()
                    .works
                    .iter()
                    .find(|work| work.id == primary.work.id)
                    .unwrap(),
            ),
            &work_features(
                engine
                    .catalogue()
                    .works
                    .iter()
                    .find(|work| work.id == contrast.recommendation.work.id)
                    .unwrap(),
            ),
        );
    assert!((expected - contrast.contrast_distance).abs() < 1e-12);
    assert!(contrast
        .rationale
        .contains(&contrast.differing_mechanics[0]));
}

#[test]
fn catalogue_device_and_state_validation_fail_closed() {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    let mut wrong_device = retro_next_core::evaluation::synthetic_device(engine.catalogue());
    wrong_device.catalogue_revision = "mismatch".into();
    let entries = wrong_device.entries.len();
    let migrated = engine.commit_device(wrong_device).unwrap();
    assert_eq!(migrated.catalogue_revision, "synthetic-2026-01");
    assert_eq!(engine.device().unwrap().entries.len(), entries);

    let mut duplicate = UserState::default();
    duplicate
        .retro_tiers
        .insert(Tier::S, vec!["beta-shmup".into()]);
    duplicate
        .retro_tiers
        .insert(Tier::A, vec!["beta-shmup".into()]);
    assert!(engine
        .replace_state_json(&serde_json::to_string(&duplicate).unwrap())
        .is_err());
}
