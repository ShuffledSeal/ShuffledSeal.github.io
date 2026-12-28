mod common;

use common::*;
use retro_next_core::evaluation::{synthetic_catalogue, synthetic_device};
use retro_next_core::{
    AvailabilityScope, DeviceStatus, Engine, RecommendationRequest, StateAction, VariantKind,
    WorkStatus,
};

#[test]
fn steam_anchors_cannot_become_retro_candidates() {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    replace_anchors(
        &mut engine,
        vec![anchor(
            900001,
            Some(9999),
            &["shoot 'em up", "score attack"],
        )],
    );
    let response = engine.recommend(&request()).unwrap();
    assert_eq!(response.eligible_candidates, 0);
    assert!(response.main.is_empty());
    assert!(engine.state().retro_tiers.is_empty());
    assert!(engine.state().owned_elsewhere.is_empty());
}

#[test]
fn regions_and_multidisc_entries_collapse_to_one_canonical_work() {
    let catalogue = synthetic_catalogue();
    let base = synthetic_device(&catalogue);
    let mut device = empty_device(&catalogue.catalogue_revision);
    for (index, (region, disc)) in [
        ("USA", Some(1)),
        ("Japan", Some(2)),
        ("Europe", None),
        ("USA", None),
    ]
    .into_iter()
    .enumerate()
    {
        let mut entry = entry_for(&base, "beta-shmup", &index.to_string());
        entry.variant.kind = if disc.is_some() {
            VariantKind::Multidisc
        } else {
            VariantKind::Standard
        };
        entry.variant.regions = vec![region.into()];
        entry.variant.disc_number = disc;
        device.present_work_ids.insert("beta-shmup".into());
        device.entries.push(entry);
    }
    let mut metadata = entry_for(&base, "beta-shmup", "metadata");
    metadata.status = DeviceStatus::ResolvedMetadataOnly;
    metadata.canonical_work_id = Some("unknown-metadata-only".into());
    metadata.catalogue_work_id = None;
    metadata.recommendation_eligible = false;
    device.entries.push(metadata);
    let mut unresolved = entry_for(&base, "gamma-shmup", "unresolved");
    unresolved.status = DeviceStatus::Unresolved;
    unresolved.canonical_work_id = None;
    unresolved.catalogue_work_id = None;
    unresolved.resolved_title = None;
    unresolved.release = None;
    unresolved.recommendation_eligible = false;
    device
        .unresolved_entry_ids
        .push(unresolved.device_entry_id.clone());
    device.entries.push(unresolved);

    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    let preview = engine.preview_device(&device).unwrap();
    assert_eq!(preview.unique_eligible_works, 1);
    assert_eq!(preview.metadata_only, 1);
    assert_eq!(preview.unresolved, 1);
    engine.commit_device(device).unwrap();
    let response = engine.recommend(&request()).unwrap();
    assert_eq!(ids(&response), vec!["beta-shmup"]);
    let availability = &response.main[0].explanation.availability;
    assert_eq!(availability.device_variant_count, 4);
    assert_eq!(availability.regions, vec!["Europe", "Japan", "USA"]);
    assert_eq!(availability.disc_numbers, vec![1, 2]);
    assert!(availability.evidence.contains("not proof of purchase"));
}

#[test]
fn availability_scopes_use_only_explicit_evidence() {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    engine
        .apply_state_action(StateAction::SetOwnedElsewhere {
            work_id: "beta-shmup".into(),
            value: true,
        })
        .unwrap();
    let request = RecommendationRequest {
        limit: 100,
        availability: vec![
            AvailabilityScope::OnDevice,
            AvailabilityScope::OwnedElsewhere,
            AvailabilityScope::Discover,
        ],
        ..request()
    };
    let response = engine.recommend(&request).unwrap();
    let owned = response
        .main
        .iter()
        .find(|item| item.work.id == "beta-shmup")
        .unwrap();
    assert_eq!(
        owned.explanation.availability.scope,
        AvailabilityScope::OwnedElsewhere
    );
    assert!(owned.explanation.availability.evidence.contains("Explicit"));
    assert!(response
        .main
        .iter()
        .filter(|item| item.explanation.availability.scope == AvailabilityScope::Discover)
        .all(|item| item.explanation.availability.device_variant_count == 0));

    // Adding a filename join promotes scope to on_device but does not mutate
    // or manufacture ownership state.
    let device = synthetic_device(engine.catalogue());
    engine.commit_device(device).unwrap();
    let promoted = engine.recommend(&request).unwrap();
    let item = promoted
        .main
        .iter()
        .find(|item| item.work.id == "beta-shmup")
        .unwrap();
    assert_eq!(
        item.explanation.availability.scope,
        AvailabilityScope::OnDevice
    );
    assert_eq!(engine.state().owned_elsewhere.len(), 1); // only our explicit assertion
}

