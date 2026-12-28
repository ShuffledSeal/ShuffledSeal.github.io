use retro_next_core::device_import::{
    device_input_from_bytes, snapshot_from_csv, DeviceInput, MAX_DEVICE_IMPORT_BYTES,
    MAX_DEVICE_ROWS,
};
use retro_next_core::evaluation::{synthetic_catalogue, synthetic_device};
use retro_next_core::scanner::resolve_snapshot;
use retro_next_core::ui::{ImportStatus, PlayRequest, PlayScope};
use retro_next_core::{DeviceStatus, Engine, Tier};
use std::collections::BTreeSet;
use std::path::Path;

const VALID_CSV: &str = include_str!("fixtures/device/valid-quoted.csv");
const VALID_JSON: &str = include_str!("fixtures/device/valid-quoted.json");

fn snapshot(input: DeviceInput) -> retro_next_core::DeviceSnapshot {
    match input {
        DeviceInput::Snapshot(snapshot) => snapshot,
        DeviceInput::Resolution(_) => panic!("expected scanner snapshot"),
    }
}

#[test]
fn quoted_unicode_csv_and_json_have_identical_resolution_and_recommendations() {
    let catalogue = synthetic_catalogue();
    let csv =
        snapshot(device_input_from_bytes(VALID_CSV.as_bytes(), Some("retro-library.csv")).unwrap());
    let json = snapshot(
        device_input_from_bytes(VALID_JSON.as_bytes(), Some("device-library.json")).unwrap(),
    );
    assert_eq!(csv.titles.len(), 4);
    assert_eq!(csv.generated_at, "csv-import-no-wall-clock");
    assert_eq!(json.generated_at, "", "missing scan time stays empty");
    let csv_resolution = resolve_snapshot(&catalogue, &csv).unwrap();
    let json_resolution = resolve_snapshot(&catalogue, &json).unwrap();
    assert_eq!(
        serde_json::to_value(&csv_resolution).unwrap(),
        serde_json::to_value(&json_resolution).unwrap()
    );
    assert_eq!(csv_resolution.entries.len(), 4);
    assert_eq!(
        csv_resolution
            .entries
            .iter()
            .filter(|entry| entry.canonical_work_id.is_some())
            .count(),
        3
    );
    let metadata = csv_resolution
        .entries
        .iter()
        .find(|entry| entry.canonical_work_id.as_deref() == Some("unknown-metadata-work"))
        .unwrap();
    assert_eq!(metadata.status, DeviceStatus::ResolvedMetadataOnly);
    assert!(!metadata.recommendation_eligible);
    let encoded = serde_json::to_value(metadata).unwrap();
    assert!(encoded.get("genres").is_none());
    assert!(encoded.get("mechanics").is_none());

    let mut csv_engine = Engine::from_catalogue(catalogue.clone()).unwrap();
    let mut json_engine = Engine::from_catalogue(catalogue).unwrap();
    let csv_preview =
        csv_engine.preview_device_import_bytes(VALID_CSV.as_bytes(), Some("retro-library.csv"));
    let json_preview = json_engine.preview_device_import(VALID_JSON);
    assert_eq!(csv_preview.status, ImportStatus::Ready);
    assert_eq!(csv_preview.summary, json_preview.summary);
    assert_eq!(csv_preview.summary.accepted, Some(4));
    assert_eq!(csv_preview.summary.resolved, Some(3));
    assert_eq!(csv_preview.summary.unknown, Some(1));
    assert_eq!(csv_preview.summary.added, 1);
    csv_engine.commit_import(&csv_preview.preview_id).unwrap();
    json_engine.commit_import(&json_preview.preview_id).unwrap();
    assert_eq!(
        serde_json::to_value(
            csv_engine
                .get_recommendations(&PlayRequest::default())
                .unwrap()
        )
        .unwrap(),
        serde_json::to_value(
            json_engine
                .get_recommendations(&PlayRequest::default())
                .unwrap()
        )
        .unwrap()
    );
}

