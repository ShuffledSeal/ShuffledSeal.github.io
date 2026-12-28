use crate::error::{CoreError, Result};
use crate::model::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
struct AliasOwner {
    work_index: usize,
    regions: Vec<String>,
}

type GlobalAliases = BTreeMap<String, Vec<AliasOwner>>;
type ScopedAliases = BTreeMap<(String, String), Vec<AliasOwner>>;

/// Conservative whole-title normalization for scanner titles. The scanner's
/// `metadata.title_key` (already normalized by the scanner) is also accepted as
/// an exact key. There is deliberately no prefix, substring or edit-distance
/// matching here.
pub fn normalize_title(value: &str) -> String {
    let mut normalized = String::new();
    let mut previous_space = true;
    for character in value.chars().flat_map(char::to_lowercase) {
        let character = if character == '&' { ' ' } else { character };
        if character.is_alphanumeric() {
            normalized.push(character);
            previous_space = false;
        } else if !previous_space {
            normalized.push(' ');
            previous_space = true;
        }
    }
    let mut tokens: Vec<_> = normalized.split_whitespace().collect();
    if tokens.len() > 1 && ["the", "a", "an"].contains(&tokens[0]) {
        tokens.remove(0);
    }
    tokens.join(" ")
}

fn platforms_for_system(system: &str) -> Option<&'static [&'static str]> {
    match system {
        "snes" => Some(&["snes"]),
        "gbc" => Some(&["gbc"]),
        "gb" => Some(&["gb"]),
        "gba" => Some(&["gba"]),
        "psp" => Some(&["psp"]),
        "psx" => Some(&["psx"]),
        "gc" => Some(&["gc"]),
        "doom" => Some(&["ms-dos", "windows"]),
        "mame2003plus" => Some(&["arcade"]),
        _ => None,
    }
}

fn string_values(metadata: &Value, key: &str) -> Vec<String> {
    metadata
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn string_value(metadata: &Value, key: &str) -> Option<String> {
    metadata.get(key)?.as_str().map(str::to_owned)
}

fn choose(owners: &[AliasOwner], regions: &[String]) -> Option<Option<usize>> {
    if owners.is_empty() {
        return None;
    }
    let region_specific: Vec<_> = owners
        .iter()
        .filter(|owner| {
            !owner.regions.is_empty() && owner.regions.iter().any(|region| regions.contains(region))
        })
        .collect();
    let candidates: Vec<_> = if region_specific.is_empty() {
        owners
            .iter()
            .filter(|owner| {
                owner.regions.is_empty() || owner.regions.iter().any(|r| regions.contains(r))
            })
            .collect()
    } else {
        region_specific
    };
    let indices: BTreeSet<usize> = candidates.iter().map(|owner| owner.work_index).collect();
    // Some(None) means an exact but ambiguous key: fail closed, never fall back.
    Some((indices.len() == 1).then(|| indices.into_iter().next().expect("one")))
}

fn resolve_title(
    global: &GlobalAliases,
    scoped: &ScopedAliases,
    title: &DeviceTitle,
) -> Option<usize> {
    let platforms = platforms_for_system(&title.system)?;
    let title_key = title
        .metadata
        .get("title_key")
        .and_then(Value::as_str)
        .unwrap_or(&title.title);
    let mut keys = vec![normalize_title(title_key), normalize_title(&title.title)];
    keys.retain(|key| !key.is_empty());
    keys.dedup();
    let regions = string_values(&title.metadata, "regions");
    for key in keys {
        let mut scoped_key_exists = false;
        for platform in platforms {
            let lookup = ((*platform).to_owned(), key.clone());
            if let Some(owners) = scoped.get(&lookup) {
                scoped_key_exists = true;
                match choose(owners, &regions) {
                    Some(Some(index)) => return Some(index),
                    Some(None) => return None,
                    None => {}
                }
            }
        }
        if scoped_key_exists {
            continue;
        }
        if let Some(owners) = global.get(&key) {
            match choose(owners, &regions) {
                Some(Some(index)) => return Some(index),
                Some(None) => return None,
                None => {}
            }
        }
    }
    None
}

struct ExplicitWork {
    id: String,
    work_index: Option<usize>,
}

fn explicit_work(catalogue: &Catalogue, title: &DeviceTitle) -> Result<Option<ExplicitWork>> {
    let Some(value) = title.metadata.get("work_id") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let work_id = value.as_str().ok_or_else(|| {
        CoreError::new(format!(
            "device title {} work_id must be a string",
            title.id
        ))
    })?;
    let work_id = work_id.trim();
    if work_id.is_empty() {
        return Ok(None);
    }
    if work_id.len() > 160
        || work_id.split('-').any(|part| part.is_empty())
        || !work_id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(CoreError::new(format!(
            "device title {} has invalid work_id {work_id:?}; use a lowercase canonical slug such as final-fantasy-type-0 or leave it empty",
            title.id
        )));
    }
    // A valid slug may identify a metadata-only work absent from the public
    // catalogue. Preserve that identity without inventing a public Work, genre,
    // release, or recommendation eligibility.
    let work_index = catalogue.works.iter().position(|work| work.id == work_id);
    Ok(Some(ExplicitWork {
        id: work_id.to_owned(),
        work_index,
    }))
}

