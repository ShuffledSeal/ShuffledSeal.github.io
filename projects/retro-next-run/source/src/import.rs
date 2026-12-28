use crate::error::{CoreError, Result};
use crate::model::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const STEAM_HOURS_COLUMNS: usize = 10;
pub const STEAM_RICH_COLUMNS: usize = 452;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamChange {
    pub app_id: u64,
    pub name: String,
    pub change: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamImportPreview {
    pub summary: SteamSummary,
    pub preference_start_column_zero_based: usize,
    pub added: usize,
    pub removed: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Stable, capped review list. The complete replacement is only committed
    /// by an explicit commit call with the same two CSV payloads.
    pub changes: Vec<SteamChange>,
    pub changes_omitted: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceImportPreview {
    pub catalogue_revision: String,
    pub entries: usize,
    pub eligible_entries: usize,
    pub unique_eligible_works: usize,
    pub metadata_only: usize,
    pub modified: usize,
    pub unresolved: usize,
    pub added_work_ids: Vec<String>,
    pub removed_work_ids: Vec<String>,
    pub limitations: Vec<String>,
}

fn decode_csv(input: &str, what: &str) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    // csv expects UTF-8; stripping a leading BOM is equivalent to utf-8-sig.
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(false)
        .from_reader(input.as_bytes());
    let header = reader
        .headers()?
        .iter()
        .map(|value| value.trim().to_owned())
        .collect::<Vec<_>>();
    if header.is_empty() {
        return Err(CoreError::new(format!("{what} has no header")));
    }
    let mut rows = Vec::new();
    for record in reader.records() {
        rows.push(
            record?
                .iter()
                .map(|value| value.trim().to_owned())
                .collect::<Vec<_>>(),
        );
    }
    Ok((header, rows))
}

fn app_id(row: &[String], what: &str, line: usize) -> Result<u64> {
    let raw = row.get(1).map(String::as_str).unwrap_or_default();
    let parsed = raw
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| CoreError::new(format!("{what} row {line} has invalid app ID {raw:?}")))?;
    Ok(parsed)
}

fn minutes(raw: &str, id: u64) -> Result<Option<u64>> {
    if raw.is_empty() {
        return Ok(None); // Newer empty hours wins; null is not zero or fallback.
    }
    let hours = raw
        .parse::<f64>()
        .map_err(|_| CoreError::new(format!("invalid decimal hours {raw:?} for Steam app {id}")))?;
    if !hours.is_finite() || hours < 0.0 || hours > (u64::MAX as f64 / 60.0) {
        return Err(CoreError::new(format!(
            "hours must be finite and nonnegative for Steam app {id}"
        )));
    }
    // Exports are decimal hours, not ratings. Round half-up to whole minutes.
    Ok(Some((hours * 60.0 + 0.5).floor() as u64))
}