#[test]
fn malformed_headers_empty_rows_duplicates_utf8_paths_and_ids_fail_clearly() {
    for (fixture, expected) in [
        (include_str!("fixtures/device/missing-header.csv"), "relative_path"),
        (include_str!("fixtures/device/malformed.csv"), "CSV"),
        (include_str!("fixtures/device/duplicate-paths.csv"), "duplicates relative_path"),
        (include_str!("fixtures/device/empty-row.csv"), "empty"),
        ("title,platform,filename,relative_path\nOne,snes,one.zip,synthetic/one.zip\n\n", "empty"),
        ("title,title,platform,filename,relative_path\nOne,Two,snes,one.zip,synthetic/one.zip", "duplicate header"),
        ("title,platform,filename,relative_path,extra\nOne,snes,one.zip,synthetic/one.zip,x", "unsupported header"),
        ("title,platform,filename,relative_path,work_id\nOne,snes,one.zip,synthetic/one.zip,Bad ID!", "invalid work_id"),
    ] {
        let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
        let preview = engine.preview_device_import_bytes(fixture.as_bytes(), Some("retro-library.csv"));
        assert_eq!(preview.status, ImportStatus::Error, "accepted {fixture:?}");
        assert!(preview.errors[0].contains(expected), "{} did not mention {expected}", preview.errors[0]);
        assert!(engine.device().is_none());
    }
    let invalid_utf8 = b"title,platform,filename,relative_path\nOne,snes,\xff,synthetic/one.zip";
    let error = device_input_from_bytes(invalid_utf8, Some("retro-library.csv")).unwrap_err();
    assert!(error.message.contains("not valid UTF-8"));

    for path in [
        "/absolute/game.zip",
        "../escape.zip",
        "C:/absolute/game.zip",
        "folder//game.zip",
        "folder\\game.zip",
    ] {
        let input = format!("title,platform,filename,relative_path\nOne,snes,game.zip,{path}");
        let error = snapshot_from_csv(&input).unwrap_err();
        assert!(error.message.contains("relative_path"));
    }

    let oversized = vec![b' '; MAX_DEVICE_IMPORT_BYTES + 1];
    assert!(device_input_from_bytes(&oversized, None)
        .unwrap_err()
        .message
        .contains("25 MB"));
    let mut too_many = String::from("title,platform,filename,relative_path\n");
    for index in 0..=MAX_DEVICE_ROWS {
        too_many.push_str(&format!(
            "Title {index},snes,game.zip,synthetic/{index}.zip\n"
        ));
    }
    assert!(snapshot_from_csv(&too_many)
        .unwrap_err()
        .message
        .contains("file limit"));
}

#[test]
fn content_detection_resolution_import_and_wrong_json_guidance_work() {
    let by_content = device_input_from_bytes(VALID_CSV.as_bytes(), Some("inventory.txt"));
    assert!(matches!(by_content, Ok(DeviceInput::Snapshot(_))));
    let json_by_content = device_input_from_bytes(VALID_JSON.as_bytes(), None);
    assert!(matches!(json_by_content, Ok(DeviceInput::Snapshot(_))));

    let catalogue = synthetic_catalogue();
    let resolution = synthetic_device(&catalogue);
    let resolution_json = serde_json::to_string(&resolution).unwrap();
    let mut engine = Engine::from_catalogue(catalogue.clone()).unwrap();
    let preview = engine
        .preview_device_import_bytes(resolution_json.as_bytes(), Some("device-resolution.json"));
    assert_eq!(preview.status, ImportStatus::Ready);
    engine.commit_import(&preview.preview_id).unwrap();
    assert_eq!(
        serde_json::to_value(&engine.device().unwrap().entries).unwrap(),
        serde_json::to_value(&resolution.entries).unwrap()
    );

    let backup = serde_json::json!({"kind": "retro-next-run.local-backup", "device": resolution})
        .to_string();
    let preview = engine.preview_device_import_bytes(backup.as_bytes(), Some("backup.json"));
    assert_eq!(preview.status, ImportStatus::Ready);

    for wrong in [
        include_str!("../data/retro-catalogue.json"),
        include_str!("../data/demo.json"),
        "{\"schema_version\":\"1.0\"}",
    ] {
        let preview = engine.preview_device_import_bytes(wrong.as_bytes(), Some("wrong.json"));
        assert_eq!(preview.status, ImportStatus::Error);
        assert!(preview.errors[0].contains("device-library.json"));
        assert!(preview.errors[0].contains("retro-library.csv"));
        assert!(!preview.errors[0].contains("missing field generated_at"));
    }
}

