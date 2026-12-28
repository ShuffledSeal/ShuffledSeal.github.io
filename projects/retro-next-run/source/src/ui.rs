use crate::device_import::{device_input_from_bytes, DeviceInput};
use crate::engine::Engine;
use crate::error::{CoreError, Result};
use crate::features::anchor_features;
use crate::import::{merge_steam_csv_named, steam_preview};
use crate::model::*;
use crate::recommend::{Recommendation, ALGORITHM_VERSION};
use crate::scanner::resolve_snapshot;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceMigrationReport {
    pub from_revision: String,
    pub to_revision: String,
    pub files: usize,
    pub resolved: usize,
    pub unknown: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub api_version: u32,
    pub engine_version: String,
    pub catalogue_revision: String,
    pub catalogue_ready: bool,
    pub work_count: usize,
    pub synthetic_demo: bool,
    pub preference_baseline: bool,
    pub device_loaded: bool,
    pub device_files: usize,
    pub device_resolved: usize,
    pub device_unknown: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_migration: Option<DeviceMigrationReport>,
    pub storage_available: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformView {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UiWorkState {
    #[default]
    Active,
    Shortlist,
    Completed,
    Dismissed,
}

fn ui_status(status: WorkStatus) -> UiWorkState {
    match status {
        WorkStatus::None => UiWorkState::Active,
        WorkStatus::Shortlisted => UiWorkState::Shortlist,
        WorkStatus::Completed => UiWorkState::Completed,
        WorkStatus::Dismissed => UiWorkState::Dismissed,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkStateView {
    pub work: Work,
    pub state: UiWorkState,
    pub owned_elsewhere: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasteSignal {
    pub label: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasteAnchorView {
    pub label: String,
    pub preference_tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synthetic_playtime_minutes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TasteProfileView {
    pub synthetic: bool,
    pub baseline: bool,
    pub summary: String,
    pub signals: Vec<TasteSignal>,
    pub anchors: Vec<TasteAnchorView>,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryRequest {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub collection: LibraryCollection,
    #[serde(default = "one")]
    pub page: usize,
    #[serde(default = "default_page_size")]
    pub page_size: usize,
}

fn one() -> usize {
    1
}
fn default_page_size() -> usize {
    20
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LibraryCollection {
    #[default]
    All,
    Shortlist,
    Completed,
    Dismissed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LibraryCounts {
    pub all: usize,
    pub shortlist: usize,
    pub completed: usize,
    pub dismissed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryResponse {
    pub items: Vec<WorkStateView>,
    pub total: usize,
    pub page: usize,
    pub counts: LibraryCounts,
    pub has_previous: bool,
    pub has_next: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkMutationResponse {
    pub work_id: String,
    pub state: UiWorkState,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedMutationResponse {
    pub owned_elsewhere: bool,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayScope {
    #[default]
    Device,
    Owned,
    Discover,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayRequest {
    #[serde(default)]
    pub request_kind: RequestKind,
    #[serde(default)]
    pub scope: PlayScope,
    #[serde(default)]
    pub minutes: u16,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub mood: Mood,
    #[serde(default)]
    pub avoid_work_ids: Vec<String>,
    /// Injected by the host adapter from clock.dayKey().
    #[serde(default)]
    pub day_key: Option<String>,
    #[serde(default)]
    pub lightweight_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayRecommendation {
    pub work: Work,
    pub state: UiWorkState,
    pub owned_elsewhere: bool,
    pub explanation: String,
    pub fit_notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tradeoff: Option<String>,
    pub match_index: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayResponse {
    pub top: Option<PlayRecommendation>,
    pub contenders: Vec<PlayRecommendation>,
    pub opposite: Option<PlayRecommendation>,
    pub scope_notice: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierView {
    pub id: Tier,
    pub label: String,
    pub items: Vec<Work>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierBoard {
    pub tiers: Vec<TierView>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TierPoolSource {
    #[default]
    Generic,
    Device,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierPoolRequest {
    #[serde(default)]
    pub source: TierPoolSource,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_page_size")]
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierPoolResponse {
    pub items: Vec<Work>,
    pub total: usize,
    pub next_offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TierAction {
    Rank {
        work_id: String,
        tier_id: Tier,
    },
    Move {
        work_id: String,
        direction: MoveDirection,
    },
    Unrank {
        work_id: String,
    },
    Undo,
    Redo,
    Clear,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoveDirection {
    Earlier,
    Later,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierActionResponse {
    pub board: TierBoard,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierBackup {
    pub schema_version: String,
    pub kind: String,
    pub tiers: BTreeMap<Tier, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierImportSummary {
    pub ranked: usize,
    pub by_tier: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierImportPreview {
    pub preview_id: String,
    pub valid: bool,
    pub summary: TierImportSummary,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingTier {
    pub id: String,
    pub tiers: BTreeMap<Tier, Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileExport {
    pub filename: String,
    pub json: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImportSummary {
    pub current: usize,
    pub incoming: usize,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
    /// Device file-row counts. Steam imports leave these absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unknown: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportChange {
    pub key: String,
    pub label: String,
    pub change: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportKind {
    Steam,
    Device,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportStatus {
    Ready,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPreview {
    pub preview_id: String,
    pub kind: ImportKind,
    pub status: ImportStatus,
    pub summary: ImportSummary,
    pub changes: Vec<ImportChange>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum PendingImport {
    Steam {
        id: String,
        library: SteamLibrary,
        preview: ImportPreview,
    },
    Device {
        id: String,
        resolution: DeviceResolution,
        preview: ImportPreview,
    },
}

impl PendingImport {
    fn id(&self) -> &str {
        match self {
            PendingImport::Steam { id, .. } | PendingImport::Device { id, .. } => id,
        }
    }
    fn preview(&self) -> ImportPreview {
        match self {
            PendingImport::Steam { preview, .. } | PendingImport::Device { preview, .. } => {
                preview.clone()
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportHistoryEntry {
    pub id: String,
    pub kind: ImportKind,
    pub title: String,
    pub status: String,
    pub completed_at: String,
    pub summary_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportCommitResponse {
    pub message: String,
    pub status: String,
    pub summary: ImportSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageResponse {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalBackup {
    pub schema_version: String,
    pub kind: String,
    pub state: UserState,
    pub device: Option<DeviceResolution>,
    pub demo: Option<Demo>,
    pub import_history: Vec<ImportHistoryEntry>,
    pub tier_undo: Vec<BTreeMap<Tier, Vec<String>>>,
    pub tier_redo: Vec<BTreeMap<Tier, Vec<String>>>,
    pub tier_revision: u64,
}

fn matches_query(work: &Work, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || work.title.to_lowercase().contains(&query)
        || work
            .aliases
            .iter()
            .any(|alias| alias.name.to_lowercase() == query)
}

fn tier_label(tier: Tier) -> &'static str {
    match tier {
        Tier::S => "S · Landmark",
        Tier::A => "A · Excellent",
        Tier::B => "B · Strong",
        Tier::C => "C · Mixed",
        Tier::D => "D · Weak",
        Tier::F => "F · Skip",
    }
}

fn empty_tiers() -> BTreeMap<Tier, Vec<String>> {
    Tier::ALL
        .into_iter()
        .map(|tier| (tier, Vec::new()))
        .collect()
}

impl Engine {
    pub fn set_storage_available(&mut self, available: bool) {
        self.storage_available = available;
    }

    fn record_device_migration(&mut self, report: &DeviceMigrationReport) {
        self.preview_counter += 1;
        self.import_history.insert(
            0,
            ImportHistoryEntry {
                id: format!("device-migration-{:08}", self.preview_counter),
                kind: ImportKind::Device,
                title: "Handheld catalogue migration".into(),
                status: "migrated".into(),
                completed_at: "Local session".into(),
                summary_text: format!(
                    "{} accepted; {} resolved; {} unknown; {} works added; {} works removed",
                    report.files, report.resolved, report.unknown, report.added, report.removed
                ),
                error: None,
            },
        );
    }

    pub fn health(&self) -> Health {
        let mut warnings = Vec::new();
        if !self.storage_available {
            warnings.push("Host storage availability is not confirmed; changes are in memory until the adapter persists them.".into());
        }
        if self.device.is_none() {
            warnings.push("No committed handheld CSV; the device lane is empty and Discover uses the generic catalogue without device exclusions.".into());
        }
        if let Some(migration) = &self.device_migration {
            warnings.push(format!(
                "Migrated {} handheld files from catalogue {} to {}: {} works added, {} removed, {} unknown.",
                migration.files,
                migration.from_revision,
                migration.to_revision,
                migration.added,
                migration.removed,
                migration.unknown
            ));
        }
        let device_files = self
            .device
            .as_ref()
            .map_or(0, |device| device.entries.len());
        let device_resolved = self.device.as_ref().map_or(0, |device| {
            device
                .entries
                .iter()
                .filter(|entry| entry.canonical_work_id.is_some())
                .count()
        });
        Health {
            api_version: ENGINE_API_VERSION,
            engine_version: format!(
                "retro-next-core/{}; {ALGORITHM_VERSION}",
                env!("CARGO_PKG_VERSION")
            ),
            catalogue_revision: self.catalogue().catalogue_revision.clone(),
            catalogue_ready: true,
            work_count: self.catalogue().works.len(),
            synthetic_demo: self.demo.is_some(),
            preference_baseline: !self.state.taste_anchors.is_empty()
                && self
                    .state
                    .taste_anchors
                    .iter()
                    .all(|anchor| anchor.source == AnchorSource::Baseline),
            device_loaded: self.device.is_some(),
            device_files,
            device_resolved,
            device_unknown: device_files.saturating_sub(device_resolved),
            device_migration: self.device_migration.clone(),
            storage_available: self.storage_available,
            warnings,
        }
    }

    pub fn reload_catalogue(&mut self, catalogue_json: &str, demo_json: &str) -> Result<Health> {
        let catalogue: Catalogue = serde_json::from_str(catalogue_json)?;
        let demo: Demo = serde_json::from_str(demo_json)?;
        crate::validate::demo(&demo)?;
        let prepared = crate::recommend::PreparedCatalogue::new(catalogue)?;
        let mut candidate = self.clone();
        candidate.prepared = prepared;
        candidate.validate_state(&candidate.state)?;
        let previous_device = candidate.device.clone();
        let mut migration = None;
        if let Some(device) = previous_device {
            let (migrated, report) = candidate.prepare_device(device)?;
            candidate.device = Some(migrated);
            migration = report;
        }
        candidate.device_migration = migration.clone();
        if candidate.demo.is_some() || candidate.state.taste_anchors.is_empty() {
            candidate.state.taste_anchors = crate::import::anchors_from_demo(&demo);
            candidate.demo = Some(demo);
            candidate.state.revision += 1;
        } else {
            candidate.demo = None;
        }
        candidate.pending_import = None;
        candidate.pending_tier = None;
        if let Some(report) = migration {
            candidate.record_device_migration(&report);
        }
        *self = candidate;
        Ok(self.health())
    }

    pub fn get_platforms(&self) -> Vec<PlatformView> {
        let mut platforms: Vec<_> = self
            .catalogue()
            .platforms
            .iter()
            .map(|(id, platform)| PlatformView {
                id: id.clone(),
                name: platform.name.clone(),
                kind: platform.kind.clone(),
            })
            .collect();
        platforms.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        platforms
    }

    fn work_view_state(&self, work: &Work) -> WorkStateView {
        WorkStateView {
            work: work.clone(),
            state: ui_status(
                self.state()
                    .work_states
                    .get(&work.id)
                    .map(|state| state.status)
                    .unwrap_or_default(),
            ),
            owned_elsewhere: self.state().owned_elsewhere.contains(&work.id),
        }
    }

    pub fn get_work(&self, work_id: &str) -> Result<WorkStateView> {
        self.catalogue()
            .works
            .iter()
            .find(|work| work.id == work_id)
            .map(|work| self.work_view_state(work))
            .ok_or_else(|| CoreError::new(format!("unknown canonical work {work_id}")))
    }

    pub fn get_taste_profile(&self) -> TasteProfileView {
        let enabled: Vec<_> = self
            .state()
            .taste_anchors
            .iter()
            .filter(|anchor| anchor.enabled)
            .collect();
        let mut mechanic_counts: BTreeMap<String, usize> = BTreeMap::new();
        for anchor in &enabled {
            for mechanic in anchor_features(anchor).keys() {
                *mechanic_counts.entry(mechanic.clone()).or_insert(0) += 1;
            }
        }
        let mut signals: Vec<_> = mechanic_counts.into_iter().collect();
        signals.sort_by(|(left_id, left), (right_id, right)| {
            right.cmp(left).then_with(|| left_id.cmp(right_id))
        });
        let mapped = enabled
            .iter()
            .filter(|anchor| !anchor_features(anchor).is_empty())
            .count();
        let synthetic = !self.state().taste_anchors.is_empty()
            && self
                .state()
                .taste_anchors
                .iter()
                .all(|anchor| anchor.source == AnchorSource::Synthetic);
        let baseline = !self.state().taste_anchors.is_empty()
            && self
                .state()
                .taste_anchors
                .iter()
                .all(|anchor| anchor.source == AnchorSource::Baseline);
        TasteProfileView {
            synthetic,
            baseline,
            summary: format!("{} anchors; {} enabled; {} with reviewed mechanic mappings. Playtime is bounded evidence, never a rating.", self.state().taste_anchors.len(), enabled.len(), mapped),
            signals: signals.into_iter().take(4).map(|(label, count)| TasteSignal {
                explanation: format!("Mapped from {count} enabled anchor(s); unmapped tags and unknown works contribute nothing."),
                label,
            }).collect(),
            anchors: self.state().taste_anchors.iter().map(|anchor| TasteAnchorView {
                label: anchor.label.clone(),
                preference_tags: anchor.preference_tags.clone(),
                synthetic_playtime_minutes: (anchor.source == AnchorSource::Synthetic)
                    .then_some(anchor.playtime_minutes).flatten(),
                hours_text: anchor.playtime_minutes.map(|minutes| format!("{:.2} h", minutes as f64 / 60.0)),
            }).collect(),
            notice: self.demo.as_ref().map(|demo| demo.notice.clone()).unwrap_or_else(|| {
                if baseline {
                    "Previously saved public starting preferences remain local. No personal starting profile is included in the current public release.".into()
                } else if self.state().taste_anchors.is_empty() {
                    "No taste anchors imported. Recommendations use an explicit cold start.".into()
                } else {
                    "Private imported evidence. Protect exports; tags and playtime are not ratings.".into()
                }
            }),
        }
    }

    pub fn get_library(&self, request: &LibraryRequest) -> Result<LibraryResponse> {
        if request.page_size == 0 || request.page_size > 100 {
            return Err(CoreError::new("page_size must be between 1 and 100"));
        }
        let mut filtered: Vec<_> = self
            .catalogue()
            .works
            .iter()
            .filter(|work| matches_query(work, &request.query))
            .filter(|work| {
                request.platform.as_ref().is_none_or(|platform| {
                    work.releases
                        .iter()
                        .any(|release| &release.platform == platform)
                })
            })
            .collect();
        filtered.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut counts = LibraryCounts {
            all: filtered.len(),
            ..LibraryCounts::default()
        };
        for work in &filtered {
            match self
                .state()
                .work_states
                .get(&work.id)
                .map(|state| state.status)
                .unwrap_or_default()
            {
                WorkStatus::Shortlisted => counts.shortlist += 1,
                WorkStatus::Completed => counts.completed += 1,
                WorkStatus::Dismissed => counts.dismissed += 1,
                WorkStatus::None => {}
            }
        }
        let state_matches = |work: &&Work| match request.collection {
            LibraryCollection::All => true,
            LibraryCollection::Shortlist => self
                .state()
                .work_states
                .get(&work.id)
                .is_some_and(|state| state.status == WorkStatus::Shortlisted),
            LibraryCollection::Completed => self
                .state()
                .work_states
                .get(&work.id)
                .is_some_and(|state| state.status == WorkStatus::Completed),
            LibraryCollection::Dismissed => self
                .state()
                .work_states
                .get(&work.id)
                .is_some_and(|state| state.status == WorkStatus::Dismissed),
        };
        let selected: Vec<_> = filtered.into_iter().filter(state_matches).collect();
        let total = selected.len();
        let pages = total.div_ceil(request.page_size).max(1);
        let page = request.page.max(1).min(pages);
        let start = (page - 1) * request.page_size;
        let items = selected
            .into_iter()
            .skip(start)
            .take(request.page_size)
            .map(|work| self.work_view_state(work))
            .collect();
        Ok(LibraryResponse {
            items,
            total,
            page,
            counts,
            has_previous: page > 1,
            has_next: page < pages,
        })
    }

    pub fn set_work_state(
        &mut self,
        work_id: &str,
        state: UiWorkState,
    ) -> Result<WorkMutationResponse> {
        let current = self
            .state()
            .work_states
            .get(work_id)
            .map(|work| work.status)
            .unwrap_or_default();
        match state {
            UiWorkState::Shortlist => {
                self.apply_state_action(StateAction::Shortlist {
                    work_id: work_id.into(),
                    value: true,
                })?;
            }
            UiWorkState::Completed => {
                self.apply_state_action(StateAction::Complete {
                    work_id: work_id.into(),
                    value: true,
                })?;
            }
            UiWorkState::Dismissed => {
                self.apply_state_action(StateAction::Dismiss {
                    work_id: work_id.into(),
                    value: true,
                })?;
            }
            UiWorkState::Active => match current {
                WorkStatus::None => {}
                WorkStatus::Shortlisted => {
                    self.apply_state_action(StateAction::Shortlist {
                        work_id: work_id.into(),
                        value: false,
                    })?;
                }
                WorkStatus::Completed => {
                    self.apply_state_action(StateAction::Complete {
                        work_id: work_id.into(),
                        value: false,
                    })?;
                }
                WorkStatus::Dismissed => {
                    self.apply_state_action(StateAction::Dismiss {
                        work_id: work_id.into(),
                        value: false,
                    })?;
                }
            },
        }
        let title = &self.get_work(work_id)?.work.title;
        Ok(WorkMutationResponse {
            work_id: work_id.into(),
            state,
            message: format!(
                "{title} is now {}.",
                match state {
                    UiWorkState::Active => "active",
                    UiWorkState::Shortlist => "shortlisted",
                    UiWorkState::Completed => "completed",
                    UiWorkState::Dismissed => "dismissed",
                }
            ),
        })
    }

    pub fn set_owned_elsewhere(
        &mut self,
        work_id: &str,
        value: bool,
    ) -> Result<OwnedMutationResponse> {
        self.apply_state_action(StateAction::SetOwnedElsewhere {
            work_id: work_id.into(),
            value,
        })?;
        let title = &self.get_work(work_id)?.work.title;
        Ok(OwnedMutationResponse {
            owned_elsewhere: value,
            message: format!(
                "{title} {} Owned elsewhere.",
                if value { "added to" } else { "removed from" }
            ),
        })
    }

    fn play_recommendation(
        &self,
        recommendation: &Recommendation,
        contrast: Option<&str>,
    ) -> PlayRecommendation {
        let explanation = &recommendation.explanation;
        let mut text = if let Some(anchor) = explanation.anchors.first() {
            if anchor.shared_mechanics.is_empty() {
                format!(
                    "Uses {} as the nearest supported {} anchor.",
                    anchor.label, anchor.kind
                )
            } else {
                format!(
                    "Shares {} with {}.",
                    anchor.shared_mechanics.join(" and "),
                    anchor.label
                )
            }
        } else if let Some(tier) = explanation.score.direct_tier {
            format!(
                "Your explicit {} tier placement leads this recommendation.",
                tier.label()
            )
        } else {
            format!(
                "Cold-start fit uses curated {} mechanics, editorial coverage and session fit.",
                recommendation.work.mechanics.join(", ")
            )
        };
        if let Some(contrast) = contrast {
            text = contrast.to_owned();
        }
        text.push_str(&format!(
            " Match index {:.3} is heuristic, not a probability.",
            explanation.score.match_index
        ));
        let work = self
            .catalogue()
            .works
            .iter()
            .find(|work| work.id == recommendation.work.id)
            .expect("prepared work");
        let mut fit_notes = vec![
            work.session_fit.note.clone(),
            format!(
                "{} handheld fit; {} interruption tolerance.",
                work.session_fit.handheld_fit, work.session_fit.interruption_tolerance
            ),
        ];
        if explanation.availability.scope == AvailabilityScope::OnDevice {
            fit_notes.push(
                "On-device by filename/title join; ownership and content remain unverified.".into(),
            );
        }
        let tradeoff = if work.session_fit.handheld_fit == "conditional"
            || work.session_fit.interruption_tolerance == "low"
        {
            Some(format!(
                "Trade-off: {} handheld fit and {} interruption tolerance.",
                work.session_fit.handheld_fit, work.session_fit.interruption_tolerance
            ))
        } else {
            self.catalogue()
                .discovery_pool
                .iter()
                .find(|item| item.work_id == work.id)
                .and_then(|item| item.language_note.clone())
        };
        PlayRecommendation {
            work: work.clone(),
            state: ui_status(
                self.state()
                    .work_states
                    .get(&work.id)
                    .map(|state| state.status)
                    .unwrap_or_default(),
            ),
            owned_elsewhere: self.state().owned_elsewhere.contains(&work.id),
            explanation: text,
            fit_notes,
            tradeoff,
            match_index: explanation.score.match_index,
        }
    }

    pub fn get_recommendations(&self, request: &PlayRequest) -> Result<PlayResponse> {
        let core_request = RecommendationRequest {
            limit: 4,
            availability: vec![match request.scope {
                PlayScope::Device => AvailabilityScope::OnDevice,
                PlayScope::Owned => AvailabilityScope::OwnedElsewhere,
                PlayScope::Discover => AvailabilityScope::Discover,
            }],
            include_contrast: true,
            platform: request.platform.clone(),
            mood: request.mood,
            minutes: request.minutes,
            request_kind: request.request_kind,
            avoid_work_ids: request.avoid_work_ids.clone(),
            day_key: request.day_key.clone(),
            lightweight_only: request.lightweight_only,
            ..RecommendationRequest::default()
        };
        let response = self.recommend(&core_request)?;
        let top = response
            .main
            .first()
            .map(|item| self.play_recommendation(item, None));
        let contenders = response
            .main
            .iter()
            .skip(1)
            .take(3)
            .map(|item| self.play_recommendation(item, None))
            .collect();
        let opposite = response.contrast.as_ref().map(|contrast| {
            self.play_recommendation(&contrast.recommendation, Some(&contrast.rationale))
        });
        let scope_notice = match request.scope {
            PlayScope::Device => {
                if let Some(device) = &self.device {
                    let entries: Vec<_> = device
                        .entries
                        .iter()
                        .filter(|entry| {
                            request
                                .platform
                                .as_ref()
                                .is_none_or(|platform| &entry.system == platform)
                        })
                        .collect();
                    let public_matches = entries
                        .iter()
                        .filter(|entry| entry.catalogue_work_id.is_some())
                        .count();
                    let unknown = entries
                        .iter()
                        .filter(|entry| entry.canonical_work_id.is_none())
                        .count();
                    let eligible: BTreeSet<_> = entries
                        .iter()
                        .filter(|entry| entry.recommendation_eligible)
                        .filter_map(|entry| entry.catalogue_work_id.as_deref())
                        .collect();
                    let platform = request.platform.as_ref().map_or("handheld", |id| {
                        self.catalogue()
                            .platforms
                            .get(id)
                            .map(|platform| platform.name.as_str())
                            .unwrap_or(id)
                    });
                    format!(
                        "{} {} files: {} public catalogue joins; {} metadata-only/modified identities remain feature-free; {} unknown. {} unique curated eligible works can be recommended in this view. Unknown files receive no invented genres or scores; filename evidence does not prove content or ownership.",
                        entries.len(),
                        platform,
                        public_matches,
                        entries.len().saturating_sub(public_matches + unknown),
                        unknown,
                        eligible.len()
                    )
                } else {
                    "No handheld library is saved yet. Choose Update Library and select retro-library.csv. Discover remains available without a device import.".into()
                }
            }
            PlayScope::Owned => "Owned elsewhere includes only your explicit ownership assertions.".into(),
            PlayScope::Discover => "Discovery uses curated works and Rust work-level exclusion against committed presence tokens.".into(),
        };
        let empty_message = if request.scope == PlayScope::Device && self.device.is_none() {
            "No valid handheld library is saved. Choose Update Library; a failed or cancelled import leaves this lane and your previous library unchanged.".to_owned()
        } else {
            "No eligible canonical works remain after this platform/session/saved-state filter. Unknown files stay unranked; broaden the filters or restore a game individually. Session skips were not saved as dismissals.".to_owned()
        };
        Ok(PlayResponse {
            empty_message: top.is_none().then_some(empty_message),
            top,
            contenders,
            opposite,
            scope_notice,
        })
    }

    pub fn get_tier_board(&self) -> TierBoard {
        TierBoard {
            tiers: Tier::ALL
                .into_iter()
                .map(|tier| TierView {
                    id: tier,
                    label: tier_label(tier).into(),
                    items: self
                        .state()
                        .retro_tiers
                        .get(&tier)
                        .into_iter()
                        .flatten()
                        .filter_map(|id| {
                            self.catalogue()
                                .works
                                .iter()
                                .find(|work| &work.id == id)
                                .cloned()
                        })
                        .collect(),
                })
                .collect(),
            can_undo: !self.tier_undo.is_empty(),
            can_redo: !self.tier_redo.is_empty(),
            revision: self.tier_revision,
        }
    }

    fn record_tier_action(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        let before = self.state.retro_tiers.clone();
        let mut candidate = self.clone();
        operation(&mut candidate)?;
        if candidate.state.retro_tiers != before {
            self.tier_undo.push(before);
            self.tier_redo.clear();
            candidate.tier_undo = self.tier_undo.clone();
            candidate.tier_redo.clear();
            candidate.tier_revision += 1;
            *self = candidate;
        }
        Ok(())
    }

    pub fn tier_action(&mut self, action: TierAction) -> Result<TierActionResponse> {
        let message = match action {
            TierAction::Undo => {
                let board = self
                    .tier_undo
                    .pop()
                    .ok_or_else(|| CoreError::new("Nothing to undo."))?;
                self.tier_redo.push(self.state.retro_tiers.clone());
                self.state.retro_tiers = board;
                self.state.revision += 1;
                self.tier_revision += 1;
                "Undid the last board action.".into()
            }
            TierAction::Redo => {
                let board = self
                    .tier_redo
                    .pop()
                    .ok_or_else(|| CoreError::new("Nothing to redo."))?;
                self.tier_undo.push(self.state.retro_tiers.clone());
                self.state.retro_tiers = board;
                self.state.revision += 1;
                self.tier_revision += 1;
                "Redid the last board action.".into()
            }
            TierAction::Clear => {
                if self.state.retro_tiers.values().all(Vec::is_empty) {
                    return Ok(TierActionResponse {
                        board: self.get_tier_board(),
                        message: "Board is already empty.".into(),
                    });
                }
                self.record_tier_action(|engine| {
                    engine.state.retro_tiers.clear();
                    engine.state.revision += 1;
                    Ok(())
                })?;
                "Board cleared; Undo can restore it.".into()
            }
            TierAction::Rank { work_id, tier_id } => {
                if !self.get_work(&work_id)?.work.recommendation_eligible {
                    return Err(CoreError::new(
                        "Only eligible catalogue retro works can be ranked",
                    ));
                }
                self.record_tier_action(|engine| {
                    engine.apply_state_action(StateAction::SetTier {
                        work_id: work_id.clone(),
                        tier: Some(tier_id),
                        position: None,
                    })?;
                    Ok(())
                })?;
                format!(
                    "{} placed in tier {}.",
                    self.get_work(&work_id)?.work.title,
                    tier_id.label()
                )
            }
            TierAction::Unrank { work_id } => {
                self.get_work(&work_id)?;
                self.record_tier_action(|engine| {
                    engine.apply_state_action(StateAction::SetTier {
                        work_id: work_id.clone(),
                        tier: None,
                        position: None,
                    })?;
                    Ok(())
                })?;
                format!(
                    "{} returned to the unranked pool.",
                    self.get_work(&work_id)?.work.title
                )
            }
            TierAction::Move { work_id, direction } => {
                let (tier, position) = crate::recommend::direct_tier(self.state(), &work_id)
                    .ok_or_else(|| CoreError::new("Work is not ranked"))?;
                let len = self.state.retro_tiers[&tier].len();
                let next = match direction {
                    MoveDirection::Earlier => position.checked_sub(1),
                    MoveDirection::Later => (position + 1 < len).then_some(position + 1),
                }
                .ok_or_else(|| CoreError::new("Already at that end of the tier"))?;
                self.record_tier_action(|engine| {
                    engine
                        .state
                        .retro_tiers
                        .get_mut(&tier)
                        .expect("tier")
                        .swap(position, next);
                    engine.state.revision += 1;
                    Ok(())
                })?;
                format!(
                    "Moved {} {}.",
                    self.get_work(&work_id)?.work.title,
                    match direction {
                        MoveDirection::Earlier => "earlier",
                        MoveDirection::Later => "later",
                    }
                )
            }
        };
        Ok(TierActionResponse {
            board: self.get_tier_board(),
            message,
        })
    }

    pub fn get_tier_pool(&self, request: &TierPoolRequest) -> Result<TierPoolResponse> {
        if request.limit == 0 || request.limit > 100 {
            return Err(CoreError::new("tier pool limit must be between 1 and 100"));
        }
        let device_ids: Option<BTreeSet<&str>> = self.device().map(|device| {
            device
                .entries
                .iter()
                .filter(|entry| {
                    entry.status == DeviceStatus::ResolvedCatalogue && entry.recommendation_eligible
                })
                .filter_map(|entry| entry.catalogue_work_id.as_deref())
                .collect()
        });
        let mut works: Vec<_> = self
            .catalogue()
            .works
            .iter()
            .filter(|work| {
                work.recommendation_eligible
                    && crate::recommend::direct_tier(self.state(), &work.id).is_none()
                    && match request.source {
                        TierPoolSource::Generic => true,
                        TierPoolSource::Device => device_ids
                            .as_ref()
                            .is_some_and(|ids| ids.contains(work.id.as_str())),
                    }
                    && matches_query(work, &request.query)
                    && request.platform.as_ref().is_none_or(|platform| {
                        work.releases
                            .iter()
                            .any(|release| &release.platform == platform)
                    })
            })
            .collect();
        works.sort_by(|a, b| {
            a.title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        let total = works.len();
        let offset = request.offset.min(total);
        let next = offset.saturating_add(request.limit);
        Ok(TierPoolResponse {
            items: works
                .into_iter()
                .skip(offset)
                .take(request.limit)
                .cloned()
                .collect(),
            total,
            next_offset: (next < total).then_some(next),
        })
    }

    pub fn export_tiers(&self) -> Result<FileExport> {
        let backup = TierBackup {
            schema_version: "1.0".into(),
            kind: RETRO_TIER_BACKUP_KIND.into(),
            tiers: Tier::ALL
                .into_iter()
                .map(|tier| {
                    (
                        tier,
                        self.state()
                            .retro_tiers
                            .get(&tier)
                            .cloned()
                            .unwrap_or_default(),
                    )
                })
                .collect(),
        };
        Ok(FileExport {
            filename: "retro-next-run-retro-tiers.json".into(),
            json: crate::evaluation::stable_json(&backup)?,
        })
    }

    pub fn preview_tier_import(&mut self, json: &str) -> TierImportPreview {
        self.preview_counter += 1;
        let id = format!("tier-preview-{:08}", self.preview_counter);
        self.pending_tier = None;
        let mut errors = Vec::new();
        let parsed: std::result::Result<TierBackup, _> = serde_json::from_str(json);
        let mut tiers = empty_tiers();
        match parsed {
            Ok(backup) => {
                if backup.schema_version.split('.').next() != Some("1") {
                    errors.push("Unsupported tier backup schema".into());
                }
                if backup.kind != RETRO_TIER_BACKUP_KIND {
                    errors.push("Wrong backup kind; expected retro-next-run.retro-tiers".into());
                }
                tiers = backup.tiers;
            }
            Err(error) => errors.push(format!("Invalid tier backup JSON: {error}")),
        }
        let mut seen = BTreeSet::new();
        let mut ranked = 0;
        for ids in tiers.values() {
            for id in ids {
                ranked += 1;
                if !seen.insert(id) {
                    errors.push(format!("Work appears more than once: {id}"));
                }
                match self.catalogue().works.iter().find(|work| &work.id == id) {
                    Some(work) if work.recommendation_eligible => {}
                    _ => errors.push(format!("Unknown or ineligible work: {id}")),
                }
            }
        }
        let summary = TierImportSummary {
            ranked,
            by_tier: Tier::ALL
                .into_iter()
                .map(|tier| (tier.label().into(), tiers.get(&tier).map_or(0, Vec::len)))
                .collect(),
        };
        let valid = errors.is_empty();
        if valid {
            self.pending_tier = Some(PendingTier {
                id: id.clone(),
                tiers: tiers.clone(),
            });
        }
        TierImportPreview {
            preview_id: id,
            valid,
            summary,
            warnings: vec![
                "Commit replaces the entire retro board and creates one global undo step.".into(),
            ],
            errors,
        }
    }

    pub fn commit_tier_import(&mut self, preview_id: &str) -> Result<TierActionResponse> {
        if self
            .pending_tier
            .as_ref()
            .is_none_or(|pending| pending.id != preview_id)
        {
            return Err(CoreError::new("Tier preview missing, expired or invalid"));
        }
        let pending = self.pending_tier.take().expect("checked");
        let ranked: usize = pending.tiers.values().map(Vec::len).sum();
        self.record_tier_action(|engine| {
            engine.state.retro_tiers = pending.tiers.clone();
            engine.state.revision += 1;
            Ok(())
        })?;
        Ok(TierActionResponse {
            board: self.get_tier_board(),
            message: format!("Replaced board with {ranked} ranked works."),
        })
    }

    fn next_import_id(&mut self, kind: ImportKind) -> String {
        self.preview_counter += 1;
        self.pending_import = None;
        format!(
            "{}-preview-{:08}",
            if kind == ImportKind::Steam {
                "steam"
            } else {
                "device"
            },
            self.preview_counter
        )
    }

    pub fn preview_steam_import(&mut self, wide_csv: &str, hours_csv: &str) -> ImportPreview {
        self.preview_steam_import_named(wide_csv, hours_csv, None, None)
    }

    pub fn preview_steam_import_named(
        &mut self,
        wide_csv: &str,
        hours_csv: &str,
        wide_filename: Option<&str>,
        hours_filename: Option<&str>,
    ) -> ImportPreview {
        let id = self.next_import_id(ImportKind::Steam);
        match merge_steam_csv_named(hours_csv, wide_csv, hours_filename, wide_filename) {
            Ok(library) => {
                let raw = steam_preview(&library, &self.state.taste_anchors);
                let previous: BTreeMap<&str, &TasteAnchor> = self
                    .state
                    .taste_anchors
                    .iter()
                    .filter(|anchor| anchor.source == AnchorSource::Steam)
                    .map(|anchor| (anchor.id.as_str(), anchor))
                    .collect();
                let new_ids: BTreeSet<String> = library
                    .apps
                    .iter()
                    .map(|app| format!("steam:{}", app.app_id))
                    .collect();
                let previous_count = previous.len();
                let mut changes = Vec::new();
                for app in &library.apps {
                    let key = format!("steam:{}", app.app_id);
                    let change = match previous.get(key.as_str()) {
                        None => Some("added"),
                        Some(old)
                            if old.label != app.name
                                || old.playtime_minutes != app.playtime_minutes
                                || old.preference_tags != app.preference_tags =>
                        {
                            Some("updated")
                        }
                        _ => None,
                    };
                    if let Some(change) = change {
                        changes.push(ImportChange {
                            key: key.clone(),
                            label: app.name.clone(),
                            change: change.into(),
                            before: previous.get(key.as_str()).map(|old| {
                                format!(
                                    "{} minutes; {} tags",
                                    old.playtime_minutes
                                        .map_or("null".into(), |v| v.to_string()),
                                    old.preference_tags.len()
                                )
                            }),
                            after: Some(format!(
                                "{} minutes; {} tags",
                                app.playtime_minutes
                                    .map_or("null".into(), |v| v.to_string()),
                                app.preference_tags.len()
                            )),
                            detail: Some(
                                "Newer hours has unconditional precedence; null is not zero."
                                    .into(),
                            ),
                        });
                    }
                }
                for (key, old) in previous {
                    if !new_ids.contains(key) {
                        changes.push(ImportChange {
                            key: key.into(),
                            label: old.label.clone(),
                            change: "removed".into(),
                            before: Some("Present in committed anchors".into()),
                            after: None,
                            detail: None,
                        });
                    }
                }
                changes.sort_by(|a, b| a.key.cmp(&b.key));
                changes.truncate(100);
                let preview = ImportPreview {
                    preview_id: id.clone(),
                    kind: ImportKind::Steam,
                    status: ImportStatus::Ready,
                    summary: ImportSummary {
                        current: previous_count,
                        incoming: library.apps.len(),
                        added: raw.added,
                        updated: raw.updated,
                        removed: raw.removed,
                        unchanged: raw.unchanged,
                        accepted: None,
                        resolved: None,
                        unknown: None,
                    },
                    changes,
                    warnings: raw.warnings,
                    errors: Vec::new(),
                };
                self.pending_import = Some(PendingImport::Steam {
                    id,
                    library,
                    preview: preview.clone(),
                });
                preview
            }
            Err(error) => ImportPreview {
                preview_id: id,
                kind: ImportKind::Steam,
                status: ImportStatus::Error,
                summary: ImportSummary::default(),
                changes: Vec::new(),
                warnings: Vec::new(),
                errors: vec![error.message],
            },
        }
    }

    /// Preserve the original native API while transparently accepting JSON or CSV.
    pub fn preview_device_import(&mut self, input: &str) -> ImportPreview {
        self.preview_device_import_bytes(input.as_bytes(), None)
    }

    pub fn preview_device_import_named(
        &mut self,
        input: &str,
        filename: Option<&str>,
    ) -> ImportPreview {
        self.preview_device_import_bytes(input.as_bytes(), filename)
    }

    /// Raw bytes let Rust reject malformed UTF-8 instead of relying on the
    /// browser's normally lossy File.text() decoding.
    pub fn preview_device_import_bytes(
        &mut self,
        input: &[u8],
        filename: Option<&str>,
    ) -> ImportPreview {
        let id = self.next_import_id(ImportKind::Device);
        let result = (|| -> Result<DeviceResolution> {
            let resolution = match device_input_from_bytes(input, filename)? {
                DeviceInput::Snapshot(snapshot) => resolve_snapshot(self.catalogue(), &snapshot)?,
                DeviceInput::Resolution(resolution) => resolution,
            };
            Ok(self.prepare_device(resolution)?.0)
        })();
        match result {
            Ok(resolution) => {
                let previous: BTreeSet<String> = self
                    .device()
                    .into_iter()
                    .flat_map(|device| device.entries.iter())
                    .filter(|entry| entry.recommendation_eligible)
                    .filter_map(|entry| entry.catalogue_work_id.clone())
                    .collect();
                let incoming: BTreeSet<String> = resolution
                    .entries
                    .iter()
                    .filter(|entry| entry.recommendation_eligible)
                    .filter_map(|entry| entry.catalogue_work_id.clone())
                    .collect();
                let added: Vec<_> = incoming.difference(&previous).cloned().collect();
                let removed: Vec<_> = previous.difference(&incoming).cloned().collect();
                let unchanged = incoming.intersection(&previous).count();
                let mut changes: Vec<_> = added
                    .iter()
                    .map(|key| self.device_change(key, "added"))
                    .chain(removed.iter().map(|key| self.device_change(key, "removed")))
                    .collect();
                changes.sort_by(|a, b| a.key.cmp(&b.key));
                changes.truncate(100);
                let preview = ImportPreview {
                    preview_id: id.clone(),
                    kind: ImportKind::Device,
                    status: ImportStatus::Ready,
                    summary: ImportSummary {
                        current: previous.len(),
                        incoming: resolution.entries.len(),
                        added: added.len(),
                        updated: 0,
                        removed: removed.len(),
                        unchanged,
                        accepted: Some(resolution.entries.len()),
                        resolved: Some(
                            resolution
                                .entries
                                .iter()
                                .filter(|entry| entry.canonical_work_id.is_some())
                                .count(),
                        ),
                        unknown: Some(
                            resolution
                                .entries
                                .iter()
                                .filter(|entry| entry.canonical_work_id.is_none())
                                .count(),
                        ),
                    },
                    changes,
                    warnings: resolution.limitations.clone(),
                    errors: Vec::new(),
                };
                self.pending_import = Some(PendingImport::Device {
                    id,
                    resolution,
                    preview: preview.clone(),
                });
                preview
            }
            Err(error) => ImportPreview {
                preview_id: id,
                kind: ImportKind::Device,
                status: ImportStatus::Error,
                summary: ImportSummary::default(),
                changes: Vec::new(),
                warnings: Vec::new(),
                errors: vec![error.message],
            },
        }
    }

    fn device_change(&self, key: &str, change: &str) -> ImportChange {
        ImportChange {
            key: key.into(),
            label: self
                .catalogue()
                .works
                .iter()
                .find(|work| work.id == key)
                .map(|work| work.title.clone())
                .unwrap_or_else(|| key.into()),
            change: change.into(),
            before: (change == "removed").then_some("Resolved on committed device".into()),
            after: (change == "added")
                .then_some("Exact scanner title join; content unverified".into()),
            detail: Some("Canonical work-level diff, not file count or ownership.".into()),
        }
    }

    pub fn commit_import(&mut self, preview_id: &str) -> Result<ImportCommitResponse> {
        if self
            .pending_import
            .as_ref()
            .is_none_or(|pending| pending.id() != preview_id)
        {
            return Err(CoreError::new(
                "Import preview missing, expired or already consumed",
            ));
        }
        let pending = self.pending_import.take().expect("checked");
        let preview = pending.preview();
        let result = match pending {
            PendingImport::Steam { library, .. } => self.replace_steam_library(library),
            PendingImport::Device { resolution, .. } => self.commit_device(resolution).map(|_| ()),
        };
        let (status, error) = match result {
            Ok(()) => ("committed", None),
            Err(error) => ("error", Some(error.message)),
        };
        self.import_history.insert(
            0,
            ImportHistoryEntry {
                id: preview.preview_id,
                kind: preview.kind,
                title: match preview.kind {
                    ImportKind::Steam => "Steam evidence import",
                    ImportKind::Device => "Handheld library import",
                }
                .into(),
                status: status.into(),
                completed_at: "Local session".into(),
                summary_text: match preview.kind {
                    ImportKind::Steam => format!(
                        "{} incoming; {} added; {} updated; {} removed",
                        preview.summary.incoming,
                        preview.summary.added,
                        preview.summary.updated,
                        preview.summary.removed
                    ),
                    ImportKind::Device => format!(
                        "{} accepted; {} resolved; {} unknown; {} works added; {} works removed",
                        preview.summary.accepted.unwrap_or(preview.summary.incoming),
                        preview.summary.resolved.unwrap_or(0),
                        preview.summary.unknown.unwrap_or(0),
                        preview.summary.added,
                        preview.summary.removed
                    ),
                },
                error: error.clone(),
            },
        );
        if let Some(error) = error {
            return Err(CoreError::new(error));
        }
        Ok(ImportCommitResponse {
            message: "Import committed atomically; prior preview handle consumed.".into(),
            status: status.into(),
            summary: preview.summary,
        })
    }

    pub fn get_import_history(&self) -> Vec<ImportHistoryEntry> {
        self.import_history.clone()
    }

    pub fn export_local_data(&self) -> Result<FileExport> {
        let backup = LocalBackup {
            schema_version: "1.0".into(),
            kind: LOCAL_BACKUP_KIND.into(),
            state: self.state.clone(),
            device: self.device.clone(),
            demo: self.demo.clone(),
            import_history: self.import_history.clone(),
            tier_undo: self.tier_undo.clone(),
            tier_redo: self.tier_redo.clone(),
            tier_revision: self.tier_revision,
        };
        Ok(FileExport {
            filename: "retro-next-run-private-local-backup.json".into(),
            json: crate::evaluation::stable_json(&backup)?,
        })
    }

    pub fn restore_local_data(&mut self, json: &str) -> Result<()> {
        let backup: LocalBackup = serde_json::from_str(json)?;
        if backup.schema_version.split('.').next() != Some("1") || backup.kind != LOCAL_BACKUP_KIND
        {
            return Err(CoreError::new("Unsupported or wrong local backup kind"));
        }
        let mut candidate = self.clone();
        candidate.validate_state(&backup.state)?;
        let mut migration = None;
        let device = match backup.device {
            Some(device) => {
                let (migrated, report) = candidate.prepare_device(device)?;
                migration = report;
                Some(migrated)
            }
            None => None,
        };
        candidate.state = backup.state;
        candidate.device = device;
        candidate.device_migration = migration.clone();
        candidate.demo = backup.demo;
        candidate.import_history = backup.import_history;
        candidate.tier_undo = backup.tier_undo;
        candidate.tier_redo = backup.tier_redo;
        candidate.tier_revision = backup.tier_revision;
        candidate.pending_import = None;
        candidate.pending_tier = None;
        if let Some(report) = migration {
            candidate.record_device_migration(&report);
        }
        *self = candidate;
        Ok(())
    }

    /// Non-destructive bootstrap fallback. The host retains the original backup
    /// bytes; only the in-memory device projection is deferred while all valid
    /// preferences, work states, tiers and import history remain available.
    pub fn restore_unaffected_local_data(&mut self, json: &str) -> Result<()> {
        let mut backup: LocalBackup = serde_json::from_str(json)?;
        backup.device = None;
        self.restore_local_data(&serde_json::to_string(&backup)?)
    }

    pub fn reset_recommendations(&mut self) -> MessageResponse {
        self.state.work_states.clear();
        self.state.history.clear();
        self.state.revision += 1;
        MessageResponse {
            message: "Recommendation states reset; retro tiers and imported evidence preserved."
                .into(),
        }
    }

    /// Core-side full deletion. The host adapter must remove only its sorted
    /// relative keys under `retro-next-run.`; no origin-wide clear is allowed.
    pub fn delete_all_local_data(&mut self) -> MessageResponse {
        self.state = UserState::default();
        self.device = None;
        self.device_migration = None;
        self.demo = None;
        self.pending_import = None;
        self.pending_tier = None;
        self.import_history.clear();
        self.tier_undo.clear();
        self.tier_redo.clear();
        self.tier_revision = 0;
        self.preview_counter = 0;
        MessageResponse { message: "All engine-local private state, committed device evidence, tiers and import history deleted.".into() }
    }

    pub fn storage_relative_keys() -> &'static [&'static str] {
        &[
            "recommendations.v1",
            "imports.v1",
            "tiers.v1",
            "device.v1",
            "history.v1",
        ]
    }
}
