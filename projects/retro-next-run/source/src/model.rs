use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const STATE_NAMESPACE: &str = "retro-next-run.state.v1";
pub const LOCAL_STORAGE_NAMESPACE: &str = "retro-next-run.";
pub const RETRO_TIER_BACKUP_KIND: &str = "retro-next-run.retro-tiers";
pub const LOCAL_BACKUP_KIND: &str = "retro-next-run.local-backup";
pub const ENGINE_API_VERSION: u32 = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalogue {
    pub schema_version: String,
    pub catalogue_revision: String,
    pub title: String,
    pub deterministic: bool,
    pub license: License,
    pub scope: Scope,
    pub sources: BTreeMap<String, Source>,
    pub platforms: BTreeMap<String, Platform>,
    pub taxonomy: Taxonomy,
    pub works: Vec<Work>,
    pub discovery_pool: Vec<Discovery>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct License {
    pub spdx: String,
    pub url: String,
    pub attribution: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scope {
    pub minimum_original_year: u16,
    pub maximum_original_year: u16,
    pub rule: String,
    pub recommendation_rule: String,
    pub ownership_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Source {
    #[serde(rename = "original-editorial")]
    OriginalEditorial {
        revision: String,
        url: Option<String>,
        license: String,
        notes: String,
    },
    #[serde(rename = "offline-build-metadata")]
    OfflineBuildMetadata {
        repository: String,
        commit: String,
        path: String,
        url: String,
        retrieved_on: String,
        sha256: String,
        license: String,
        license_url: String,
        notes: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Platform {
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Taxonomy {
    pub genres: Vec<String>,
    pub mechanics: BTreeMap<String, String>,
    pub session_shapes: BTreeMap<String, String>,
    pub interruption_tolerance: BTreeMap<String, String>,
    pub handheld_fit: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Work {
    pub id: String,
    pub title: String,
    pub kind: WorkKind,
    pub series: Option<String>,
    pub aliases: Vec<Alias>,
    pub releases: Vec<Release>,
    pub genres: Vec<String>,
    pub mechanics: Vec<String>,
    pub description: String,
    pub session_fit: SessionFit,
    pub included_work_ids: Vec<String>,
    pub recommendation_eligible: bool,
    pub confidence: String,
    pub provenance: Vec<Provenance>,
    pub artwork: Artwork,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirements: Option<TechnicalRequirements>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechnicalRequirements {
    pub project_type: String,
    pub base: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_work_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    /// Only Some(true) enters the lightweight filter. None is unknown, not a
    /// positive claim, and Some(false) denotes known higher requirements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lightweight: Option<bool>,
    pub setup: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maps: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multiplayer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_notes: Option<String>,
    pub performance_note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkKind {
    Game,
    Compilation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Alias {
    pub name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platforms: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regions: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub platform: String,
    pub year: u16,
    pub title: String,
    pub source_ids: Vec<String>,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFit {
    pub session: String,
    pub interruption_tolerance: String,
    pub handheld_fit: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provenance {
    pub source_id: String,
    pub fields: Vec<String>,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artwork {
    pub kind: String,
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discovery {
    pub work_id: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_note: Option<String>,
}

/// Filename-only scanner input. This is deliberately separate from resolved,
/// canonical works and never supplies ownership or feature evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSnapshot {
    pub schema_version: String,
    /// Informational only; an older/minimal scanner export may omit it. Empty
    /// never represents an invented scan time.
    #[serde(default)]
    pub generated_at: String,
    pub source: Value,
    pub id_scheme: String,
    pub summary: Value,
    pub systems: BTreeMap<String, DeviceSystem>,
    pub titles: Vec<DeviceTitle>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSystem {
    pub name: String,
    pub source_root: String,
    pub files: usize,
    pub extensions: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceTitle {
    pub id: String,
    pub title: String,
    pub original_filename: String,
    pub system: String,
    pub extension: String,
    pub relative_path: String,
    pub title_source: String,
    #[serde(default)]
    pub metadata: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceResolution {
    pub schema_version: String,
    pub catalogue_revision: String,
    pub private: bool,
    pub distribution: String,
    pub source_device_sha256: Option<String>,
    pub limitations: Vec<String>,
    pub summary: Value,
    pub entries: Vec<DeviceEntry>,
    pub present_work_ids: BTreeSet<String>,
    pub unresolved_entry_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEntry {
    pub device_entry_id: String,
    pub system: String,
    pub original_filename: String,
    pub relative_path: String,
    pub status: DeviceStatus,
    pub canonical_work_id: Option<String>,
    pub catalogue_work_id: Option<String>,
    pub resolved_title: Option<String>,
    pub release: Option<ReleaseEvidence>,
    #[serde(rename = "match")]
    pub match_evidence: MatchEvidence,
    pub variant: Variant,
    pub recommendation_eligible: bool,
    pub content_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    ResolvedCatalogue,
    ResolvedMetadataOnly,
    ResolvedModifiedWork,
    Unresolved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseEvidence {
    pub platform: String,
    pub year: Option<u16>,
    pub source_ids: Vec<String>,
    pub year_basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchEvidence {
    pub method: Option<String>,
    pub confidence: String,
    pub source_ids: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    pub kind: VariantKind,
    pub regions: Vec<String>,
    pub languages: Vec<String>,
    pub translation_languages: Vec<String>,
    pub fan_translations: Vec<String>,
    pub modifications: Vec<String>,
    pub rom_flags: Vec<String>,
    pub revision: Option<String>,
    pub disc_number: Option<u16>,
    pub included_work_ids: Vec<String>,
    pub parent_work_id: Option<String>,
    pub mame_romset: Option<String>,
    pub mame_cloneof: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VariantKind {
    Standard,
    Compilation,
    Multidisc,
    Hack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamLibrary {
    pub schema_version: String,
    pub private: bool,
    pub distribution: String,
    pub normalization: SteamNormalization,
    pub source_evidence: SteamSourceEvidence,
    pub summary: SteamSummary,
    pub apps: Vec<SteamApp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamNormalization {
    pub merge_key: String,
    pub hours_precedence: String,
    pub playtime_unit: String,
    pub preference_tag_rule: String,
    pub ranking_rule: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamSourceEvidence {
    pub hours_rows: usize,
    pub rich_tag_rows: usize,
    pub hours_sha256: String,
    pub rich_tags_sha256: String,
    pub rich_tag_column_count: usize,
    pub preference_start_column_zero_based: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SteamSummary {
    pub apps: usize,
    pub with_reported_playtime: usize,
    pub without_reported_playtime: usize,
    pub with_rich_tag_evidence: usize,
    pub without_rich_tag_evidence: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SteamApp {
    pub app_id: u64,
    pub name: String,
    pub playtime_minutes: Option<u64>,
    pub playtime_status: PlaytimeStatus,
    pub preference_tags: Vec<String>,
    pub tag_evidence_status: TagEvidenceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaytimeStatus {
    Reported,
    NotReported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagEvidenceStatus {
    Available,
    NotInRichExport,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Demo {
    pub schema_version: String,
    pub synthetic: bool,
    pub anonymised: bool,
    pub notice: String,
    pub profile: DemoProfile,
    pub taste_anchor_evidence: Vec<DemoAnchor>,
    pub example_candidate_work_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoProfile {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoAnchor {
    pub anchor_id: String,
    pub label: String,
    pub synthetic_playtime_minutes: u64,
    pub preference_tags: Vec<String>,
}

/// Public neutral-start configuration. The production baseline has no anchors;
/// personal history, ownership and device evidence never supply public defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferenceBaseline {
    pub schema_version: String,
    pub kind: String,
    pub notice: String,
    pub anchors: Vec<PreferenceBaselineAnchor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferenceBaselineAnchor {
    pub anchor_id: String,
    pub label: String,
    pub preference_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TasteAnchor {
    pub id: String,
    pub source: AnchorSource,
    pub label: String,
    pub playtime_minutes: Option<u64>,
    #[serde(default)]
    pub preference_tags: Vec<String>,
    #[serde(default = "enabled")]
    pub enabled: bool,
    /// Optional per-game population median, never a user score. When supplied
    /// it only tempers the bounded playtime weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub global_median_minutes: Option<u64>,
}

fn enabled() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnchorSource {
    Steam,
    Synthetic,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    #[serde(rename = "S")]
    S,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "B")]
    B,
    #[serde(rename = "C")]
    C,
    #[serde(rename = "D")]
    D,
    #[serde(rename = "F")]
    F,
}

impl Tier {
    pub const ALL: [Tier; 6] = [Tier::S, Tier::A, Tier::B, Tier::C, Tier::D, Tier::F];

    pub fn utility(self) -> f64 {
        match self {
            Tier::S => 1.0,
            Tier::A => 0.85,
            Tier::B => 0.65,
            Tier::C => 0.4,
            Tier::D => -0.35,
            Tier::F => -1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Tier::S => "S",
            Tier::A => "A",
            Tier::B => "B",
            Tier::C => "C",
            Tier::D => "D",
            Tier::F => "F",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkStatus {
    #[default]
    None,
    Shortlisted,
    Completed,
    Dismissed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkState {
    #[serde(default)]
    pub status: WorkStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub status: WorkStatus,
    pub tier: Option<Tier>,
    pub tier_position: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateEvent {
    pub sequence: u64,
    pub work_id: String,
    pub operation: String,
    pub before: StateSnapshot,
    pub after: StateSnapshot,
}

/// The only persisted taste-ranking namespace. There is intentionally no
/// roguelite tier field or compatibility reader for one.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserState {
    pub schema_version: String,
    pub state_namespace: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub taste_anchors: Vec<TasteAnchor>,
    /// Explicit user assertions only. Device presence is never copied here.
    #[serde(default)]
    pub owned_elsewhere: BTreeSet<String>,
    #[serde(default)]
    pub work_states: BTreeMap<String, WorkState>,
    #[serde(default)]
    pub retro_tiers: BTreeMap<Tier, Vec<String>>,
    #[serde(default)]
    pub history: Vec<StateEvent>,
}

impl Default for UserState {
    fn default() -> Self {
        Self {
            schema_version: "1.0".into(),
            state_namespace: STATE_NAMESPACE.into(),
            revision: 0,
            taste_anchors: Vec::new(),
            owned_elsewhere: BTreeSet::new(),
            work_states: BTreeMap::new(),
            retro_tiers: BTreeMap::new(),
            history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StateAction {
    Shortlist {
        work_id: String,
        value: bool,
    },
    Complete {
        work_id: String,
        value: bool,
    },
    Dismiss {
        work_id: String,
        value: bool,
    },
    SetTier {
        work_id: String,
        tier: Option<Tier>,
        #[serde(default)]
        position: Option<usize>,
    },
    SetAnchorEnabled {
        anchor_id: String,
        value: bool,
    },
    SetOwnedElsewhere {
        work_id: String,
        value: bool,
    },
    UndoLatest {
        work_id: String,
    },
    Restore {
        event_sequence: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityScope {
    OnDevice,
    OwnedElsewhere,
    Discover,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionRequest {
    /// Empty means no hard session-shape restriction.
    #[serde(default)]
    pub shapes: Vec<String>,
    #[serde(default)]
    pub minimum_interruption_tolerance: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HandheldRequest {
    #[serde(default)]
    pub required: bool,
    /// `good` also accepts `excellent`; `excellent` is stricter.
    #[serde(default)]
    pub minimum_fit: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    #[default]
    Any,
    Focused,
    Relaxed,
    Social,
    Adventurous,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestKind {
    Daily,
    #[default]
    Another,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationRequest {
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default = "default_availability")]
    pub availability: Vec<AvailabilityScope>,
    #[serde(default)]
    pub session: SessionRequest,
    #[serde(default)]
    pub handheld: HandheldRequest,
    #[serde(default = "default_contrast")]
    pub include_contrast: bool,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub mood: Mood,
    /// Editorial session preference, never a claimed completion estimate.
    #[serde(default)]
    pub minutes: u16,
    #[serde(default)]
    pub request_kind: RequestKind,
    /// Exact, in-memory skips. These never mutate WorkStatus::Dismissed.
    #[serde(default)]
    pub avoid_work_ids: Vec<String>,
    /// Host-supplied local YYYY-MM-DD key for a stable daily selection.
    #[serde(default)]
    pub day_key: Option<String>,
    /// Conservative requirement facet: unknown and demanding entries fail.
    #[serde(default)]
    pub lightweight_only: bool,
}

fn default_limit() -> usize {
    10
}
fn default_availability() -> Vec<AvailabilityScope> {
    vec![AvailabilityScope::OnDevice]
}
fn default_contrast() -> bool {
    true
}

impl Default for RecommendationRequest {
    fn default() -> Self {
        Self {
            limit: default_limit(),
            availability: default_availability(),
            session: SessionRequest::default(),
            handheld: HandheldRequest::default(),
            include_contrast: true,
            platform: None,
            mood: Mood::Any,
            minutes: 0,
            request_kind: RequestKind::Another,
            avoid_work_ids: Vec::new(),
            day_key: None,
            lightweight_only: false,
        }
    }
}
