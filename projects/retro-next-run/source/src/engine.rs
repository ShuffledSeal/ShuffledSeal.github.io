use crate::error::{CoreError, Result};
use crate::import::{
    anchors_from_demo, anchors_from_library, merge_steam_csv, steam_preview, DeviceImportPreview,
    SteamImportPreview,
};
use crate::model::*;
use crate::recommend::{
    self, PreparedCatalogue, RecommendationResponse, ScoreMode, ALGORITHM_VERSION,
};
use crate::ui::{DeviceMigrationReport, ImportHistoryEntry, PendingImport, PendingTier};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogueMetadata {
    pub schema_version: String,
    pub catalogue_revision: String,
    pub algorithm_version: String,
    pub state_namespace: String,
    pub works: usize,
    pub recommendation_eligible_works: usize,
    pub discovery_works: usize,
    pub device_loaded: bool,
}

#[derive(Debug, Clone)]
pub struct Engine {
    pub(crate) prepared: PreparedCatalogue,
    pub(crate) state: UserState,
    pub(crate) device: Option<DeviceResolution>,
    pub(crate) device_migration: Option<DeviceMigrationReport>,
    pub(crate) demo: Option<Demo>,
    pub(crate) pending_import: Option<PendingImport>,
    pub(crate) pending_tier: Option<PendingTier>,
    pub(crate) import_history: Vec<ImportHistoryEntry>,
    pub(crate) tier_undo: Vec<BTreeMap<Tier, Vec<String>>>,
    pub(crate) tier_redo: Vec<BTreeMap<Tier, Vec<String>>>,
    pub(crate) preview_counter: u64,
    pub(crate) tier_revision: u64,
    pub(crate) storage_available: bool,
}

impl Engine {
    /// Parse, validate and prepare the public catalogue once. No network,
    /// filesystem, personal import or roguelite state is consulted.
    pub fn from_catalogue_json(json: &str) -> Result<Self> {
        let catalogue: Catalogue = serde_json::from_str(json)?;
        Self::from_catalogue(catalogue)
    }

    pub fn from_catalogue(catalogue: Catalogue) -> Result<Self> {
        Ok(Self {
            prepared: PreparedCatalogue::new(catalogue)?,
            state: UserState::default(),
            device: None,
            device_migration: None,
            demo: None,
            pending_import: None,
            pending_tier: None,
            import_history: Vec::new(),
            tier_undo: Vec::new(),
            tier_redo: Vec::new(),
            preview_counter: 0,
            tier_revision: 0,
            storage_available: false,
        })
    }

    pub fn catalogue(&self) -> &Catalogue {
        &self.prepared.catalogue
    }

    pub fn state(&self) -> &UserState {
        &self.state
    }

    pub fn device(&self) -> Option<&DeviceResolution> {
        self.device.as_ref()
    }

    pub fn metadata(&self) -> CatalogueMetadata {
        CatalogueMetadata {
            schema_version: self.catalogue().schema_version.clone(),
            catalogue_revision: self.catalogue().catalogue_revision.clone(),
            algorithm_version: ALGORITHM_VERSION.into(),
            state_namespace: STATE_NAMESPACE.into(),
            works: self.catalogue().works.len(),
            recommendation_eligible_works: self
                .catalogue()
                .works
                .iter()
                .filter(|work| work.recommendation_eligible)
                .count(),
            discovery_works: self.catalogue().discovery_pool.len(),
            device_loaded: self.device.is_some(),
        }
    }

    pub fn recommend(&self, request: &RecommendationRequest) -> Result<RecommendationResponse> {
        recommend::recommend(
            &self.prepared,
            &self.state,
            self.device.as_ref(),
            request,
            ScoreMode::Full,
        )
    }

    pub fn recommend_with_mode(
        &self,
        request: &RecommendationRequest,
        mode: ScoreMode,
    ) -> Result<RecommendationResponse> {
        recommend::recommend(
            &self.prepared,
            &self.state,
            self.device.as_ref(),
            request,
            mode,
        )
    }

    pub fn preview_steam_csv(&self, hours_csv: &str, rich_csv: &str) -> Result<SteamImportPreview> {
        let library = merge_steam_csv(hours_csv, rich_csv)?;
        Ok(steam_preview(&library, &self.state.taste_anchors))
    }

