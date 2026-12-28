mod common;

use retro_next_core::import::{merge_steam_csv, STEAM_HOURS_COLUMNS, STEAM_RICH_COLUMNS};
use retro_next_core::{AnchorSource, Engine, PlaytimeStatus, StateAction, TagEvidenceStatus};

fn encode(header: &[String], rows: &[Vec<String>], bom: bool) -> String {
    let mut writer = csv::WriterBuilder::new()
        .has_headers(false)
        .flexible(true)
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    writer.write_record(header).unwrap();
    for row in rows {
        writer.write_record(row).unwrap();
    }
    let bytes = writer.into_inner().unwrap();
    let mut output = String::from_utf8(bytes).unwrap();
    if bom {
        output.insert(0, '\u{feff}');
    }
    output
}

fn hours_header() -> Vec<String> {
    let mut header = vec!["game".into(), "id".into(), "hours".into()];
    header.extend((3..STEAM_HOURS_COLUMNS).map(|index| format!("field_{index}")));
    header
}

fn hours_row(id: &str, hours: &str, name: &str) -> Vec<String> {
    let mut row = vec![name.into(), id.into(), hours.into()];
    row.extend((3..STEAM_HOURS_COLUMNS).map(|_| String::new()));
    row
}

fn rich_header() -> Vec<String> {
    let mut header: Vec<String> = (0..STEAM_RICH_COLUMNS)
        .map(|index| format!("column_{index}"))
        .collect();
    header[0] = "game".into();
    header[1] = "id".into();
    header[2] = "hours".into();
    header[3] = "co-op".into(); // Earlier capability, not a preference tag.
    header[4] = "early access".into();
    header[5] = "online co-op".into();
    header[62] = "1980s".into();
    header[63] = "co-op".into();
    header[64] = "shoot 'em up".into();
    header[65] = "early access".into();
    header[66] = "online co-op".into();
    header[67] = "café".into();
    header
}

fn rich_row(id: &str, hours: &str, name: &str, marked: &[usize]) -> Vec<String> {
    let mut row: Vec<String> = (0..STEAM_RICH_COLUMNS).map(|_| String::new()).collect();
    row[0] = name.into();
    row[1] = id.into();
    row[2] = hours.into();
    for index in marked {
        row[*index] = " X ".into(); // Trim + ASCII-case-insensitive marker.
    }
    row
}

fn fixtures() -> (String, String) {
    let unicode_name = "Café “Quoted” 🎮, Deluxe";
    let hours = encode(
        &hours_header(),
        &[
            hours_row("1", "0.125", unicode_name),
            hours_row("2", "", unicode_name), // Same name; app ID is the key.
            hours_row("3", "1", "No rich row"),
        ],
        true,
    );
    let rich = encode(
        &rich_header(),
        &[
            rich_row("1", "999", "Old name", &[3, 4, 5, 62, 63, 64, 65, 66, 67]),
            rich_row("2", "999", "Old duplicate", &[64]),
            rich_row("4", "999", "Rich-only", &[64]),
        ],
        false,
    );
    (hours, rich)
}

#[test]
fn bom_quotes_unicode_duplicates_and_column_positions_merge_correctly() {
    let (hours, rich) = fixtures();
    let library = merge_steam_csv(&hours, &rich).unwrap();
    assert_eq!(library.apps.len(), 3);
    assert_eq!(
        library.source_evidence.preference_start_column_zero_based,
        62
    );
    assert_eq!(library.source_evidence.hours_rows, 3);
    assert_eq!(library.source_evidence.rich_tag_rows, 3);

    let first = &library.apps[0];
    assert_eq!(first.name, "Café “Quoted” 🎮, Deluxe");
    assert_eq!(first.playtime_minutes, Some(8)); // 0.125h = 7.5m, half-up.
    assert_eq!(
        first.preference_tags,
        vec![
            "1980s",
            "café",
            "co-op",
            "early access",
            "online co-op",
            "shoot 'em up"
        ]
    );
    assert_eq!(
        first
            .preference_tags
            .iter()
            .filter(|tag| *tag == "co-op")
            .count(),
        1
    );

    let second = &library.apps[1];
    assert_eq!(second.name, first.name, "newer name wins");
    assert_eq!(
        second.playtime_minutes, None,
        "newer empty wins over old 999h"
    );
    assert_eq!(second.playtime_status, PlaytimeStatus::NotReported);
    assert_eq!(second.preference_tags, vec!["shoot 'em up"]);

    let third = &library.apps[2];
    assert_eq!(
        third.tag_evidence_status,
        TagEvidenceStatus::NotInRichExport
    );
    assert!(third.preference_tags.is_empty());
    assert!(!library.apps.iter().any(|app| app.app_id == 4));
    assert_eq!(library.summary.apps, 3);
    assert_eq!(library.summary.without_reported_playtime, 1);
    assert_eq!(library.summary.without_rich_tag_evidence, 1);
}

#[test]
fn preview_commit_is_atomic_diff_and_preserves_enabled_state_not_tiers() {
    let (hours, rich) = fixtures();
    let mut engine =
        Engine::from_catalogue(retro_next_core::evaluation::synthetic_catalogue()).unwrap();
    let preview = engine.preview_steam_csv(&hours, &rich).unwrap();
    assert_eq!(
        (
            preview.added,
            preview.removed,
            preview.updated,
            preview.unchanged
        ),
        (3, 0, 0, 0)
    );
    assert!(preview
        .warnings
        .iter()
        .any(|warning| warning.contains("rich-only")));
    engine.commit_steam_csv(&hours, &rich).unwrap();
    assert!(engine.state().retro_tiers.is_empty());
    assert_eq!(engine.state().taste_anchors.len(), 3);
    assert!(engine
        .state()
        .taste_anchors
        .iter()
        .all(|anchor| anchor.source == AnchorSource::Steam));

    let second = engine.preview_steam_csv(&hours, &rich).unwrap();
    assert_eq!((second.added, second.updated, second.unchanged), (0, 0, 3));
    engine
        .apply_state_action(StateAction::SetAnchorEnabled {
            anchor_id: "steam:1".into(),
            value: false,
        })
        .unwrap();
    engine.commit_steam_csv(&hours, &rich).unwrap();
    assert!(
        !engine
            .state()
            .taste_anchors
            .iter()
            .find(|anchor| anchor.id == "steam:1")
            .unwrap()
            .enabled
    );
}