fn digest(input: &str) -> String {
    let bytes = Sha256::digest(input.as_bytes());
    let mut output = String::with_capacity(64);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

/// Strictly merge the newer ten-column hours export with the legacy 452-column
/// rich export. Tags are selected by numeric position from the first `1980s`
/// header, so earlier duplicate capability columns can never leak into taste.
pub fn merge_steam_csv(hours_csv: &str, rich_csv: &str) -> Result<SteamLibrary> {
    merge_steam_csv_named(hours_csv, rich_csv, None, None)
}

/// Detect the two Steam formats by column count and accept either slot order.
/// Names are used only in local validation errors, never as format evidence.
pub fn merge_steam_csv_named(
    hours_csv: &str,
    rich_csv: &str,
    hours_filename: Option<&str>,
    rich_filename: Option<&str>,
) -> Result<SteamLibrary> {
    let hours_name = hours_filename.unwrap_or("newer-hours file");
    let rich_name = rich_filename.unwrap_or("rich-wide file");
    let (first_header, first_rows) = decode_csv(hours_csv, hours_name)?;
    let (second_header, second_rows) = decode_csv(rich_csv, rich_name)?;
    let (hours_csv, rich_csv, hours_header, hours_rows, rich_header, rich_rows) = match (
        first_header.len(),
        second_header.len(),
    ) {
        (STEAM_HOURS_COLUMNS, STEAM_RICH_COLUMNS) => (
            hours_csv,
            rich_csv,
            first_header,
            first_rows,
            second_header,
            second_rows,
        ),
        (STEAM_RICH_COLUMNS, STEAM_HOURS_COLUMNS) => (
            rich_csv,
            hours_csv,
            second_header,
            second_rows,
            first_header,
            first_rows,
        ),
        (STEAM_HOURS_COLUMNS, STEAM_HOURS_COLUMNS) => {
            return Err(CoreError::new(format!(
                    "Both selected Steam files have 10 columns: {hours_name} and {rich_name}. Choose the 452-column rich wide export in either slot; the 10-column file supplies newer hours only and cannot replace preference-tag evidence"
                )));
        }
        (first, second) => {
            return Err(CoreError::new(format!(
                    "Steam import requires one 10-column newer-hours file and one 452-column rich wide file; {hours_name} has {first} columns and {rich_name} has {second}. Slot order and filenames do not matter"
                )));
        }
    };
    if hours_header.get(..3) != Some(&["game".into(), "id".into(), "hours".into()])
        || rich_header.get(..3) != Some(&["game".into(), "id".into(), "hours".into()])
    {
        return Err(CoreError::new(
            "both Steam exports must begin with game,id,hours",
        ));
    }
    let preference_start = rich_header
        .iter()
        .position(|name| name == "1980s")
        .ok_or_else(|| CoreError::new("rich Steam export has no 1980s boundary column"))?;
    let preference_columns: Vec<(usize, String)> = rich_header
        .iter()
        .enumerate()
        .skip(preference_start)
        .filter(|(_, name)| !name.is_empty())
        .map(|(index, name)| (index, name.to_lowercase()))
        .collect();

    let mut hours_by_id = BTreeMap::new();
    for (offset, row) in hours_rows.iter().enumerate() {
        let id = app_id(row, "hours export", offset + 2)?;
        if hours_by_id.insert(id, row).is_some() {
            return Err(CoreError::new(format!(
                "duplicate app ID {id} in newer hours export"
            )));
        }
    }
    let mut rich_by_id = BTreeMap::new();
    for (offset, row) in rich_rows.iter().enumerate() {
        let id = app_id(row, "rich tag export", offset + 2)?;
        if rich_by_id.insert(id, row).is_some() {
            return Err(CoreError::new(format!(
                "duplicate app ID {id} in rich tag export"
            )));
        }
    }

    let mut apps = Vec::with_capacity(hours_by_id.len());
    for (id, newer) in hours_by_id {
        let rich = rich_by_id.get(&id);
        let playtime_minutes = minutes(newer[2].trim(), id)?;
        let mut tags = BTreeSet::new();
        if let Some(rich) = rich {
            for (index, name) in &preference_columns {
                if rich[*index].trim().eq_ignore_ascii_case("x") {
                    tags.insert(name.clone());
                }
            }
        }
        apps.push(SteamApp {
            app_id: id,
            name: newer[0].trim().to_owned(),
            playtime_minutes,
            playtime_status: if playtime_minutes.is_some() {
                PlaytimeStatus::Reported
            } else {
                PlaytimeStatus::NotReported
            },
            preference_tags: tags.into_iter().collect(),
            tag_evidence_status: if rich.is_some() {
                TagEvidenceStatus::Available
            } else {
                TagEvidenceStatus::NotInRichExport
            },
        });
    }
    let summary = summarize(&apps);
    Ok(SteamLibrary {
        schema_version: "1.0".into(),
        private: true,
        distribution: "Local personal playtime evidence. Do not publish or use as the synthetic demo."
            .into(),
        normalization: SteamNormalization {
            merge_key: "app_id".into(),
            hours_precedence: "newer hours export wins for every matching app, including an empty hours cell".into(),
            playtime_unit: "whole minutes, rounded half-up from source decimal hours; null is not zero".into(),
            preference_tag_rule: "x-valued columns by index beginning at the first 1980s column; earlier controller/family/demo/capability columns excluded".into(),
            ranking_rule: "apps sorted by numeric app ID only; no rankings, scores, retro tiers or taste weights generated".into(),
        },
        source_evidence: SteamSourceEvidence {
            hours_rows: hours_rows.len(),
            rich_tag_rows: rich_rows.len(),
            hours_sha256: digest(hours_csv),
            rich_tags_sha256: digest(rich_csv),
            rich_tag_column_count: preference_columns.len(),
            preference_start_column_zero_based: preference_start,
        },
        summary,
        apps,
    })
}

pub fn summarize(apps: &[SteamApp]) -> SteamSummary {
    SteamSummary {
        apps: apps.len(),
        with_reported_playtime: apps.iter().filter(|a| a.playtime_minutes.is_some()).count(),
        without_reported_playtime: apps.iter().filter(|a| a.playtime_minutes.is_none()).count(),
        with_rich_tag_evidence: apps
            .iter()
            .filter(|a| a.tag_evidence_status == TagEvidenceStatus::Available)
            .count(),
        without_rich_tag_evidence: apps
            .iter()
            .filter(|a| a.tag_evidence_status == TagEvidenceStatus::NotInRichExport)
            .count(),
    }
}

pub fn steam_preview(new: &SteamLibrary, old_anchors: &[TasteAnchor]) -> SteamImportPreview {
    let old: BTreeMap<u64, &TasteAnchor> = old_anchors
        .iter()
        .filter(|a| a.source == AnchorSource::Steam)
        .filter_map(|a| a.id.strip_prefix("steam:")?.parse().ok().map(|id| (id, a)))
        .collect();
    let new_ids: BTreeSet<u64> = new.apps.iter().map(|a| a.app_id).collect();
    let old_ids: BTreeSet<u64> = old.keys().copied().collect();
    let added: BTreeSet<u64> = new_ids.difference(&old_ids).copied().collect();
    let removed: BTreeSet<u64> = old_ids.difference(&new_ids).copied().collect();
    let mut changes = Vec::new();
    let mut updated = 0;
    let mut unchanged = 0;
    for app in &new.apps {
        let change = if added.contains(&app.app_id) {
            Some("added")
        } else if let Some(previous) = old.get(&app.app_id) {
            if previous.label == app.name
                && previous.playtime_minutes == app.playtime_minutes
                && previous.preference_tags == app.preference_tags
            {
                unchanged += 1;
                None
            } else {
                updated += 1;
                Some("updated")
            }
        } else {
            None
        };
        if let Some(change) = change {
            changes.push(SteamChange {
                app_id: app.app_id,
                name: app.name.clone(),
                change: change.into(),
            });
        }
    }
    for id in &removed {
        if let Some(previous) = old.get(id) {
            changes.push(SteamChange {
                app_id: *id,
                name: previous.label.clone(),
                change: "removed".into(),
            });
        }
    }
    changes.sort_by_key(|change| (change.app_id, change.change.clone()));
    let omitted = changes.len().saturating_sub(100);
    changes.truncate(100);
    let mut warnings = Vec::new();
    let rich_only_count = new.source_evidence.rich_tag_rows.saturating_sub(
        new.apps
            .iter()
            .filter(|a| a.tag_evidence_status == TagEvidenceStatus::Available)
            .count(),
    );
    if rich_only_count > 0 {
        warnings.push(format!(
            "{rich_only_count} rich-only rows are not imported; newer hours defines the app set"
        ));
    }
    if new.summary.without_rich_tag_evidence > 0 {
        warnings.push(format!(
            "{} apps have no rich tag row and contribute no tag affinity",
            new.summary.without_rich_tag_evidence
        ));
    }
    SteamImportPreview {
        summary: new.summary.clone(),
        preference_start_column_zero_based: new.source_evidence.preference_start_column_zero_based,
        added: added.len(),
        removed: removed.len(),
        updated,
        unchanged,
        changes,
        changes_omitted: omitted,
        warnings,
    }
}

pub fn anchors_from_library(library: &SteamLibrary, existing: &[TasteAnchor]) -> Vec<TasteAnchor> {
    let existing: BTreeMap<&str, &TasteAnchor> = existing
        .iter()
        .filter(|a| a.source == AnchorSource::Steam)
        .map(|a| (a.id.as_str(), a))
        .collect();
    let mut anchors: Vec<_> = library
        .apps
        .iter()
        .map(|app| {
            let id = format!("steam:{}", app.app_id);
            let previous = existing.get(id.as_str()).copied();
            TasteAnchor {
                id,
                source: AnchorSource::Steam,
                label: app.name.clone(),
                playtime_minutes: app.playtime_minutes,
                preference_tags: app.preference_tags.clone(),
                enabled: previous.map(|a| a.enabled).unwrap_or(true),
                global_median_minutes: previous.and_then(|a| a.global_median_minutes),
            }
        })
        .collect();
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    anchors
}

pub fn anchors_from_baseline(baseline: &PreferenceBaseline) -> Vec<TasteAnchor> {
    let mut anchors: Vec<_> = baseline
        .anchors
        .iter()
        .map(|anchor| TasteAnchor {
            id: anchor.anchor_id.clone(),
            source: AnchorSource::Baseline,
            label: anchor.label.clone(),
            // Aggregate groups deliberately carry no personal play history.
            playtime_minutes: None,
            preference_tags: anchor.preference_tags.clone(),
            enabled: true,
            global_median_minutes: None,
        })
        .collect();
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    anchors
}

pub fn anchors_from_demo(demo: &Demo) -> Vec<TasteAnchor> {
    let mut anchors: Vec<_> = demo
        .taste_anchor_evidence
        .iter()
        .map(|anchor| TasteAnchor {
            id: anchor.anchor_id.clone(),
            source: AnchorSource::Synthetic,
            label: anchor.label.clone(),
            playtime_minutes: Some(anchor.synthetic_playtime_minutes),
            preference_tags: anchor.preference_tags.clone(),
            enabled: true,
            global_median_minutes: None,
        })
        .collect();
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    anchors
}