    /// Atomically replace only Steam anchors after full validation. Existing
    /// enabled flags and optional medians survive by app ID; retro tiers and
    /// work states are not touched.
    pub fn commit_steam_csv(
        &mut self,
        hours_csv: &str,
        rich_csv: &str,
    ) -> Result<SteamImportPreview> {
        let library = merge_steam_csv(hours_csv, rich_csv)?;
        let preview = steam_preview(&library, &self.state.taste_anchors);
        self.replace_steam_library(library)?;
        Ok(preview)
    }

    pub fn replace_steam_library(&mut self, library: SteamLibrary) -> Result<()> {
        crate::validate::steam_library(&library)?;
        self.state.taste_anchors = anchors_from_library(&library, &self.state.taste_anchors);
        self.demo = None;
        self.state.revision += 1;
        Ok(())
    }

    pub fn replace_steam_library_json(&mut self, json: &str) -> Result<SteamImportPreview> {
        let library: SteamLibrary = serde_json::from_str(json)?;
        crate::validate::steam_library(&library)?;
        let preview = steam_preview(&library, &self.state.taste_anchors);
        self.replace_steam_library(library)?;
        Ok(preview)
    }

    pub fn load_preference_baseline(&mut self, baseline: PreferenceBaseline) -> Result<()> {
        crate::validate::preference_baseline(&baseline)?;
        self.state.taste_anchors = crate::import::anchors_from_baseline(&baseline);
        self.demo = None;
        self.state.revision += 1;
        Ok(())
    }

    pub fn load_preference_baseline_json(&mut self, json: &str) -> Result<()> {
        self.load_preference_baseline(serde_json::from_str(json)?)
    }

    pub fn load_demo(&mut self, demo: Demo) -> Result<()> {
        crate::validate::demo(&demo)?;
        self.state.taste_anchors = anchors_from_demo(&demo);
        self.demo = Some(demo);
        self.state.revision += 1;
        Ok(())
    }

    pub fn load_demo_json(&mut self, json: &str) -> Result<()> {
        self.load_demo(serde_json::from_str(json)?)
    }

    fn eligible_device_works(resolution: &DeviceResolution) -> BTreeSet<String> {
        resolution
            .entries
            .iter()
            .filter(|entry| entry.recommendation_eligible)
            .filter_map(|entry| entry.catalogue_work_id.clone())
            .collect()
    }

    pub(crate) fn prepare_device(
        &self,
        resolution: DeviceResolution,
    ) -> Result<(DeviceResolution, Option<DeviceMigrationReport>)> {
        if resolution.catalogue_revision == self.catalogue().catalogue_revision {
            crate::validate::device_for_catalogue(&resolution, self.catalogue())?;
            return Ok((resolution, None));
        }
        let previous = Self::eligible_device_works(&resolution);
        let from_revision = resolution.catalogue_revision.clone();
        let migrated = crate::scanner::migrate_resolution(self.catalogue(), &resolution)?;
        let incoming = Self::eligible_device_works(&migrated);
        let report = DeviceMigrationReport {
            from_revision,
            to_revision: self.catalogue().catalogue_revision.clone(),
            files: migrated.entries.len(),
            resolved: migrated
                .entries
                .iter()
                .filter(|entry| entry.canonical_work_id.is_some())
                .count(),
            unknown: migrated
                .entries
                .iter()
                .filter(|entry| entry.canonical_work_id.is_none())
                .count(),
            added: incoming.difference(&previous).count(),
            removed: previous.difference(&incoming).count(),
        };
        Ok((migrated, Some(report)))
    }

    pub fn preview_device(&self, resolution: &DeviceResolution) -> Result<DeviceImportPreview> {
        let migrated;
        let resolution = if resolution.catalogue_revision == self.catalogue().catalogue_revision {
            resolution
        } else {
            migrated = self.prepare_device(resolution.clone())?.0;
            &migrated
        };
        crate::validate::device_for_catalogue(resolution, self.catalogue())?;
        let eligible: BTreeSet<String> = resolution
            .entries
            .iter()
            .filter(|entry| {
                entry.status == DeviceStatus::ResolvedCatalogue && entry.recommendation_eligible
            })
            .filter_map(|entry| entry.catalogue_work_id.clone())
            .collect();
        let previous: BTreeSet<String> = self
            .device
            .as_ref()
            .map(|device| {
                device
                    .entries
                    .iter()
                    .filter(|entry| {
                        entry.status == DeviceStatus::ResolvedCatalogue
                            && entry.recommendation_eligible
                    })
                    .filter_map(|entry| entry.catalogue_work_id.clone())
                    .collect()
            })
            .unwrap_or_default();
        Ok(DeviceImportPreview {
            catalogue_revision: resolution.catalogue_revision.clone(),
            entries: resolution.entries.len(),
            eligible_entries: resolution
                .entries
                .iter()
                .filter(|entry| entry.recommendation_eligible)
                .count(),
            unique_eligible_works: eligible.len(),
            metadata_only: resolution
                .entries
                .iter()
                .filter(|entry| entry.status == DeviceStatus::ResolvedMetadataOnly)
                .count(),
            modified: resolution
                .entries
                .iter()
                .filter(|entry| entry.status == DeviceStatus::ResolvedModifiedWork)
                .count(),
            unresolved: resolution
                .entries
                .iter()
                .filter(|entry| entry.status == DeviceStatus::Unresolved)
                .count(),
            added_work_ids: eligible.difference(&previous).cloned().collect(),
            removed_work_ids: previous.difference(&eligible).cloned().collect(),
            limitations: resolution.limitations.clone(),
        })
    }

