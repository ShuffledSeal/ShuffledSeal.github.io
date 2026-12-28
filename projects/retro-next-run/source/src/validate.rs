use crate::error::{CoreError, Result};
use crate::model::*;
use std::collections::BTreeSet;

pub fn schema_v1(version: &str, what: &str) -> Result<()> {
    if version.split('.').next() == Some("1") {
        Ok(())
    } else {
        Err(CoreError::new(format!(
            "unsupported {what} schema_version {version:?}; supported major version is 1"
        )))
    }
}

pub fn catalogue(catalogue: &Catalogue) -> Result<()> {
    schema_v1(&catalogue.schema_version, "catalogue")?;
    if !catalogue.deterministic {
        return Err(CoreError::new("catalogue must declare deterministic=true"));
    }
    let genres: BTreeSet<_> = catalogue.taxonomy.genres.iter().collect();
    let mut ids = BTreeSet::new();
    for work in &catalogue.works {
        if work.id.trim().is_empty() || !ids.insert(work.id.as_str()) {
            return Err(CoreError::new(format!(
                "empty or duplicate canonical work ID {:?}",
                work.id
            )));
        }
        if let Some(requirements) = &work.requirements {
            if !matches!(requirements.project_type.as_str(), "mod" | "rom-hack")
                || requirements.base.trim().is_empty()
                || requirements.setup.trim().is_empty()
                || requirements.performance_note.trim().is_empty()
            {
                return Err(CoreError::new(format!(
                    "{} has incomplete public project requirements",
                    work.id
                )));
            }
            if requirements.lightweight == Some(true)
                && requirements
                    .engine
                    .as_deref()
                    .is_none_or(|engine| engine.trim().is_empty())
            {
                return Err(CoreError::new(format!(
                    "{} claims expected lightweight behavior without an engine requirement",
                    work.id
                )));
            }
            if requirements.lightweight.is_some()
                && !requirements.performance_note.contains("untested")
            {
                return Err(CoreError::new(format!(
                    "{} lacks an untested-performance disclosure",
                    work.id
                )));
            }
        }
        for genre in &work.genres {
            if !genres.contains(genre) {
                return Err(CoreError::new(format!(
                    "{} uses unknown genre {genre}",
                    work.id
                )));
            }
        }
        for mechanic in &work.mechanics {
            if !catalogue.taxonomy.mechanics.contains_key(mechanic) {
                return Err(CoreError::new(format!(
                    "{} uses unknown mechanic {mechanic}",
                    work.id
                )));
            }
        }
        if !catalogue
            .taxonomy
            .session_shapes
            .contains_key(&work.session_fit.session)
            || !catalogue
                .taxonomy
                .interruption_tolerance
                .contains_key(&work.session_fit.interruption_tolerance)
            || !catalogue
                .taxonomy
                .handheld_fit
                .contains_key(&work.session_fit.handheld_fit)
        {
            return Err(CoreError::new(format!(
                "{} has an unknown session-fit value",
                work.id
            )));
        }
        for release in &work.releases {
            if !catalogue.platforms.contains_key(&release.platform) {
                return Err(CoreError::new(format!(
                    "{} has unknown platform {}",
                    work.id, release.platform
                )));
            }
            if release.year < catalogue.scope.minimum_original_year
                || release.year > catalogue.scope.maximum_original_year
            {
                return Err(CoreError::new(format!(
                    "{} release year {} is outside the declared retro scope",
                    work.id, release.year
                )));
            }
            for source in &release.source_ids {
                if !catalogue.sources.contains_key(source) {
                    return Err(CoreError::new(format!(
                        "{} references unknown source {source}",
                        work.id
                    )));
                }
            }
        }
        for provenance in &work.provenance {
            if !catalogue.sources.contains_key(&provenance.source_id) {
                return Err(CoreError::new(format!(
                    "{} references unknown provenance source {}",
                    work.id, provenance.source_id
                )));
            }
        }
    }
    for work in &catalogue.works {
        if let Some(base_work_id) = work
            .requirements
            .as_ref()
            .and_then(|requirements| requirements.base_work_id.as_deref())
        {
            if base_work_id == work.id || !ids.contains(base_work_id) {
                return Err(CoreError::new(format!(
                    "{} has an unknown or self-referential base work",
                    work.id
                )));
            }
        }
    }
    let mut discovery_ids = BTreeSet::new();
    for discovery in &catalogue.discovery_pool {
        if !ids.contains(discovery.work_id.as_str()) {
            return Err(CoreError::new(format!(
                "discovery references unknown work {}",
                discovery.work_id
            )));
        }
        if !discovery_ids.insert(&discovery.work_id) {
            return Err(CoreError::new(format!(
                "duplicate discovery work {}",
                discovery.work_id
            )));
        }
    }
    Ok(())
}