#[test]
fn failed_csv_preserves_valid_device_state_and_removal_preserves_tiers() {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    let ready = engine.preview_device_import_bytes(VALID_CSV.as_bytes(), Some("retro-library.csv"));
    engine.commit_import(&ready.preview_id).unwrap();
    engine
        .tier_action(retro_next_core::ui::TierAction::Rank {
            work_id: "beta-shmup".into(),
            tier_id: Tier::A,
        })
        .unwrap();
    let before = engine.export_local_data().unwrap().json;
    let failed = engine.preview_device_import_bytes(
        include_str!("fixtures/device/duplicate-paths.csv").as_bytes(),
        Some("retro-library.csv"),
    );
    assert_eq!(failed.status, ImportStatus::Error);
    assert_eq!(engine.export_local_data().unwrap().json, before);
    assert_eq!(engine.state().retro_tiers[&Tier::A], vec!["beta-shmup"]);
    assert!(engine.commit_import(&ready.preview_id).is_err());

    let state = engine.state().clone();
    engine.remove_device();
    assert!(engine.device().is_none());
    assert_eq!(
        serde_json::to_value(engine.state()).unwrap(),
        serde_json::to_value(&state).unwrap()
    );
}

#[test]
fn public_baseline_is_neutral_and_cold_start_recommendations_remain_available() {
    let mut engine =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    engine
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    assert!(!engine.health().preference_baseline);
    assert!(engine.state().taste_anchors.is_empty());
    let encoded = include_str!("../data/preference-baseline.json");
    assert!(!encoded.contains("playtime_minutes"));
    assert!(!encoded.contains("relative_path"));
    let response = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Discover,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(response.top.is_some());
}