    pub fn commit_device(&mut self, resolution: DeviceResolution) -> Result<DeviceImportPreview> {
        let (resolution, _) = self.prepare_device(resolution)?;
        let preview = self.preview_device(&resolution)?;
        self.device = Some(resolution);
        self.device_migration = None;
        // Deliberately no state/tier migration: removing or replacing filenames
        // cannot erase a user's independent retro judgments.
        Ok(preview)
    }

    pub fn preview_device_json(&self, json: &str) -> Result<DeviceImportPreview> {
        let resolution: DeviceResolution = serde_json::from_str(json)?;
        self.preview_device(&resolution)
    }

    pub fn commit_device_json(&mut self, json: &str) -> Result<DeviceImportPreview> {
        self.commit_device(serde_json::from_str(json)?)
    }

    pub fn remove_device(&mut self) {
        self.device = None;
        self.device_migration = None;
    }

    pub fn export_state_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(&self.state)?)
    }

    pub fn replace_state_json(&mut self, json: &str) -> Result<()> {
        let state: UserState = serde_json::from_str(json)?;
        self.validate_state(&state)?;
        if state
            .taste_anchors
            .iter()
            .any(|anchor| anchor.source != AnchorSource::Synthetic)
        {
            self.demo = None;
        }
        self.state = state;
        Ok(())
    }

    pub fn reset_state(&mut self) {
        self.state = UserState::default();
        self.demo = None;
    }

    pub(crate) fn validate_state(&self, state: &UserState) -> Result<()> {
        crate::validate::schema_v1(&state.schema_version, "user state")?;
        if state.state_namespace != STATE_NAMESPACE {
            return Err(CoreError::new(format!(
                "wrong state namespace {:?}; expected {STATE_NAMESPACE:?}; roguelite tiers are never read",
                state.state_namespace
            )));
        }
        let mut anchors = BTreeSet::new();
        for anchor in &state.taste_anchors {
            let namespace_ok = match anchor.source {
                AnchorSource::Steam => anchor
                    .id
                    .strip_prefix("steam:")
                    .is_some_and(|id| id.parse::<u64>().ok().is_some_and(|id| id > 0)),
                AnchorSource::Synthetic => anchor.id.starts_with("synthetic:"),
                AnchorSource::Baseline => anchor.id.starts_with("baseline:"),
            };
            if !namespace_ok || !anchors.insert(&anchor.id) {
                return Err(CoreError::new(format!(
                    "invalid or duplicate taste-anchor namespace {:?}",
                    anchor.id
                )));
            }
        }
        let mut tiered = BTreeSet::new();
        for (tier, ids) in &state.retro_tiers {
            let mut positions = BTreeSet::new();
            for (position, id) in ids.iter().enumerate() {
                if self.catalogue().works.iter().all(|work| &work.id != id) {
                    return Err(CoreError::new(format!(
                        "tier {:?} references unknown work {id}",
                        tier
                    )));
                }
                if !tiered.insert(id) || !positions.insert(position) {
                    return Err(CoreError::new(format!(
                        "work {id} occurs in more than one retro tier position"
                    )));
                }
            }
        }
        for id in state.owned_elsewhere.iter().chain(state.work_states.keys()) {
            if self.catalogue().works.iter().all(|work| &work.id != id) {
                return Err(CoreError::new(format!(
                    "state references unknown work {id}"
                )));
            }
        }
        let mut previous_sequence = 0;
        for event in &state.history {
            if event.sequence <= previous_sequence {
                return Err(CoreError::new(
                    "state history sequence is not strictly increasing",
                ));
            }
            previous_sequence = event.sequence;
        }
        if state.revision < previous_sequence {
            return Err(CoreError::new("state revision predates its history"));
        }
        Ok(())
    }

    fn snapshot(&self, work_id: &str) -> StateSnapshot {
        let (tier, tier_position) = recommend::direct_tier(&self.state, work_id)
            .map(|(tier, position)| (Some(tier), Some(position)))
            .unwrap_or((None, None));
        StateSnapshot {
            status: self
                .state
                .work_states
                .get(work_id)
                .map(|work| work.status)
                .unwrap_or_default(),
            tier,
            tier_position,
        }
    }

    fn restore_snapshot(&mut self, work_id: &str, snapshot: &StateSnapshot) {
        if snapshot.status == WorkStatus::None {
            self.state.work_states.remove(work_id);
        } else {
            self.state.work_states.insert(
                work_id.into(),
                WorkState {
                    status: snapshot.status,
                },
            );
        }
        for ids in self.state.retro_tiers.values_mut() {
            ids.retain(|id| id != work_id);
        }
        if let Some(tier) = snapshot.tier {
            let ids = self.state.retro_tiers.entry(tier).or_default();
            ids.insert(
                snapshot.tier_position.unwrap_or(0).min(ids.len()),
                work_id.into(),
            );
        }
        self.state.retro_tiers.retain(|_, ids| !ids.is_empty());
    }

    pub fn apply_state_action(&mut self, action: StateAction) -> Result<&UserState> {
        match action {
            StateAction::SetAnchorEnabled { anchor_id, value } => {
                let anchor = self
                    .state
                    .taste_anchors
                    .iter_mut()
                    .find(|anchor| anchor.id == anchor_id)
                    .ok_or_else(|| CoreError::new(format!("unknown anchor {anchor_id}")))?;
                anchor.enabled = value;
                self.state.revision += 1;
                return Ok(&self.state);
            }
            StateAction::SetOwnedElsewhere { work_id, value } => {
                self.ensure_work(&work_id)?;
                if value {
                    self.state.owned_elsewhere.insert(work_id);
                } else {
                    self.state.owned_elsewhere.remove(&work_id);
                }
                self.state.revision += 1;
                return Ok(&self.state);
            }
            _ => {}
        }

        let (work_id, operation) = match &action {
            StateAction::Shortlist { work_id, .. } => (work_id.clone(), "shortlist"),
            StateAction::Complete { work_id, .. } => (work_id.clone(), "complete"),
            StateAction::Dismiss { work_id, .. } => (work_id.clone(), "dismiss"),
            StateAction::SetTier { work_id, .. } => (work_id.clone(), "set_tier"),
            StateAction::UndoLatest { work_id } => (work_id.clone(), "undo_latest"),
            StateAction::Restore { event_sequence } => {
                let event = self
                    .state
                    .history
                    .iter()
                    .find(|event| event.sequence == *event_sequence)
                    .ok_or_else(|| CoreError::new("unknown state event sequence"))?;
                (event.work_id.clone(), "restore")
            }
            StateAction::SetAnchorEnabled { .. } | StateAction::SetOwnedElsewhere { .. } => {
                unreachable!()
            }
        };
        self.ensure_work(&work_id)?;
        let before = self.snapshot(&work_id);
        match action {
            StateAction::Shortlist { value, .. } => {
                self.set_status(&work_id, WorkStatus::Shortlisted, value)
            }
            StateAction::Complete { value, .. } => {
                self.set_status(&work_id, WorkStatus::Completed, value)
            }
            StateAction::Dismiss { value, .. } => {
                self.set_status(&work_id, WorkStatus::Dismissed, value)
            }
            StateAction::SetTier { tier, position, .. } => {
                for ids in self.state.retro_tiers.values_mut() {
                    ids.retain(|id| id != &work_id);
                }
                if let Some(tier) = tier {
                    let ids = self.state.retro_tiers.entry(tier).or_default();
                    ids.insert(
                        position.unwrap_or(ids.len()).min(ids.len()),
                        work_id.clone(),
                    );
                }
                self.state.retro_tiers.retain(|_, ids| !ids.is_empty());
            }
            StateAction::UndoLatest { .. } => {
                let snapshot = self
                    .state
                    .history
                    .iter()
                    .rev()
                    .find(|event| event.work_id == work_id)
                    .map(|event| event.before.clone())
                    .ok_or_else(|| CoreError::new("no event to undo for this work"))?;
                self.restore_snapshot(&work_id, &snapshot);
            }
            StateAction::Restore { event_sequence } => {
                let snapshot = self
                    .state
                    .history
                    .iter()
                    .find(|event| event.sequence == event_sequence)
                    .map(|event| event.before.clone())
                    .expect("event checked above");
                self.restore_snapshot(&work_id, &snapshot);
            }
            _ => unreachable!(),
        }
        let after = self.snapshot(&work_id);
        if before != after {
            let sequence = self.state.history.last().map(|e| e.sequence).unwrap_or(0) + 1;
            self.state.history.push(StateEvent {
                sequence,
                work_id,
                operation: operation.into(),
                before,
                after,
            });
            self.state.revision += 1;
        }
        Ok(&self.state)
    }

    fn set_status(&mut self, work_id: &str, target: WorkStatus, value: bool) {
        let current = self
            .state
            .work_states
            .get(work_id)
            .map(|work| work.status)
            .unwrap_or_default();
        let status = if value {
            target
        } else if current == target {
            WorkStatus::None
        } else {
            current
        };
        if status == WorkStatus::None {
            self.state.work_states.remove(work_id);
        } else {
            self.state
                .work_states
                .insert(work_id.into(), WorkState { status });
        }
    }

    fn ensure_work(&self, work_id: &str) -> Result<()> {
        if self.catalogue().works.iter().any(|work| work.id == work_id) {
            Ok(())
        } else {
            Err(CoreError::new(format!("unknown canonical work {work_id}")))
        }
    }

    /// Stable JSON-in/JSON-out native interface. JS file/storage/DOM adapters
    /// can use exactly the same contract as the WASM methods.
    pub fn dispatch_json(&mut self, call: &str) -> Result<String> {
        let call: EngineCall = serde_json::from_str(call)?;
        let value = match call {
            EngineCall::CatalogueMetadata => serde_json::to_value(self.metadata())?,
            EngineCall::PreviewSteam {
                hours_csv,
                rich_csv,
            } => serde_json::to_value(self.preview_steam_csv(&hours_csv, &rich_csv)?)?,
            EngineCall::CommitSteam {
                hours_csv,
                rich_csv,
            } => serde_json::to_value(self.commit_steam_csv(&hours_csv, &rich_csv)?)?,
            EngineCall::ReplaceSteamLibrary { json } => {
                serde_json::to_value(self.replace_steam_library_json(&json)?)?
            }
            EngineCall::LoadDemo { json } => {
                self.load_demo_json(&json)?;
                serde_json::to_value(self.export_state_json()?)?
            }
            EngineCall::PreviewDevice { json } => {
                serde_json::to_value(self.preview_device_json(&json)?)?
            }
            EngineCall::CommitDevice { json } => {
                serde_json::to_value(self.commit_device_json(&json)?)?
            }
            EngineCall::RemoveDevice => {
                self.remove_device();
                serde_json::to_value(self.metadata())?
            }
            EngineCall::Recommend { request } => serde_json::to_value(self.recommend(&request)?)?,
            EngineCall::StateAction { action } => {
                self.apply_state_action(action)?;
                serde_json::to_value(self.state())?
            }
            EngineCall::ExportState => serde_json::to_value(self.export_state_json()?)?,
            EngineCall::ReplaceState { json } => {
                self.replace_state_json(&json)?;
                serde_json::to_value(self.state())?
            }
            EngineCall::ResetState => {
                self.reset_state();
                serde_json::to_value(self.state())?
            }
            EngineCall::Evaluate => serde_json::to_value(crate::evaluation::evaluate()?)?,
            EngineCall::Health => serde_json::to_value(self.health())?,
            EngineCall::ReloadCatalogue {
                catalogue_json,
                demo_json,
            } => serde_json::to_value(self.reload_catalogue(&catalogue_json, &demo_json)?)?,
            EngineCall::GetPlatforms => serde_json::to_value(self.get_platforms())?,
            EngineCall::GetWork { work_id } => serde_json::to_value(self.get_work(&work_id)?)?,
            EngineCall::GetTasteProfile => serde_json::to_value(self.get_taste_profile())?,
            EngineCall::GetLibrary { request } => {
                serde_json::to_value(self.get_library(&request)?)?
            }
            EngineCall::SetWorkState { work_id, state } => {
                serde_json::to_value(self.set_work_state(&work_id, state)?)?
            }
            EngineCall::SetOwnedElsewhere { work_id, value } => {
                serde_json::to_value(self.set_owned_elsewhere(&work_id, value)?)?
            }
            EngineCall::GetRecommendations { request } => {
                serde_json::to_value(self.get_recommendations(&request)?)?
            }
            EngineCall::GetTierBoard => serde_json::to_value(self.get_tier_board())?,
            EngineCall::GetTierPool { request } => {
                serde_json::to_value(self.get_tier_pool(&request)?)?
            }
            EngineCall::TierAction { action } => serde_json::to_value(self.tier_action(action)?)?,
            EngineCall::ExportTiers => serde_json::to_value(self.export_tiers()?)?,
            EngineCall::PreviewTierImport { json } => {
                serde_json::to_value(self.preview_tier_import(&json))?
            }
            EngineCall::CommitTierImport { preview_id } => {
                serde_json::to_value(self.commit_tier_import(&preview_id)?)?
            }
            EngineCall::PreviewSteamImport {
                wide_csv,
                hours_csv,
                wide_filename,
                hours_filename,
            } => serde_json::to_value(self.preview_steam_import_named(
                &wide_csv,
                &hours_csv,
                wide_filename.as_deref(),
                hours_filename.as_deref(),
            ))?,
            EngineCall::PreviewDeviceImport { json, filename } => {
                serde_json::to_value(self.preview_device_import_named(&json, filename.as_deref()))?
            }
            EngineCall::CommitImport { preview_id } => {
                serde_json::to_value(self.commit_import(&preview_id)?)?
            }
            EngineCall::GetImportHistory => serde_json::to_value(self.get_import_history())?,
            EngineCall::ExportLocalData => serde_json::to_value(self.export_local_data()?)?,
            EngineCall::RestoreLocalData { json } => {
                self.restore_local_data(&json)?;
                serde_json::to_value(self.health())?
            }
            EngineCall::ResetRecommendations => serde_json::to_value(self.reset_recommendations())?,
            EngineCall::DeleteAllLocalData => serde_json::to_value(self.delete_all_local_data())?,
            EngineCall::SetStorageAvailable { available } => {
                self.set_storage_available(available);
                serde_json::to_value(self.health())?
            }
        };
        Ok(serde_json::to_string(&value)?)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
pub enum EngineCall {
    CatalogueMetadata,
    PreviewSteam {
        hours_csv: String,
        rich_csv: String,
    },
    CommitSteam {
        hours_csv: String,
        rich_csv: String,
    },
    ReplaceSteamLibrary {
        json: String,
    },
    LoadDemo {
        json: String,
    },
    PreviewDevice {
        json: String,
    },
    CommitDevice {
        json: String,
    },
    RemoveDevice,
    Recommend {
        request: RecommendationRequest,
    },
    StateAction {
        action: StateAction,
    },
    ExportState,
    ReplaceState {
        json: String,
    },
    ResetState,
    Evaluate,
    Health,
    ReloadCatalogue {
        catalogue_json: String,
        demo_json: String,
    },
    GetPlatforms,
    GetWork {
        work_id: String,
    },
    GetTasteProfile,
    GetLibrary {
        request: crate::ui::LibraryRequest,
    },
    SetWorkState {
        work_id: String,
        state: crate::ui::UiWorkState,
    },
    SetOwnedElsewhere {
        work_id: String,
        value: bool,
    },
    GetRecommendations {
        request: crate::ui::PlayRequest,
    },
    GetTierBoard,
    GetTierPool {
        request: crate::ui::TierPoolRequest,
    },
    TierAction {
        action: crate::ui::TierAction,
    },
    ExportTiers,
    PreviewTierImport {
        json: String,
    },
    CommitTierImport {
        preview_id: String,
    },
    PreviewSteamImport {
        wide_csv: String,
        hours_csv: String,
        #[serde(default)]
        wide_filename: Option<String>,
        #[serde(default)]
        hours_filename: Option<String>,
    },
    PreviewDeviceImport {
        json: String,
        #[serde(default)]
        filename: Option<String>,
    },
    CommitImport {
        preview_id: String,
    },
    GetImportHistory,
    ExportLocalData,
    RestoreLocalData {
        json: String,
    },
    ResetRecommendations,
    DeleteAllLocalData,
    SetStorageAvailable {
        available: bool,
    },
}