fn alias_tables(catalogue: &Catalogue) -> (GlobalAliases, ScopedAliases) {
    let mut global: BTreeMap<String, Vec<AliasOwner>> = BTreeMap::new();
    let mut scoped: BTreeMap<(String, String), Vec<AliasOwner>> = BTreeMap::new();
    for (work_index, work) in catalogue.works.iter().enumerate() {
        let title_key = normalize_title(&work.title);
        global
            .entry(title_key.clone())
            .or_default()
            .push(AliasOwner {
                work_index,
                regions: Vec::new(),
            });
        for release in &work.releases {
            scoped
                .entry((release.platform.clone(), title_key.clone()))
                .or_default()
                .push(AliasOwner {
                    work_index,
                    regions: Vec::new(),
                });
        }
        for alias in &work.aliases {
            let key = normalize_title(&alias.name);
            let owner = AliasOwner {
                work_index,
                regions: alias.regions.clone().unwrap_or_default(),
            };
            if let Some(platforms) = alias
                .platforms
                .as_ref()
                .filter(|platforms| !platforms.is_empty())
            {
                for platform in platforms {
                    scoped
                        .entry((platform.clone(), key.clone()))
                        .or_default()
                        .push(owner.clone());
                }
            } else {
                global.entry(key).or_default().push(owner);
            }
        }
    }
    (global, scoped)
}