pub fn device_snapshot(snapshot: &DeviceSnapshot) -> Result<()> {
    schema_v1(&snapshot.schema_version, "device snapshot")?;
    let mut ids = BTreeSet::new();
    for title in &snapshot.titles {
        if title.id.is_empty() || !ids.insert(&title.id) {
            return Err(CoreError::new(format!(
                "empty or duplicate device title ID {:?}",
                title.id
            )));
        }
        if title.relative_path.trim().is_empty() || !snapshot.systems.contains_key(&title.system) {
            return Err(CoreError::new(format!(
                "device title {} has an empty path or unknown system",
                title.id
            )));
        }
    }
    Ok(())
}

pub fn device_resolution(resolution: &DeviceResolution) -> Result<()> {
    schema_v1(&resolution.schema_version, "device resolution")?;
    if !resolution.private {
        return Err(CoreError::new("device resolution must be marked private"));
    }
    let mut ids = BTreeSet::new();
    let mut unresolved = BTreeSet::new();
    for entry in &resolution.entries {
        if entry.device_entry_id.is_empty() || !ids.insert(&entry.device_entry_id) {
            return Err(CoreError::new(format!(
                "empty or duplicate device entry ID {:?}",
                entry.device_entry_id
            )));
        }
        if entry.content_verified {
            return Err(CoreError::new(format!(
                "{} claims content verification; filename evidence cannot do so",
                entry.device_entry_id
            )));
        }
        match entry.status {
            DeviceStatus::Unresolved => {
                unresolved.insert(&entry.device_entry_id);
                if entry.canonical_work_id.is_some()
                    || entry.catalogue_work_id.is_some()
                    || entry.resolved_title.is_some()
                    || entry.release.is_some()
                    || entry.recommendation_eligible
                {
                    return Err(CoreError::new(format!(
                        "unresolved entry {} contains resolved identity or eligibility",
                        entry.device_entry_id
                    )));
                }
            }
            DeviceStatus::ResolvedMetadataOnly | DeviceStatus::ResolvedModifiedWork => {
                if entry.recommendation_eligible {
                    return Err(CoreError::new(format!(
                        "metadata-only/modified entry {} cannot be recommendation eligible",
                        entry.device_entry_id
                    )));
                }
            }
            DeviceStatus::ResolvedCatalogue => {
                if entry.canonical_work_id.is_none() || entry.catalogue_work_id.is_none() {
                    return Err(CoreError::new(format!(
                        "resolved catalogue entry {} lacks canonical identity",
                        entry.device_entry_id
                    )));
                }
            }
        }
        if entry.variant.kind == VariantKind::Hack && entry.recommendation_eligible {
            return Err(CoreError::new(format!(
                "modified/hack entry {} cannot be recommendation eligible",
                entry.device_entry_id
            )));
        }
        // Compilation variants may be evidence for an ordinary canonical work.
        // Canonical deduplication prevents multiplication. A public compilation
        // can be picked only from explicit local device/owned evidence, never
        // from the generic ordinary-game Discover pool.
    }
    let declared: BTreeSet<_> = resolution.unresolved_entry_ids.iter().collect();
    if declared != unresolved {
        return Err(CoreError::new(
            "unresolved_entry_ids does not match entry statuses",
        ));
    }
    Ok(())
}