#[test]
fn old_2026_resolution_migrates_atomically_with_exact_alias_and_state_parity() {
    let catalogue_json = include_str!("../data/retro-catalogue.json");
    let catalogue: retro_next_core::Catalogue = serde_json::from_str(catalogue_json).unwrap();
    let mut psp_works: Vec<_> = catalogue
        .works
        .iter()
        .filter(|work| {
            work.id != "final-fantasy-type-0"
                && work.recommendation_eligible
                && work
                    .releases
                    .iter()
                    .any(|release| release.platform == "psp")
        })
        .take(3)
        .collect();
    psp_works.insert(
        0,
        catalogue
            .works
            .iter()
            .find(|work| work.id == "final-fantasy-type-0")
            .unwrap(),
    );
    let mut csv = String::from("title,platform,filename,relative_path,work_id\n");
    for (index, work) in psp_works.iter().enumerate() {
        csv.push_str(&format!(
            "{},psp,game-{index}.chd,synthetic/game-{index}.chd,{}\n",
            work.title, work.id
        ));
    }
    let mut original = Engine::from_catalogue(catalogue.clone()).unwrap();
    original
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    let preview = original.preview_device_import_bytes(csv.as_bytes(), Some("retro-library.csv"));
    original.commit_import(&preview.preview_id).unwrap();
    original
        .set_work_state(
            psp_works[1].id.as_str(),
            retro_next_core::ui::UiWorkState::Completed,
        )
        .unwrap();
    original
        .set_work_state(
            psp_works[2].id.as_str(),
            retro_next_core::ui::UiWorkState::Shortlist,
        )
        .unwrap();
    original
        .tier_action(retro_next_core::ui::TierAction::Rank {
            work_id: "final-fantasy-type-0".into(),
            tier_id: Tier::A,
        })
        .unwrap();
    let expected_state = original.export_state_json().unwrap();
    let original_backup = original.export_local_data().unwrap().json;
    let mut old: serde_json::Value = serde_json::from_str(&original_backup).unwrap();
    old["device"]["catalogue_revision"] = serde_json::json!("2026-12-27");
    let old_entry = old["device"]["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["canonical_work_id"] == "final-fantasy-type-0")
        .unwrap();
    old_entry["canonical_work_id"] = serde_json::json!("final-fantasy-reishiki");
    old_entry["catalogue_work_id"] = serde_json::Value::Null;
    old_entry["status"] = serde_json::json!("resolved_metadata_only");
    old_entry["resolved_title"] = serde_json::json!("Final Fantasy Reishiki");
    old_entry["recommendation_eligible"] = serde_json::json!(false);
    old_entry["release"] = serde_json::Value::Null;
    let old_json = old.to_string();

    let mut restored = Engine::from_catalogue(catalogue.clone()).unwrap();
    restored
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    restored.restore_local_data(&old_json).unwrap();
    assert_eq!(restored.export_state_json().unwrap(), expected_state);
    let device = restored.device().unwrap();
    assert_eq!(device.catalogue_revision, catalogue.catalogue_revision);
    assert_eq!(device.entries.len(), 4);
    let corrected = device
        .entries
        .iter()
        .find(|entry| entry.catalogue_work_id.as_deref() == Some("final-fantasy-type-0"))
        .unwrap();
    assert_eq!(corrected.status, DeviceStatus::ResolvedCatalogue);
    assert_eq!(
        corrected.match_evidence.method.as_deref(),
        Some("scanner-migration-exact-title-alias")
    );
    let migration = restored.health().device_migration.unwrap();
    assert_eq!(migration.from_revision, "2026-12-27");
    assert_eq!(migration.to_revision, catalogue.catalogue_revision);
    assert_eq!(
        (migration.files, migration.resolved, migration.unknown),
        (4, 4, 0)
    );
    assert_eq!((migration.added, migration.removed), (1, 0));
    assert_eq!(restored.get_import_history().len(), 2);
    assert_eq!(restored.get_import_history()[0].status, "migrated");
    assert!(restored
        .get_tier_board()
        .tiers
        .iter()
        .find(|tier| tier.id == Tier::A)
        .unwrap()
        .items
        .iter()
        .any(|work| work.id == "final-fantasy-type-0"));
    let picks = restored
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("psp".into()),
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(picks.top.is_some());

    // Native dispatch and direct migration return identical structured output.
    let dispatched = restored
        .dispatch_json(
            &serde_json::json!({
                "operation": "get_recommendations",
                "request": {
                    "scope": "device", "platform": "psp", "minutes": 0
                }
            })
            .to_string(),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&dispatched).unwrap(),
        serde_json::to_value(&picks).unwrap()
    );

    let mut unaffected = Engine::from_catalogue(catalogue.clone()).unwrap();
    unaffected.restore_unaffected_local_data(&old_json).unwrap();
    assert!(unaffected.device().is_none());
    assert_eq!(unaffected.export_state_json().unwrap(), expected_state);
    assert_eq!(
        unaffected
            .get_tier_board()
            .tiers
            .iter()
            .find(|tier| tier.id == Tier::A)
            .unwrap()
            .items
            .len(),
        1
    );

    let current_backup = restored.export_local_data().unwrap().json;
    let mut reloaded = Engine::from_catalogue(catalogue.clone()).unwrap();
    reloaded.restore_local_data(&current_backup).unwrap();
    assert!(reloaded.health().device_migration.is_none());
    assert_eq!(reloaded.get_import_history().len(), 2);
    assert_eq!(reloaded.export_state_json().unwrap(), expected_state);

    let mut invalid: serde_json::Value = serde_json::from_str(&old_json).unwrap();
    invalid["device"]["entries"][0]["content_verified"] = serde_json::json!(true);
    assert!(original.restore_local_data(&invalid.to_string()).is_err());
    assert_eq!(original.export_local_data().unwrap().json, original_backup);
}