#[test]
fn unified_steam_preview_handle_is_side_effect_free_and_single_use() {
    let (hours, rich) = fixtures();
    let mut engine =
        Engine::from_catalogue(retro_next_core::evaluation::synthetic_catalogue()).unwrap();
    let preview = engine.preview_steam_import(&rich, &hours);
    assert_eq!(preview.status, retro_next_core::ui::ImportStatus::Ready);
    assert_eq!(preview.summary.incoming, 3);
    assert!(engine.state().taste_anchors.is_empty());
    let committed = engine.commit_import(&preview.preview_id).unwrap();
    assert_eq!(committed.status, "committed");
    assert_eq!(engine.state().taste_anchors.len(), 3);
    assert!(engine.commit_import(&preview.preview_id).is_err());
    assert_eq!(engine.get_import_history().len(), 1);

    let expired = engine.preview_steam_import(&rich, &hours);
    let _later = engine.preview_steam_import(&rich, &hours);
    assert!(engine.commit_import(&expired.preview_id).is_err());
}

#[test]
fn invalid_duplicate_bad_or_missing_csv_fields_fail_closed() {
    let (valid_hours, valid_rich) = fixtures();

    let mut header = hours_header();
    header[1] = "app".into();
    let missing = encode(&header, &[], false);
    assert!(merge_steam_csv(&missing, &valid_rich).is_err());

    let mut header = hours_header();
    header.pop();
    let narrow = encode(&header, &[], false);
    assert!(merge_steam_csv(&narrow, &valid_rich).is_err());

    let mut header = rich_header();
    header.pop();
    let narrow = encode(&header, &[], false);
    assert!(merge_steam_csv(&valid_hours, &narrow).is_err());

    let mut header = rich_header();
    header[62] = "not-the-boundary".into();
    let no_boundary = encode(&header, &[], false);
    assert!(merge_steam_csv(&valid_hours, &no_boundary).is_err());

    for invalid in ["-1", "NaN", "inf", "not-a-number"] {
        let hours = encode(&hours_header(), &[hours_row("1", invalid, "Bad")], false);
        assert!(
            merge_steam_csv(&hours, &valid_rich).is_err(),
            "accepted {invalid}"
        );
    }

    let hours = encode(
        &hours_header(),
        &[
            hours_row("1", "1", "One"),
            hours_row("01", "2", "Duplicate numeric ID"),
        ],
        false,
    );
    assert!(merge_steam_csv(&hours, &valid_rich).is_err());

    let rich = encode(
        &rich_header(),
        &[
            rich_row("1", "1", "One", &[]),
            rich_row("1", "2", "Duplicate", &[]),
        ],
        false,
    );
    assert!(merge_steam_csv(&valid_hours, &rich).is_err());

    let hours = encode(&hours_header(), &[hours_row("bad", "1", "Bad ID")], false);
    assert!(merge_steam_csv(&hours, &valid_rich).is_err());

    let mut short_row = hours_row("1", "1", "Short");
    short_row.pop();
    let hours = encode(&hours_header(), &[short_row], false);
    assert!(merge_steam_csv(&hours, &valid_rich).is_err());
}

#[test]
fn steam_formats_auto_detect_when_slots_are_reversed() {
    let (hours, rich) = fixtures();
    let normal = merge_steam_csv(&hours, &rich).unwrap();
    let reversed = merge_steam_csv(&rich, &hours).unwrap();
    assert_eq!(
        serde_json::to_value(normal).unwrap(),
        serde_json::to_value(reversed).unwrap()
    );

    let mut engine =
        Engine::from_catalogue(retro_next_core::evaluation::synthetic_catalogue()).unwrap();
    // The wide slot contains hours and the hours slot contains wide data.
    let preview = engine.preview_steam_import_named(
        &hours,
        &rich,
        Some("newer-hours-10.csv"),
        Some("rich-wide-452.csv"),
    );
    assert_eq!(preview.status, retro_next_core::ui::ImportStatus::Ready);
    engine.commit_import(&preview.preview_id).unwrap();
    assert_eq!(engine.state().taste_anchors.len(), 3);
}

#[test]
fn two_hours_only_files_name_both_inputs_and_request_the_missing_wide_file() {
    let (hours, _rich) = fixtures();
    let mut engine =
        Engine::from_catalogue(retro_next_core::evaluation::synthetic_catalogue()).unwrap();
    let preview = engine.preview_steam_import_named(
        &hours,
        &hours,
        Some("hours-from-wide-slot.csv"),
        Some("hours-from-hours-slot.csv"),
    );
    assert_eq!(preview.status, retro_next_core::ui::ImportStatus::Error);
    let error = &preview.errors[0];
    assert!(error.contains("Both selected Steam files have 10 columns"));
    assert!(error.contains("hours-from-wide-slot.csv"));
    assert!(error.contains("hours-from-hours-slot.csv"));
    assert!(error.contains("452-column rich wide export"));
    assert!(engine.state().taste_anchors.is_empty());
}