pub fn device_for_catalogue(resolution: &DeviceResolution, catalogue: &Catalogue) -> Result<()> {
    device_resolution(resolution)?;
    if resolution.catalogue_revision != catalogue.catalogue_revision {
        return Err(CoreError::new(format!(
            "device catalogue revision {} does not match loaded catalogue {}; rebuild the offline join",
            resolution.catalogue_revision, catalogue.catalogue_revision
        )));
    }
    let works: BTreeSet<&str> = catalogue.works.iter().map(|w| w.id.as_str()).collect();
    for entry in &resolution.entries {
        if entry.status == DeviceStatus::ResolvedCatalogue {
            let id = entry.catalogue_work_id.as_deref().ok_or_else(|| {
                CoreError::new("resolved catalogue entry lacks catalogue_work_id")
            })?;
            if !works.contains(id) {
                return Err(CoreError::new(format!(
                    "device entry {} references unknown public work {id}",
                    entry.device_entry_id
                )));
            }
        }
    }
    Ok(())
}

pub fn steam_library(library: &SteamLibrary) -> Result<()> {
    schema_v1(&library.schema_version, "Steam library")?;
    if !library.private {
        return Err(CoreError::new("Steam library must be marked private"));
    }
    if library.normalization.merge_key != "app_id" {
        return Err(CoreError::new("Steam merge key must be app_id"));
    }
    let mut ids = BTreeSet::new();
    for app in &library.apps {
        if app.app_id == 0 || !ids.insert(app.app_id) {
            return Err(CoreError::new(format!(
                "zero or duplicate Steam app ID {}",
                app.app_id
            )));
        }
        if app.name.trim().is_empty() {
            return Err(CoreError::new(format!(
                "Steam app {} has no name",
                app.app_id
            )));
        }
        let reported = app.playtime_status == PlaytimeStatus::Reported;
        if reported != app.playtime_minutes.is_some() {
            return Err(CoreError::new(format!(
                "Steam app {} has contradictory playtime status/value",
                app.app_id
            )));
        }
        let mut tags = BTreeSet::new();
        for tag in &app.preference_tags {
            let normalized = tag.trim().to_lowercase();
            if normalized.is_empty() || !tags.insert(normalized) {
                return Err(CoreError::new(format!(
                    "Steam app {} has empty or duplicate preference tags",
                    app.app_id
                )));
            }
        }
        if app.tag_evidence_status == TagEvidenceStatus::NotInRichExport
            && !app.preference_tags.is_empty()
        {
            return Err(CoreError::new(format!(
                "Steam app {} has tags despite no rich export row",
                app.app_id
            )));
        }
    }
    Ok(())
}

pub fn preference_baseline(baseline: &PreferenceBaseline) -> Result<()> {
    schema_v1(&baseline.schema_version, "preference baseline")?;
    if baseline.kind != "retro-next-run.preference-baseline" {
        return Err(CoreError::new("wrong preference baseline kind"));
    }
    let mut ids = BTreeSet::new();
    for anchor in &baseline.anchors {
        if !anchor.anchor_id.starts_with("baseline:") || !ids.insert(&anchor.anchor_id) {
            return Err(CoreError::new(
                "baseline anchors must have unique baseline:* IDs",
            ));
        }
        if anchor.label.trim().is_empty() || anchor.preference_tags.is_empty() {
            return Err(CoreError::new(
                "baseline anchors require a label and non-personal default tags",
            ));
        }
    }
    Ok(())
}

pub fn demo(demo: &Demo) -> Result<()> {
    schema_v1(&demo.schema_version, "demo")?;
    if !demo.synthetic || !demo.anonymised || !demo.profile.id.starts_with("synthetic:") {
        return Err(CoreError::new(
            "demo must use explicit synthetic namespaces",
        ));
    }
    let mut ids = BTreeSet::new();
    for anchor in &demo.taste_anchor_evidence {
        if !anchor.anchor_id.starts_with("synthetic:") || !ids.insert(&anchor.anchor_id) {
            return Err(CoreError::new(
                "demo anchors must have unique synthetic:* IDs",
            ));
        }
    }
    Ok(())
}