#[test]
fn local_compilation_is_visible_recommendable_and_rankable_without_entering_discover() {
    let catalogue_json = include_str!("../data/retro-catalogue.json");
    let catalogue: retro_next_core::Catalogue = serde_json::from_str(catalogue_json).unwrap();
    let collection = catalogue
        .works
        .iter()
        .find(|work| work.kind == retro_next_core::WorkKind::Compilation)
        .cloned()
        .unwrap();
    assert!(collection.recommendation_eligible);
    assert!(!catalogue
        .discovery_pool
        .iter()
        .any(|entry| entry.work_id == collection.id));
    let csv = format!(
        "title,platform,filename,relative_path,work_id\n{},psp,synthetic.chd,synthetic/collection.chd,{}\n",
        collection.title, collection.id
    );
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    let preview = engine.preview_device_import_bytes(csv.as_bytes(), Some("synthetic.csv"));
    assert_eq!(preview.status, ImportStatus::Ready);
    engine.commit_import(&preview.preview_id).unwrap();
    let picks = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("psp".into()),
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert_eq!(picks.top.unwrap().work.id, collection.id);
    engine
        .tier_action(retro_next_core::ui::TierAction::Rank {
            work_id: collection.id.clone(),
            tier_id: Tier::A,
        })
        .unwrap();
    assert!(engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("psp".into()),
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap()
        .top
        .is_none());
    engine
        .tier_action(retro_next_core::ui::TierAction::Unrank {
            work_id: collection.id.clone(),
        })
        .unwrap();
    assert_eq!(
        engine
            .get_recommendations(&PlayRequest {
                scope: PlayScope::Device,
                platform: Some("psp".into()),
                minutes: 0,
                ..PlayRequest::default()
            })
            .unwrap()
            .top
            .unwrap()
            .work
            .id,
        collection.id
    );
}

#[test]
fn uninstalled_mods_hacks_lightweight_filter_and_sma2_share_shared_semantics() {
    let mut catalogue: retro_next_core::Catalogue =
        serde_json::from_str(include_str!("../data/retro-catalogue.json")).unwrap();
    let selected = [
        "ashes-2063",
        "pirate-doom-ii",
        "fire-emblem-vision-quest",
        "super-mario-world",
    ];
    catalogue
        .works
        .retain(|work| selected.contains(&work.id.as_str()));
    catalogue
        .discovery_pool
        .retain(|entry| selected.contains(&entry.work_id.as_str()));
    let mut engine = Engine::from_catalogue(catalogue).unwrap();

    let ids = |response: &retro_next_core::ui::PlayResponse| {
        response
            .top
            .iter()
            .chain(&response.contenders)
            .chain(&response.opposite)
            .map(|pick| pick.work.id.clone())
            .collect::<BTreeSet<_>>()
    };
    let discover = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Discover,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    let discover_ids = ids(&discover);
    assert!(discover_ids.contains("ashes-2063"));
    assert!(discover_ids.contains("fire-emblem-vision-quest"));
    assert!(discover_ids.contains("super-mario-world"));

    let lightweight = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Discover,
            minutes: 0,
            lightweight_only: true,
            ..PlayRequest::default()
        })
        .unwrap();
    let lightweight_ids = ids(&lightweight);
    assert!(lightweight_ids.contains("pirate-doom-ii"));
    assert!(lightweight_ids.contains("fire-emblem-vision-quest"));
    assert!(!lightweight_ids.contains("ashes-2063"));
    assert!(!lightweight_ids.contains("super-mario-world"));

    let mario = engine.get_work("super-mario-world").unwrap().work;
    assert!(mario.releases.iter().any(|release| {
        release.platform == "snes" && release.year == 1990 && release.title == "Super Mario World"
    }));
    assert!(mario.releases.iter().any(|release| {
        release.platform == "gba"
            && release.year == 2001
            && release.title == "Super Mario Advance 2 - Super Mario World"
    }));
    assert!(mario.aliases.iter().any(|alias| {
        alias.name == "Super Mario Advance 2" && alias.platforms.as_deref() == Some(&["gba".into()])
    }));
    let hack = engine.get_work("fire-emblem-vision-quest").unwrap().work;
    let requirements = hack.requirements.unwrap();
    assert!(requirements.base.contains("Sacred Stones"));
    assert!(requirements.base.contains("A47246AE"));
    assert_eq!(requirements.engine.as_deref(), Some("GBA emulator"));
    assert!(requirements.setup.contains("legally obtained"));

    let csv = "title,platform,filename,relative_path,work_id\nFire Emblem: Vision Quest,gba,synthetic.gba,synthetic/vision.gba,fire-emblem-vision-quest\n";
    let preview = engine.preview_device_import_bytes(csv.as_bytes(), Some("synthetic.csv"));
    assert_eq!(preview.status, ImportStatus::Ready);
    engine.commit_import(&preview.preview_id).unwrap();
    let device = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(ids(&device).contains("fire-emblem-vision-quest"));
    let discover_after = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Discover,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(!ids(&discover_after).contains("fire-emblem-vision-quest"));

    engine
        .tier_action(retro_next_core::ui::TierAction::Rank {
            work_id: "fire-emblem-vision-quest".into(),
            tier_id: Tier::S,
        })
        .unwrap();
    let saved = engine.export_local_data().unwrap().json;
    let mut restored =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    restored.restore_local_data(&saved).unwrap();
    let ranked = restored
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(!ids(&ranked).contains("fire-emblem-vision-quest"));
    restored
        .tier_action(retro_next_core::ui::TierAction::Unrank {
            work_id: "fire-emblem-vision-quest".into(),
        })
        .unwrap();
    assert!(ids(&restored
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap())
    .contains("fire-emblem-vision-quest"));
}