/// Resolve the scanner's `titles[]` entirely in Rust. This is a filename/title
/// evidence projection, not a replacement for offline DAT content resolution.
/// Exact public works are canonicalized; every other title remains metadata-only
/// with null public identity and no genres or mechanics.
pub fn resolve_snapshot(
    catalogue: &Catalogue,
    snapshot: &DeviceSnapshot,
) -> Result<DeviceResolution> {
    crate::validate::device_snapshot(snapshot)?;
    let (global, scoped) = alias_tables(catalogue);
    let mut entries = Vec::new();
    let mut present_work_ids = BTreeSet::new();
    let mut unresolved_entry_ids = Vec::new();
    let mut titles: Vec<_> = snapshot.titles.iter().collect();
    titles.sort_by(|a, b| a.id.cmp(&b.id));
    for title in titles {
        let explicit = explicit_work(catalogue, title)?;
        let matched = match explicit.as_ref() {
            Some(explicit) => explicit.work_index,
            None => resolve_title(&global, &scoped, title),
        };
        let work = matched.map(|index| &catalogue.works[index]);
        let metadata = &title.metadata;
        let modified = !string_values(metadata, "modifications").is_empty()
            || string_values(metadata, "rom_flags")
                .iter()
                .any(|flag| flag.eq_ignore_ascii_case("hack"));
        let disc_number = metadata
            .get("disc_number")
            .and_then(Value::as_u64)
            .map(|value| {
                u16::try_from(value).map_err(|_| CoreError::new("disc_number exceeds u16"))
            })
            .transpose()?;
        let status = if work.is_some() {
            if modified {
                DeviceStatus::ResolvedModifiedWork
            } else {
                DeviceStatus::ResolvedCatalogue
            }
        } else if title.title.trim().is_empty() {
            DeviceStatus::Unresolved
        } else {
            DeviceStatus::ResolvedMetadataOnly
        };
        if status == DeviceStatus::Unresolved {
            unresolved_entry_ids.push(title.id.clone());
        }
        let kind = if modified {
            VariantKind::Hack
        } else if work.is_some_and(|work| work.kind == WorkKind::Compilation) {
            VariantKind::Compilation
        } else if disc_number.is_some() {
            VariantKind::Multidisc
        } else {
            VariantKind::Standard
        };
        let release = work.and_then(|work| {
            let platforms = platforms_for_system(&title.system)?;
            work.releases
                .iter()
                .find(|release| platforms.contains(&release.platform.as_str()))
                .map(|release| ReleaseEvidence {
                    platform: release.platform.clone(),
                    year: Some(release.year),
                    source_ids: release.source_ids.clone(),
                    year_basis: "public-curation-after-exact-scanner-title-join".into(),
                })
        });
        let canonical = work
            .map(|work| work.id.clone())
            .or_else(|| explicit.as_ref().map(|explicit| explicit.id.clone()));
        if let Some(work) = work {
            present_work_ids.insert(work.id.clone());
            present_work_ids.extend(work.included_work_ids.iter().cloned());
        } else if let Some(explicit) = &explicit {
            present_work_ids.insert(explicit.id.clone());
        }
        let recommendation_eligible = status == DeviceStatus::ResolvedCatalogue
            && work.is_some_and(|work| work.kind == WorkKind::Game && work.recommendation_eligible);
        entries.push(DeviceEntry {
            device_entry_id: title.id.clone(),
            system: title.system.clone(),
            original_filename: title.original_filename.clone(),
            relative_path: title.relative_path.clone(),
            status,
            canonical_work_id: canonical,
            catalogue_work_id: if status == DeviceStatus::ResolvedCatalogue {
                work.map(|work| work.id.clone())
            } else {
                None
            },
            resolved_title: if status == DeviceStatus::Unresolved {
                None
            } else {
                Some(
                    work.map(|work| work.title.clone())
                        .unwrap_or_else(|| title.title.clone()),
                )
            },
            release,
            match_evidence: MatchEvidence {
                method: if explicit.is_some() {
                    Some(
                        if work.is_some() {
                            "scanner-explicit-catalogue-work-id"
                        } else {
                            "scanner-explicit-metadata-work-id"
                        }
                        .into(),
                    )
                } else {
                    work.map(|_| "scanner-exact-normalized-catalogue-title".into())
                },
                confidence: if work.is_some() { "high" } else { "none" }.into(),
                source_ids: work
                    .map(|work| {
                        work.releases
                            .iter()
                            .flat_map(|release| release.source_ids.clone())
                            .collect::<BTreeSet<_>>()
                            .into_iter()
                            .collect()
                    })
                    .unwrap_or_default(),
                reason: if explicit.is_some() && work.is_some() {
                    "Exact public work ID supplied by the import; no file contents were read."
                        .into()
                } else if explicit.is_some() {
                    "Valid metadata work ID is absent from the public catalogue; identity is retained without genres, release evidence or eligibility.".into()
                } else if work.is_some() {
                    "Exact whole-title/alias join with platform scope; no file contents were read."
                        .into()
                } else {
                    "No unique exact public work alias; metadata remains unknown and feature-free."
                        .into()
                },
            },
            variant: Variant {
                kind,
                regions: string_values(metadata, "regions"),
                languages: string_values(metadata, "languages"),
                translation_languages: string_values(metadata, "translation_languages"),
                fan_translations: string_values(metadata, "fan_translations"),
                modifications: string_values(metadata, "modifications"),
                rom_flags: string_values(metadata, "rom_flags"),
                revision: string_value(metadata, "revision"),
                disc_number,
                included_work_ids: work
                    .map(|work| work.included_work_ids.clone())
                    .unwrap_or_default(),
                parent_work_id: modified.then(|| work.map(|work| work.id.clone())).flatten(),
                mame_romset: string_value(metadata, "mame_romset"),
                mame_cloneof: None,
            },
            recommendation_eligible,
            content_verified: false,
        });
    }
    let resolved = entries
        .iter()
        .filter(|entry| entry.status == DeviceStatus::ResolvedCatalogue)
        .count();
    let eligible = entries
        .iter()
        .filter(|entry| entry.recommendation_eligible)
        .count();
    Ok(DeviceResolution {
        schema_version: "1.0".into(),
        catalogue_revision: catalogue.catalogue_revision.clone(),
        private: true,
        distribution: "Local scanner-derived title evidence. Do not publish.".into(),
        source_device_sha256: None,
        limitations: vec![
            "Scanner titles and filenames only; no content verification, ownership, playability or authenticity claim.".into(),
            "Only exact public whole-title/alias joins receive curated features; all other rows remain feature-free.".into(),
            "Discovery is dynamically excluded by canonical work and compilation tokens across all platforms.".into(),
        ],
        summary: serde_json::json!({
            "device_entries": entries.len(),
            "resolved_catalogue": resolved,
            "recommendation_eligible_device_entries": eligible,
            "unresolved": unresolved_entry_ids.len(),
            "resolver": "rust-exact-scanner-title-v1"
        }),
        entries,
        present_work_ids,
        unresolved_entry_ids,
    })
}
