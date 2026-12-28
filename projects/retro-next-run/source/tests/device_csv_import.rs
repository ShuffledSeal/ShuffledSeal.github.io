use retro_next_core::device_import::{
    device_input_from_bytes, snapshot_from_csv, DeviceInput, MAX_DEVICE_IMPORT_BYTES,
    MAX_DEVICE_ROWS,
};
use retro_next_core::evaluation::{synthetic_catalogue, synthetic_device};
use retro_next_core::scanner::resolve_snapshot;
use retro_next_core::ui::{ImportStatus, PlayRequest, PlayScope};
use retro_next_core::{AnchorSource, DeviceStatus, Engine, Tier};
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
fn public_baseline_is_aggregate_tag_only_and_native_psp_lane_is_not_empty() {
    let mut engine =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    engine
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    assert!(engine.health().preference_baseline);
    assert!(engine.state().taste_anchors.iter().all(|anchor| {
        anchor.source == AnchorSource::Baseline
            && anchor.id.starts_with("baseline:")
            && anchor.playtime_minutes.is_none()
            && anchor.global_median_minutes.is_none()
    }));
    let encoded = include_str!("../data/preference-baseline.json");
    assert!(!encoded.contains("playtime_minutes"));
    assert!(!encoded.contains("relative_path"));
}

/// Opt-in local-only verification. No private path or row is compiled into the
/// test binary or public fixtures. Set RETRO_TEST_DEVICE_CSV to the audited
/// 1126-row file; optional JSON/RESOLUTION variables check those actual files.
#[test]
fn actual_local_device_files_when_supplied() {
    let Some(csv_path) = std::env::var_os("RETRO_TEST_DEVICE_CSV") else {
        return;
    };
    let csv_path = Path::new(&csv_path);
    let csv = std::fs::read(csv_path).unwrap();
    let mut engine =
        Engine::from_catalogue_json(include_str!("../data/retro-catalogue.json")).unwrap();
    engine
        .load_preference_baseline_json(include_str!("../data/preference-baseline.json"))
        .unwrap();
    let preview = engine
        .preview_device_import_bytes(&csv, csv_path.file_name().and_then(|name| name.to_str()));
    assert_eq!(preview.status, ImportStatus::Ready, "{:?}", preview.errors);
    assert_eq!(preview.summary.accepted, Some(1126));
    assert_eq!(preview.summary.resolved, Some(1113));
    assert_eq!(preview.summary.unknown, Some(13));
    assert_eq!(preview.summary.added, 249);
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
    assert!(psp
        .scope_notice
        .contains("114 Sony PlayStation Portable files"));
    assert!(psp.scope_notice.contains("40 public catalogue joins"));
    assert!(psp
        .scope_notice
        .contains("74 metadata-only/modified identities"));
    assert!(psp
        .scope_notice
        .contains("39 unique curated eligible works"));
    assert!(psp.top.iter().chain(&psp.contenders).all(|pick| {
        pick.work
            .releases
            .iter()
            .any(|release| release.platform == "psp")
    }));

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
            "{variable}: {:?}",
            preview.errors
        );
        assert_eq!(preview.summary.accepted, Some(1126));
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