#[test]
fn every_source_reviewed_completion_work_is_playable_and_rankable() {
    let catalogue: retro_next_core::Catalogue =
        serde_json::from_str(include_str!("../data/retro-catalogue.json")).unwrap();
    let additions: Vec<_> = catalogue
        .works
        .iter()
        .filter(|work| {
            work.provenance
                .iter()
                .any(|source| source.source_id.starts_with("completion-"))
        })
        .cloned()
        .collect();
    assert!(!additions.is_empty());
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record(["title", "platform", "filename", "relative_path", "work_id"])
        .unwrap();
    for (index, work) in additions.iter().enumerate() {
        writer
            .write_record([
                work.title.as_str(),
                work.releases[0].platform.as_str(),
                "synthetic.gba",
                &format!("synthetic/{index}.gba"),
                work.id.as_str(),
            ])
            .unwrap();
    }
    let bytes = writer.into_inner().unwrap();
    let mut engine = Engine::from_catalogue(catalogue).unwrap();
    let preview = engine.preview_device_import_bytes(&bytes, Some("synthetic.csv"));
    assert_eq!(preview.status, ImportStatus::Ready);
    assert_eq!(preview.summary.unknown, Some(0));
    engine.commit_import(&preview.preview_id).unwrap();
    assert_eq!(engine.device().unwrap().entries.len(), additions.len());
    assert!(engine.device().unwrap().entries.iter().all(|entry| {
        entry.status == DeviceStatus::ResolvedCatalogue && entry.recommendation_eligible
    }));

    for work in &additions {
        assert!(!work.description.is_empty() && !work.mechanics.is_empty());
        assert_eq!(engine.get_work(&work.id).unwrap().work.id, work.id);
        for state in [
            retro_next_core::ui::UiWorkState::Shortlist,
            retro_next_core::ui::UiWorkState::Completed,
            retro_next_core::ui::UiWorkState::Dismissed,
            retro_next_core::ui::UiWorkState::Active,
        ] {
            engine.set_work_state(&work.id, state).unwrap();
        }
        engine
            .tier_action(retro_next_core::ui::TierAction::Rank {
                work_id: work.id.clone(),
                tier_id: Tier::A,
            })
            .unwrap();
    }
    assert!(engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap()
        .top
        .is_none());
    for work in &additions {
        engine
            .tier_action(retro_next_core::ui::TierAction::Unrank {
                work_id: work.id.clone(),
            })
            .unwrap();
    }
    assert!(engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap()
        .top
        .is_some());
}