#[test]
fn discover_excludes_work_across_platforms_and_collections() {
    let catalogue = synthetic_catalogue();
    let mut device = empty_device(&catalogue.catalogue_revision);
    // No eligible file for this work, only an opaque all-platform/collection
    // exclusion token produced by an offline resolution.
    device.present_work_ids.insert("beta-shmup".into());
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    engine.commit_device(device).unwrap();
    let request = RecommendationRequest {
        availability: vec![AvailabilityScope::Discover],
        ..request()
    };
    let response = engine.recommend(&request).unwrap();
    assert!(!ids(&response).contains(&"beta-shmup"));
    assert!(response.main.iter().all(|item| item
        .explanation
        .availability
        .evidence
        .contains("local device and owned-elsewhere exclusions were applied")));
}

#[test]
fn no_loaded_device_uses_generic_discovery_without_personal_absence_claims() {
    let engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    let request = RecommendationRequest {
        availability: vec![AvailabilityScope::Discover],
        ..request()
    };
    let response = engine.recommend(&request).unwrap();
    assert!(!response.main.is_empty());
    assert!(response.main.iter().all(|item| item
        .explanation
        .availability
        .evidence
        .starts_with("Generic discovery candidate; no local library")));
    assert!(response.main.iter().all(|item| item
        .explanation
        .caveats
        .iter()
        .any(|caveat| caveat.contains("No device library is loaded"))));
}

#[test]
fn metadata_only_modified_and_unresolved_entries_are_not_candidates() {
    let catalogue = synthetic_catalogue();
    let base = synthetic_device(&catalogue);
    let mut device = empty_device(&catalogue.catalogue_revision);
    for (index, status) in [
        DeviceStatus::ResolvedMetadataOnly,
        DeviceStatus::ResolvedModifiedWork,
        DeviceStatus::Unresolved,
    ]
    .into_iter()
    .enumerate()
    {
        let mut entry = entry_for(&base, "beta-shmup", &index.to_string());
        entry.status = status;
        entry.recommendation_eligible = false;
        if status == DeviceStatus::Unresolved {
            entry.canonical_work_id = None;
            entry.catalogue_work_id = None;
            entry.resolved_title = None;
            entry.release = None;
            device
                .unresolved_entry_ids
                .push(entry.device_entry_id.clone());
        } else if status == DeviceStatus::ResolvedMetadataOnly {
            entry.catalogue_work_id = None;
        } else {
            entry.variant.kind = VariantKind::Hack;
        }
        device.entries.push(entry);
    }
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    engine.commit_device(device).unwrap();
    assert!(engine.recommend(&request()).unwrap().main.is_empty());
}

#[test]
fn completion_and_dismissal_apply_to_contrast_too() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(500), &["shoot 'em up", "score attack"])],
    );
    let mut request = request();
    request.include_contrast = true;
    let initial = engine.recommend(&request).unwrap();
    let contrast = initial.contrast.unwrap().recommendation.work.id;
    engine
        .apply_state_action(StateAction::Dismiss {
            work_id: contrast.clone(),
            value: true,
        })
        .unwrap();
    let next = engine.recommend(&request).unwrap();
    assert!(next
        .contrast
        .as_ref()
        .is_none_or(|contrast_item| contrast_item.recommendation.work.id != contrast));
    assert_eq!(
        engine.state().work_states[&contrast].status,
        WorkStatus::Dismissed
    );
}

#[test]
fn session_and_handheld_filters_apply_without_an_hours_threshold() {
    let mut engine = engine_with_device();
    replace_anchors(
        &mut engine,
        vec![anchor(900001, Some(0), &["shoot 'em up"])],
    );
    let request = RecommendationRequest {
        session: retro_next_core::SessionRequest {
            shapes: vec!["rounds".into()],
            minimum_interruption_tolerance: Some("high".into()),
        },
        handheld: retro_next_core::HandheldRequest {
            required: true,
            minimum_fit: Some("excellent".into()),
        },
        ..request()
    };
    let response = engine.recommend(&request).unwrap();
    assert!(response.main.iter().all(|item| {
        item.work.session_fit.session == "rounds"
            && item.work.session_fit.interruption_tolerance == "high"
            && item.work.session_fit.handheld_fit == "excellent"
    }));
    assert!(ids(&response).contains(&"gamma-shmup"));
}