/// Opt-in local-only verification. No private path, row, digest or inventory
/// total is compiled into the test binary or public fixtures. Expected counts
/// are derived at runtime from the explicitly supplied local input.
#[test]
fn actual_local_device_files_when_supplied() {
    let Some(csv_path) = std::env::var_os("RETRO_TEST_DEVICE_CSV") else {
        return;
    };
    let csv_path = Path::new(&csv_path);
    let csv = std::fs::read(csv_path).unwrap();
    let catalogue: retro_next_core::Catalogue =
        serde_json::from_str(include_str!("../data/retro-catalogue.json")).unwrap();
    let expected_snapshot = snapshot_from_csv(std::str::from_utf8(&csv).unwrap()).unwrap();
    let expected_resolution = resolve_snapshot(&catalogue, &expected_snapshot).unwrap();
    let expected_files = expected_snapshot.titles.len();
    let expected_resolved = expected_resolution
        .entries
        .iter()
        .filter(|entry| entry.canonical_work_id.is_some())
        .count();
    let expected_unknown = expected_files - expected_resolved;
    let expected_added = expected_resolution
        .entries
        .iter()
        .filter(|entry| entry.recommendation_eligible)
        .filter_map(|entry| entry.catalogue_work_id.as_deref())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let mut engine = Engine::from_catalogue(catalogue.clone()).unwrap();
    engine
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    let preview = engine
        .preview_device_import_bytes(&csv, csv_path.file_name().and_then(|name| name.to_str()));
    assert_eq!(
        preview.status,
        ImportStatus::Ready,
        "local CSV validation failed"
    );
    assert_eq!(preview.summary.accepted, Some(expected_files));
    assert_eq!(preview.summary.resolved, Some(expected_resolved));
    assert_eq!(preview.summary.unknown, Some(expected_unknown));
    assert_eq!(preview.summary.added, expected_added);
    engine.commit_import(&preview.preview_id).unwrap();
    let psp = engine
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("psp".into()),
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap();
    assert!(psp.top.is_some());
    assert_eq!(psp.contenders.len(), 3);
    assert!(psp.scope_notice.contains("Sony PlayStation Portable files"));
    assert!(psp.scope_notice.contains("public catalogue joins"));
    assert!(psp
        .scope_notice
        .contains("metadata-only/modified identities"));
    assert!(psp.scope_notice.contains("unique curated eligible works"));
    assert!(psp.top.iter().chain(&psp.contenders).all(|pick| {
        pick.work
            .releases
            .iter()
            .any(|release| release.platform == "psp")
    }));

    let mut old: serde_json::Value =
        serde_json::from_str(&engine.export_local_data().unwrap().json).unwrap();
    old["device"]["catalogue_revision"] = serde_json::json!("2026-12-27");
    let mut migrated =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    migrated
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    migrated.restore_local_data(&old.to_string()).unwrap();
    let report = migrated.health().device_migration.unwrap();
    assert_eq!(
        (report.files, report.unknown),
        (expected_files, expected_unknown)
    );
    assert_eq!(report.from_revision, "2026-12-27");
    assert_eq!(report.to_revision, catalogue.catalogue_revision);
    assert_eq!(migrated.device().unwrap().entries.len(), expected_files);
    assert!(migrated
        .get_recommendations(&PlayRequest {
            scope: PlayScope::Device,
            platform: Some("psp".into()),
            minutes: 0,
            ..PlayRequest::default()
        })
        .unwrap()
        .top
        .is_some());
    let current = migrated.export_local_data().unwrap().json;
    let mut reloaded =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    reloaded.restore_local_data(&current).unwrap();
    assert!(reloaded.health().device_migration.is_none());

    for variable in ["RETRO_TEST_DEVICE_JSON", "RETRO_TEST_DEVICE_RESOLUTION"] {
        let Some(path) = std::env::var_os(variable) else {
            continue;
        };
        let path = Path::new(&path);
        let bytes = std::fs::read(path).unwrap();
        let mut local =
            Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
        local
            .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
            .unwrap();
        let preview = local
            .preview_device_import_bytes(&bytes, path.file_name().and_then(|name| name.to_str()));
        assert_eq!(
            preview.status,
            ImportStatus::Ready,
            "{variable}: local validation failed"
        );
        assert_eq!(preview.summary.accepted, Some(expected_files));
        local.commit_import(&preview.preview_id).unwrap();
        let psp = local
            .get_recommendations(&PlayRequest {
                scope: PlayScope::Device,
                platform: Some("psp".into()),
                minutes: 0,
                ..PlayRequest::default()
            })
            .unwrap();
        assert!(psp.top.is_some(), "{variable} produced no PSP pick");
        assert!(psp
            .top
            .unwrap()
            .work
            .releases
            .iter()
            .any(|release| release.platform == "psp"));
    }
}
