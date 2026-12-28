use crate::error::{CoreError, Result};
use crate::features::{add_scaled, anchor_features, cosine, shared, work_features, Vector};
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ALGORITHM_VERSION: &str = "retro-next-algorithm-1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformRelease {
    pub platform: String,
    pub platform_name: String,
    pub year: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkView {
    pub id: String,
    pub title: String,
    pub series: Option<String>,
    pub genres: Vec<String>,
    pub mechanics: Vec<String>,
    pub description: String,
    pub releases: Vec<PlatformRelease>,
    pub session_fit: SessionFit,
    pub artwork: Artwork,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvailabilityEvidence {
    pub scope: AvailabilityScope,
    pub label: String,
    pub evidence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disc_numbers: Vec<u16>,
    pub device_variant_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnchorEvidence {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub similarity: f64,
    pub shared_mechanics: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playtime_minutes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreComponents {
    /// Cold-start preference P. With supported Steam anchors this is exactly
    /// .75 * Steam affinity + .25 * editorial coverage.
    pub preference_p: f64,
    pub steam_affinity: Option<f64>,
    pub nearest_steam_similarity: Option<f64>,
    pub broader_steam_similarity: Option<f64>,
    pub steam_reliability: Option<f64>,
    pub editorial_prior: f64,
    pub retro_utility_r: f64,
    pub nearest_retro_similarity: Option<f64>,
    pub broader_retro_utility: Option<f64>,
    pub retro_reliability: f64,
    pub alpha: f64,
    pub session_fit: f64,
    pub handheld_fit: f64,
    pub direct_tier: Option<Tier>,
    pub left_to_right_bonus: f64,
    /// Heuristic `(1-alpha)P + alpha R`; not a calibrated probability.
    pub match_index: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Explanation {
    pub algorithm_version: String,
    pub catalogue_revision: String,
    pub availability: AvailabilityEvidence,
    pub shared_mechanics: Vec<String>,
    pub anchors: Vec<AnchorEvidence>,
    pub score: ScoreComponents,
    pub caveats: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub work: WorkView,
    pub explanation: Explanation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastRecommendation {
    #[serde(flatten)]
    pub recommendation: Recommendation,
    pub compared_to: String,
    /// One minus curated-mechanic cosine, in [0,1], not a probability.
    pub contrast_distance: f64,
    pub differing_mechanics: Vec<String>,
    pub differing_genres: Vec<String>,
    pub rationale: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecommendationResponse {
    pub algorithm_version: String,
    pub catalogue_revision: String,
    pub cold_start: bool,
    pub eligible_candidates: usize,
    pub excluded: BTreeMap<String, usize>,
    pub main: Vec<Recommendation>,
    pub contrast: Option<ContrastRecommendation>,
    /// Queue order is explicit state and does not alter match scores.
    pub shortlist: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedCatalogue {
    pub catalogue: Catalogue,
    work_indices: BTreeMap<String, usize>,
    pub features: Vec<Vector>,
    discovery: BTreeMap<String, usize>,
}

impl PreparedCatalogue {
    pub fn new(mut catalogue: Catalogue) -> Result<Self> {
        crate::validate::catalogue(&catalogue)?;
        catalogue.works.sort_by(|a, b| a.id.cmp(&b.id));
        catalogue
            .discovery_pool
            .sort_by(|a, b| a.work_id.cmp(&b.work_id));
        let work_indices = catalogue
            .works
            .iter()
            .enumerate()
            .map(|(index, work)| (work.id.clone(), index))
            .collect();
        let features = catalogue.works.iter().map(work_features).collect();
        let discovery = catalogue
            .discovery_pool
            .iter()
            .enumerate()
            .map(|(index, item)| (item.work_id.clone(), index))
            .collect();
        Ok(Self {
            catalogue,
            work_indices,
            features,
            discovery,
        })
    }

    pub fn work(&self, id: &str) -> Option<&Work> {
        self.work_indices
            .get(id)
            .map(|index| &self.catalogue.works[*index])
    }

    pub fn work_index(&self, id: &str) -> Option<usize> {
        self.work_indices.get(id).copied()
    }

    pub fn is_discovery(&self, id: &str) -> bool {
        self.discovery.contains_key(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreMode {
    Full,
    NoNearest,
    NoMmr,
    SteamOnly,
    TierOnly,
    Editorial,
    FeatureCosine,
    SeededRandom(u64),
}

#[derive(Debug, Clone)]
struct Candidate {
    work_index: usize,
    canonical_id: String,
    availability: AvailabilityEvidence,
}

#[derive(Debug, Clone)]
struct Scored {
    recommendation: Recommendation,
    features: Vector,
    series: Option<String>,
    platforms: BTreeSet<String>,
    direct: Option<(Tier, usize)>,
    order_score: f64,
    daily_rank: u64,
}

#[derive(Debug, Clone)]
struct SteamAnchor {
    id: String,
    label: String,
    playtime: Option<u64>,
    features: Vector,
    weight: f64,
}

#[derive(Debug, Clone)]
struct RetroAnchor {
    work_index: usize,
    id: String,
    label: String,
    features: Vector,
    similarity_weight: f64,
    tier: Tier,
}

/// Explicit tier utilities and small left-order multipliers. Position bonuses
/// are +8%, +4%, 0%, -4%, -8%, then a -12% floor. They never create a tier.
pub fn left_bonus(position: usize) -> f64 {
    match position {
        0 => 0.08,
        1 => 0.04,
        2 => 0.0,
        3 => -0.04,
        4 => -0.08,
        _ => -0.12,
    }
}

pub fn direct_tier(state: &UserState, work_id: &str) -> Option<(Tier, usize)> {
    for tier in Tier::ALL {
        if let Some(position) = state
            .retro_tiers
            .get(&tier)
            .and_then(|ids| ids.iter().position(|id| id == work_id))
        {
            return Some((tier, position));
        }
    }
    None
}

pub fn effective_tier_count(state: &UserState, prepared: &PreparedCatalogue) -> usize {
    Tier::ALL
        .iter()
        .filter_map(|tier| state.retro_tiers.get(tier))
        .flatten()
        .filter(|id| {
            prepared
                .work_index(id)
                .is_some_and(|index| !prepared.features[index].is_empty())
        })
        .count()
}

pub fn blend_alpha(effective_tiered_works: usize) -> f64 {
    let n = effective_tiered_works as f64;
    (n / (n + 4.0)).min(0.85)
}

fn playtime_weight(anchor: &TasteAnchor) -> f64 {
    let Some(minutes) = anchor.playtime_minutes else {
        return 0.35;
    };
    let absolute = ((1.0 + minutes as f64).ln() / (721.0_f64).ln()).clamp(0.0, 1.0);
    let normalized = if let Some(median) = anchor.global_median_minutes.filter(|m| *m > 0) {
        // A population median is only a scale hint, not a personal rating.
        let relative = (minutes as f64 / median as f64).clamp(0.0, 2.0) / 2.0;
        0.5 * absolute + 0.5 * relative
    } else {
        absolute
    };
    0.35 + 0.65 * normalized
}

fn steam_anchors(state: &UserState) -> Vec<SteamAnchor> {
    let mut anchors: Vec<_> = state
        .taste_anchors
        .iter()
        .filter(|anchor| anchor.enabled)
        .filter_map(|anchor| {
            let features = anchor_features(anchor);
            if features.is_empty() {
                return None;
            }
            Some(SteamAnchor {
                id: anchor.id.clone(),
                label: anchor.label.clone(),
                playtime: anchor.playtime_minutes,
                features,
                weight: playtime_weight(anchor),
            })
        })
        .collect();
    anchors.sort_by(|a, b| a.id.cmp(&b.id));
    anchors
}

fn retro_anchors(state: &UserState, prepared: &PreparedCatalogue) -> (usize, Vec<RetroAnchor>) {
    let effective = effective_tier_count(state, prepared);
    let mut output = Vec::new();
    let mut series_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for tier in Tier::ALL {
        if let Some(ids) = state.retro_tiers.get(&tier) {
            for (position, id) in ids.iter().enumerate() {
                let Some(index) = prepared.work_index(id) else {
                    continue;
                };
                let features = prepared.features[index].clone();
                if features.is_empty() {
                    continue;
                }
                let work = &prepared.catalogue.works[index];
                // At most two same-series anchors contribute to the broad and
                // nearest profiles. Direct placement and alpha still count all
                // effective tiered works; this cap only limits feature dominance.
                if let Some(series) = work.series.as_deref() {
                    let count = series_counts.entry(series).or_insert(0);
                    if *count >= 2 {
                        continue;
                    }
                    *count += 1;
                }
                output.push(RetroAnchor {
                    work_index: index,
                    id: id.clone(),
                    label: work.title.clone(),
                    features,
                    similarity_weight: if tier.utility() >= 0.0 {
                        1.0 + left_bonus(position)
                    } else {
                        1.0 - left_bonus(position)
                    },
                    tier,
                });
            }
        }
    }
    (effective, output)
}

fn interruption_rank(value: &str) -> Option<u8> {
    match value {
        "low" => Some(1),
        "medium" => Some(2),
        "high" => Some(3),
        _ => None,
    }
}

fn handheld_rank(value: &str) -> Option<u8> {
    match value {
        "conditional" => Some(1),
        "good" => Some(2),
        "excellent" => Some(3),
        _ => None,
    }
}

fn minute_fit(work: &Work, minutes: u16) -> f64 {
    if minutes == 0 {
        return 0.75;
    }
    let shape = match (minutes, work.session_fit.session.as_str()) {
        (15, "rounds" | "courses" | "levels") => 1.0,
        (15, "missions" | "days" | "runs") => 0.75,
        (15, _) => 0.25,
        (30, "rounds" | "courses" | "levels" | "missions" | "days" | "runs") => 1.0,
        (30, "episodes") => 0.75,
        (30, _) => 0.35,
        (60, "campaign" | "chapters") => 0.85,
        (60, _) => 1.0,
        _ => 1.0,
    };
    let interruption = match work.session_fit.interruption_tolerance.as_str() {
        "high" => 1.0,
        "medium" if minutes <= 30 => 0.8,
        "medium" => 0.9,
        "low" if minutes <= 15 => 0.2,
        "low" if minutes <= 30 => 0.55,
        _ => 0.8,
    };
    0.65 * shape + 0.35 * interruption
}

fn session_score(work: &Work, request: &RecommendationRequest) -> f64 {
    let shape = if request.session.shapes.is_empty() {
        match work.session_fit.session.as_str() {
            "rounds" | "runs" | "levels" | "courses" => 0.9,
            "missions" | "days" | "episodes" => 0.8,
            "chapters" => 0.7,
            "freeform" => 0.65,
            "campaign" => 0.55,
            _ => 0.5,
        }
    } else {
        1.0
    };
    let interruption = match work.session_fit.interruption_tolerance.as_str() {
        "high" => 1.0,
        "medium" => 0.75,
        "low" => 0.4,
        _ => 0.5,
    };
    0.8 * (0.6 * shape + 0.4 * interruption) + 0.2 * minute_fit(work, request.minutes)
}

fn handheld_score(work: &Work) -> f64 {
    match work.session_fit.handheld_fit.as_str() {
        "excellent" => 1.0,
        "good" => 0.8,
        "conditional" => 0.45,
        _ => 0.5,
    }
}

fn editorial_prior(work: &Work, discovery: bool) -> f64 {
    // This is a transparent curation/coverage prior, not a review or rating.
    let confidence: f64 = match work.confidence.as_str() {
        "high" => 0.60,
        "medium" => 0.52,
        _ => 0.45,
    };
    let corroboration = if work
        .releases
        .iter()
        .any(|release| release.source_ids.len() > 1)
    {
        0.04
    } else {
        0.0
    };
    let provenance = if work.provenance.is_empty() {
        0.0
    } else {
        0.03
    };
    let editorial_discovery = if discovery { 0.03 } else { 0.0 };
    (confidence + corroboration + provenance + editorial_discovery).clamp(0.35, 0.70)
}

fn work_view(prepared: &PreparedCatalogue, work: &Work) -> WorkView {
    WorkView {
        id: work.id.clone(),
        title: work.title.clone(),
        series: work.series.clone(),
        genres: work.genres.clone(),
        mechanics: work.mechanics.clone(),
        description: work.description.clone(),
        releases: work
            .releases
            .iter()
            .map(|release| PlatformRelease {
                platform: release.platform.clone(),
                platform_name: prepared.catalogue.platforms[&release.platform].name.clone(),
                year: release.year,
            })
            .collect(),
        session_fit: work.session_fit.clone(),
        artwork: work.artwork.clone(),
    }
}

fn device_availability(entries: &[&DeviceEntry]) -> AvailabilityEvidence {
    let mut regions = BTreeSet::new();
    let mut discs = BTreeSet::new();
    for entry in entries {
        regions.extend(entry.variant.regions.iter().cloned());
        if let Some(disc) = entry.variant.disc_number {
            discs.insert(disc);
        }
    }
    AvailabilityEvidence {
        scope: AvailabilityScope::OnDevice,
        label: "on_device".into(),
        evidence: "Resolved filename/metadata join on the loaded device; not proof of purchase, ownership, contents or playability.".into(),
        regions: regions.into_iter().collect(),
        disc_numbers: discs.into_iter().collect(),
        device_variant_count: entries.len(),
    }
}

fn candidates(
    prepared: &PreparedCatalogue,
    state: &UserState,
    device: Option<&DeviceResolution>,
    request: &RecommendationRequest,
) -> Vec<Candidate> {
    let allowed: BTreeSet<_> = request.availability.iter().copied().collect();
    let mut device_groups: BTreeMap<String, (usize, Vec<&DeviceEntry>)> = BTreeMap::new();
    if let Some(device) = device {
        let mut entries: Vec<_> = device.entries.iter().collect();
        entries.sort_by(|a, b| a.device_entry_id.cmp(&b.device_entry_id));
        for entry in entries {
            if entry.status != DeviceStatus::ResolvedCatalogue || !entry.recommendation_eligible {
                continue;
            }
            let (Some(canonical), Some(catalogue_id)) = (
                entry.canonical_work_id.as_deref(),
                entry.catalogue_work_id.as_deref(),
            ) else {
                continue;
            };
            let Some(index) = prepared.work_index(catalogue_id) else {
                continue;
            };
            device_groups
                .entry(canonical.into())
                .or_insert_with(|| (index, Vec::new()))
                .1
                .push(entry);
        }
    }
    let present: BTreeSet<&str> = device
        .map(|device| device.present_work_ids.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let mut selected: BTreeMap<String, Candidate> = BTreeMap::new();
    for work_index in 0..prepared.catalogue.works.len() {
        let work = &prepared.catalogue.works[work_index];
        if !work.recommendation_eligible || prepared.features[work_index].is_empty() {
            continue;
        }
        let device_group = device_groups.get(&work.id);
        let scope = if device_group.is_some() && allowed.contains(&AvailabilityScope::OnDevice) {
            Some(AvailabilityScope::OnDevice)
        } else if state.owned_elsewhere.contains(&work.id)
            && allowed.contains(&AvailabilityScope::OwnedElsewhere)
        {
            Some(AvailabilityScope::OwnedElsewhere)
        } else if prepared.is_discovery(&work.id)
            && allowed.contains(&AvailabilityScope::Discover)
            && device_group.is_none()
            && !state.owned_elsewhere.contains(&work.id)
            && !present.contains(work.id.as_str())
        {
            Some(AvailabilityScope::Discover)
        } else {
            None
        };
        let Some(scope) = scope else { continue };
        let availability = match scope {
            AvailabilityScope::OnDevice => device_availability(&device_group.expect("checked").1),
            AvailabilityScope::OwnedElsewhere => AvailabilityEvidence {
                scope,
                label: "owned_elsewhere".into(),
                evidence:
                    "Explicit user-owned-elsewhere assertion; never inferred from device files."
                        .into(),
                regions: Vec::new(),
                disc_numbers: Vec::new(),
                device_variant_count: 0,
            },
            AvailabilityScope::Discover => AvailabilityEvidence {
                scope,
                label: "discover".into(),
                evidence: if device.is_none() {
                    "Generic discovery candidate; no local library exclusion is applied because no device library is loaded.".into()
                } else {
                    "Generic discovery candidate; local device and owned-elsewhere exclusions were applied in this browser.".into()
                },
                regions: Vec::new(),
                disc_numbers: Vec::new(),
                device_variant_count: 0,
            },
        };
        selected.insert(
            work.id.clone(),
            Candidate {
                work_index,
                canonical_id: work.id.clone(),
                availability,
            },
        );
    }
    // A non-public canonical alias still deduplicates to its public work. The
    // normal data contract uses identical canonical/catalogue IDs.
    let mut seen_canonical = BTreeSet::new();
    selected
        .into_values()
        .filter(|candidate| seen_canonical.insert(candidate.canonical_id.clone()))
        .collect()
}

fn eligibility(
    prepared: &PreparedCatalogue,
    state: &UserState,
    candidate: &Candidate,
    request: &RecommendationRequest,
) -> std::result::Result<(), &'static str> {
    let work = &prepared.catalogue.works[candidate.work_index];
    if prepared.features[candidate.work_index].is_empty() {
        return Err("unknown_features");
    }
    // Any explicit Retro Tier is a deliberate ranking, not a request to see the
    // same work again in Picks. The work remains in the library and tier board,
    // and its tier still contributes to the local preference profile.
    if direct_tier(state, &work.id).is_some() {
        return Err("ranked");
    }
    if request.lightweight_only
        && work
            .requirements
            .as_ref()
            .and_then(|requirements| requirements.lightweight)
            != Some(true)
    {
        return Err("lightweight_requirements_unknown_or_demanding");
    }
    match state
        .work_states
        .get(&work.id)
        .map(|state| state.status)
        .unwrap_or_default()
    {
        WorkStatus::Completed => return Err("completed"),
        WorkStatus::Dismissed => return Err("dismissed_exact_work"),
        _ => {}
    }
    if request.avoid_work_ids.contains(&work.id) {
        return Err("session_skipped_not_persisted");
    }
    if request.platform.as_ref().is_some_and(|platform| {
        !work
            .releases
            .iter()
            .any(|release| &release.platform == platform)
    }) {
        return Err("platform");
    }
    let mechanics: BTreeSet<&str> = work.mechanics.iter().map(String::as_str).collect();
    let mood_matches = match request.mood {
        Mood::Any => true,
        Mood::Social => mechanics.iter().any(|id| {
            matches!(
                *id,
                "local-co-op" | "online-co-op" | "co-op-campaign" | "party-game"
            )
        }),
        Mood::Focused => mechanics.iter().any(|id| {
            matches!(
                *id,
                "puzzle"
                    | "grid-tactics"
                    | "turn-based-rpg"
                    | "turn-based-strategy"
                    | "real-time-strategy"
                    | "real-time-tactics"
                    | "management"
                    | "tower-defense"
                    | "immersive-sim"
                    | "deck-construction"
                    | "folder-construction"
            )
        }),
        Mood::Relaxed => {
            work.session_fit.interruption_tolerance == "high"
                && !mechanics
                    .iter()
                    .any(|id| matches!(*id, "bullet-hell" | "permadeath" | "arcade-difficulty"))
        }
        Mood::Adventurous => mechanics.iter().any(|id| {
            matches!(
                *id,
                "exploration"
                    | "nonlinear-exploration"
                    | "procedural-dungeons"
                    | "permadeath"
                    | "immersive-sim"
                    | "systemic-interaction"
            )
        }),
    };
    if !mood_matches {
        return Err("mood");
    }
    if request.minutes == 15 {
        if !matches!(
            work.session_fit.session.as_str(),
            "rounds" | "courses" | "levels" | "missions" | "days" | "runs"
        ) {
            return Err("minute_session_fit");
        }
        if work.session_fit.interruption_tolerance == "low" {
            return Err("minute_interruption_fit");
        }
    } else if request.minutes == 30
        && matches!(work.session_fit.session.as_str(), "campaign" | "chapters")
    {
        return Err("minute_session_fit");
    }
    if !request.session.shapes.is_empty()
        && !request.session.shapes.contains(&work.session_fit.session)
    {
        return Err("session_shape");
    }
    if let Some(minimum) = request.session.minimum_interruption_tolerance.as_deref() {
        let Some(minimum) = interruption_rank(minimum) else {
            return Err("invalid_request_interruption");
        };
        if interruption_rank(&work.session_fit.interruption_tolerance)
            .is_none_or(|actual| actual < minimum)
        {
            return Err("interruption_fit");
        }
    }
    let minimum_handheld = if request.handheld.required {
        request.handheld.minimum_fit.as_deref().unwrap_or("good")
    } else {
        request
            .handheld
            .minimum_fit
            .as_deref()
            .unwrap_or("conditional")
    };
    let Some(minimum) = handheld_rank(minimum_handheld) else {
        return Err("invalid_request_handheld");
    };
    if handheld_rank(&work.session_fit.handheld_fit).is_none_or(|actual| actual < minimum) {
        return Err("handheld_fit");
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn score_candidate(
    prepared: &PreparedCatalogue,
    candidate: Candidate,
    request: &RecommendationRequest,
    steam: &[SteamAnchor],
    retro: &[RetroAnchor],
    effective_tiers: usize,
    mode: ScoreMode,
    direct: Option<(Tier, usize)>,
) -> Scored {
    let work = &prepared.catalogue.works[candidate.work_index];
    let features = prepared.features[candidate.work_index].clone();
    let session_fit = session_score(work, request);
    let handheld_fit = handheld_score(work);
    let editorial = editorial_prior(work, prepared.is_discovery(&work.id));

    let mut nearest_steam: Option<(usize, f64)> = None;
    let mut steam_profile = Vector::new();
    let mut steam_weight = 0.0;
    for (index, anchor) in steam.iter().enumerate() {
        let similarity = cosine(&features, &anchor.features);
        if similarity > 0.0
            && nearest_steam.is_none_or(|(best_index, best)| {
                similarity > best || (similarity == best && steam[index].id < steam[best_index].id)
            })
        {
            nearest_steam = Some((index, similarity));
        }
        add_scaled(&mut steam_profile, &anchor.features, anchor.weight);
        steam_weight += anchor.weight;
    }
    if steam_weight > 0.0 {
        for value in steam_profile.values_mut() {
            *value /= steam_weight;
        }
    }
    let broader_steam = cosine(&features, &steam_profile);
    let steam_reliability = steam_weight / (steam_weight + 3.0);
    let nearest_steam_similarity = nearest_steam.map(|(_, similarity)| similarity);
    let raw_steam = if mode == ScoreMode::NoNearest {
        broader_steam
    } else if let Some((_, nearest)) = nearest_steam {
        // Non-diluting: the nearest supported anchor supplies 75%; the broad
        // profile only supplies 25%, rather than averaging every played game.
        0.75 * nearest + 0.25 * broader_steam
    } else {
        broader_steam
    };
    let steam_affinity = (!steam.is_empty()).then_some(raw_steam * steam_reliability);
    let preference = if let Some(steam_affinity) = steam_affinity {
        0.75 * steam_affinity + 0.25 * editorial
    } else {
        // Honest no-source cold start; there is no synthetic zero-hour penalty.
        0.50 * editorial + 0.30 * session_fit + 0.20 * handheld_fit
    };

    let mut nearest_retro: Option<(usize, f64)> = None;
    let mut retro_profile = Vector::new();
    for (index, anchor) in retro.iter().enumerate() {
        // Leave-one-out/self-reference exclusion for a directly tiered work.
        if anchor.work_index == candidate.work_index {
            continue;
        }
        let similarity = cosine(&features, &anchor.features);
        if similarity > 0.0
            && nearest_retro.is_none_or(|(best_index, best)| {
                similarity > best || (similarity == best && retro[index].id < retro[best_index].id)
            })
        {
            nearest_retro = Some((index, similarity));
        }
        let signed_weight = anchor.tier.utility() * anchor.similarity_weight;
        add_scaled(&mut retro_profile, &anchor.features, signed_weight);
    }
    let norm = retro_profile.values().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 0.0 {
        for value in retro_profile.values_mut() {
            *value /= norm;
        }
    }
    let broader_retro = cosine(&features, &retro_profile);
    let nearest_retro_similarity = nearest_retro.map(|(_, similarity)| similarity);
    let nearest_retro_utility = nearest_retro
        .map(|(index, similarity)| similarity * retro[index].tier.utility())
        .unwrap_or(0.0);
    let raw_retro = if mode == ScoreMode::NoNearest {
        broader_retro
    } else {
        0.75 * nearest_retro_utility + 0.25 * broader_retro
    };
    let retro_reliability = effective_tiers as f64 / (effective_tiers as f64 + 3.0);
    let inferred_retro = raw_retro * retro_reliability;
    let bonus = direct
        .map(|(_, position)| left_bonus(position))
        .unwrap_or(0.0);
    let mut retro_utility = if let Some((tier, _)) = direct {
        tier.utility()
            * if tier.utility() >= 0.0 {
                1.0 + bonus
            } else {
                1.0 - bonus
            }
    } else {
        inferred_retro
    };
    let alpha = blend_alpha(effective_tiers);
    let mut match_index = (1.0 - alpha) * preference + alpha * retro_utility;

    match mode {
        ScoreMode::SteamOnly => {
            retro_utility = 0.0;
            match_index = steam_affinity.unwrap_or(0.0);
        }
        ScoreMode::TierOnly => {
            match_index = if effective_tiers == 0 {
                editorial
            } else {
                retro_utility
            };
        }
        ScoreMode::Editorial => {
            match_index = editorial;
        }
        ScoreMode::FeatureCosine => {
            let unweighted = if steam.is_empty() {
                0.0
            } else {
                steam
                    .iter()
                    .map(|anchor| cosine(&features, &anchor.features))
                    .sum::<f64>()
                    / steam.len() as f64
            };
            match_index = unweighted;
        }
        ScoreMode::SeededRandom(seed) => {
            match_index = seeded_unit(seed, &work.id);
        }
        _ => {}
    }

    let mut anchors = Vec::new();
    let mut shared_mechanics = BTreeSet::new();
    if let Some((index, similarity)) = nearest_steam {
        let anchor = &steam[index];
        let common = shared(&features, &anchor.features);
        shared_mechanics.extend(common.iter().cloned());
        anchors.push(AnchorEvidence {
            id: anchor.id.clone(),
            label: anchor.label.clone(),
            kind: stateless_anchor_kind(&anchor.id).into(),
            similarity,
            shared_mechanics: common,
            playtime_minutes: anchor.playtime,
            tier: None,
        });
    }
    if direct.is_none() {
        if let Some((index, similarity)) = nearest_retro {
            let anchor = &retro[index];
            let common = shared(&features, &anchor.features);
            shared_mechanics.extend(common.iter().cloned());
            anchors.push(AnchorEvidence {
                id: anchor.id.clone(),
                label: anchor.label.clone(),
                kind: "retro".into(),
                similarity,
                shared_mechanics: common,
                playtime_minutes: None,
                tier: Some(anchor.tier),
            });
        }
    }
    let mut caveats = vec![
        "Match index is a heuristic, not a calibrated probability.".into(),
        format!(
            "Evidence uses {} curated mechanics; unknown mechanics are not inferred.",
            work.mechanics.len()
        ),
    ];
    if steam_affinity.is_none() {
        caveats.push("No enabled, mapped Steam/baseline/synthetic anchors: session, handheld and editorial coverage drive the cold-start preference.".into());
    }
    if effective_tiers == 0 {
        caveats
            .push("Retro tier profile is empty; no tiers were inferred or auto-populated.".into());
    }
    if direct.is_some() {
        caveats.push("Direct tier uses its explicit rank and left-order bonus; the candidate was excluded as its own retro anchor.".into());
    }
    if candidate.availability.scope == AvailabilityScope::OnDevice {
        caveats.push("On-device evidence is filename-only and is not purchase ownership.".into());
    }
    if candidate.availability.scope == AvailabilityScope::Discover
        && candidate
            .availability
            .evidence
            .starts_with("Generic discovery candidate; no local library")
    {
        caveats.push(
            "No device library is loaded; only generic discovery candidates are shown.".into(),
        );
    }

    let order_score = match_index;
    let mut scored = Scored {
        recommendation: Recommendation {
            work: work_view(prepared, work),
            explanation: Explanation {
                algorithm_version: ALGORITHM_VERSION.into(),
                catalogue_revision: prepared.catalogue.catalogue_revision.clone(),
                availability: candidate.availability,
                shared_mechanics: shared_mechanics.into_iter().collect(),
                anchors,
                score: ScoreComponents {
                    preference_p: preference,
                    steam_affinity,
                    nearest_steam_similarity,
                    broader_steam_similarity: (!steam.is_empty()).then_some(broader_steam),
                    steam_reliability: (!steam.is_empty()).then_some(steam_reliability),
                    editorial_prior: editorial,
                    retro_utility_r: retro_utility,
                    nearest_retro_similarity,
                    broader_retro_utility: (effective_tiers > 0).then_some(broader_retro),
                    retro_reliability,
                    alpha,
                    session_fit,
                    handheld_fit,
                    direct_tier: direct.map(|(tier, _)| tier),
                    left_to_right_bonus: bonus,
                    match_index,
                },
                caveats,
            },
        },
        features,
        series: work.series.clone(),
        platforms: work
            .releases
            .iter()
            .map(|release| release.platform.clone())
            .collect(),
        direct,
        order_score,
        daily_rank: if request.request_kind == RequestKind::Daily {
            let day = request.day_key.as_deref().unwrap_or("undated-daily");
            (seeded_unit(0, &format!("{day}|{}", work.id)) * (1_u64 << 53) as f64) as u64
        } else {
            0
        },
    };
    canonicalize_explanation(&mut scored.recommendation.explanation);
    scored.order_score = scored.recommendation.explanation.score.match_index;
    scored
}

/// Canonicalize exposed arithmetic and ordering keys to avoid one-ULP JSON or
/// ordering differences between native and WASM code generation. Twelve
/// decimal places are far beyond the precision of this heuristic's evidence.
fn canonical(value: f64) -> f64 {
    if value == 0.0 {
        return 0.0;
    }
    let rounded = (value * 1_000_000_000_000.0).round() / 1_000_000_000_000.0;
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

fn canonical_option(value: &mut Option<f64>) {
    if let Some(value) = value {
        *value = canonical(*value);
    }
}

fn canonicalize_explanation(explanation: &mut Explanation) {
    let score = &mut explanation.score;
    score.preference_p = canonical(score.preference_p);
    score.editorial_prior = canonical(score.editorial_prior);
    score.retro_utility_r = canonical(score.retro_utility_r);
    score.retro_reliability = canonical(score.retro_reliability);
    score.alpha = canonical(score.alpha);
    score.session_fit = canonical(score.session_fit);
    score.handheld_fit = canonical(score.handheld_fit);
    score.left_to_right_bonus = canonical(score.left_to_right_bonus);
    score.match_index = canonical(score.match_index);
    canonical_option(&mut score.steam_affinity);
    canonical_option(&mut score.nearest_steam_similarity);
    canonical_option(&mut score.broader_steam_similarity);
    canonical_option(&mut score.steam_reliability);
    canonical_option(&mut score.nearest_retro_similarity);
    canonical_option(&mut score.broader_retro_utility);
    for anchor in &mut explanation.anchors {
        anchor.similarity = canonical(anchor.similarity);
    }
}

fn stateless_anchor_kind(id: &str) -> &str {
    if id.starts_with("synthetic:") {
        "synthetic"
    } else if id.starts_with("baseline:") {
        "baseline"
    } else {
        "steam"
    }
}

fn seeded_unit(seed: u64, id: &str) -> f64 {
    // Stable FNV-1a followed by SplitMix64; no platform RNG or hash iteration.
    let mut hash = 0xcbf29ce484222325_u64 ^ seed;
    for byte in id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xbf58476d1ce4e5b9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94d049bb133111eb);
    hash ^= hash >> 31;
    (hash >> 11) as f64 / ((1_u64 << 53) as f64)
}

fn descending_score(left: &Scored, right: &Scored) -> std::cmp::Ordering {
    right
        .order_score
        .total_cmp(&left.order_score)
        .then_with(|| right.daily_rank.cmp(&left.daily_rank))
        .then_with(|| {
            left.recommendation
                .work
                .id
                .cmp(&right.recommendation.work.id)
        })
}

fn direct_group(item: &Scored) -> u8 {
    match item.direct.map(|(tier, _)| tier) {
        Some(Tier::S | Tier::A | Tier::B | Tier::C) => 0,
        None => 1,
        Some(Tier::D | Tier::F) => 2,
    }
}

fn base_sort(items: &mut [Scored]) {
    items.sort_by(|left, right| {
        direct_group(left).cmp(&direct_group(right)).then_with(|| {
            match (left.direct, right.direct) {
                (Some((left_tier, left_pos)), Some((right_tier, right_pos))) => right_tier
                    .utility()
                    .total_cmp(&left_tier.utility())
                    .then_with(|| left_pos.cmp(&right_pos))
                    .then_with(|| descending_score(left, right)),
                _ => descending_score(left, right),
            }
        })
    });
}

fn diversify(items: Vec<Scored>, limit: usize, use_mmr: bool) -> Vec<Scored> {
    if limit == 0 {
        return Vec::new();
    }
    let mut ranked = items;
    base_sort(&mut ranked);
    if !use_mmr {
        return ranked.into_iter().take(limit).collect();
    }
    // Ranked works are filtered by eligibility before this stage. The legacy
    // direct-placement branches remain inert for Picks; MMR diversifies only
    // the eligible unranked recommendation head.
    let mut output = Vec::new();
    let mut remaining = Vec::new();
    let mut negative = Vec::new();
    for item in ranked {
        match direct_group(&item) {
            0 if output.len() < limit => output.push(item),
            2 => negative.push(item),
            group => {
                let _ = group;
                remaining.push(item);
            }
        }
    }
    let mut deferred_series = Vec::new();
    while output.len() < limit && !remaining.is_empty() {
        let best = remaining[0].order_score;
        let relevance_floor = best - 0.35;
        let mut selected: Option<usize> = None;
        let mut selected_value = f64::NEG_INFINITY;
        for (index, candidate) in remaining.iter().enumerate() {
            // A bounded relevance window prevents diversity from displacing a
            // substantially stronger fit with a merely distant weak item.
            if candidate.order_score < relevance_floor {
                continue;
            }
            let series_count = output
                .iter()
                .filter(|chosen| chosen.series.is_some() && chosen.series == candidate.series)
                .count();
            if series_count >= 2 {
                continue;
            }
            let max_similarity = output
                .iter()
                .map(|chosen| cosine(&candidate.features, &chosen.features))
                .fold(0.0_f64, f64::max);
            let same_series = output
                .iter()
                .any(|chosen| chosen.series.is_some() && chosen.series == candidate.series);
            let same_platform = output
                .iter()
                .any(|chosen| !chosen.platforms.is_disjoint(&candidate.platforms));
            let adjusted = candidate.order_score
                - 0.06 * max_similarity
                - 0.05 * if same_series { 1.0 } else { 0.0 }
                - 0.02 * if same_platform { 1.0 } else { 0.0 };
            if selected.is_none()
                || adjusted > selected_value
                || (adjusted == selected_value
                    && (candidate.daily_rank > remaining[selected.expect("some")].daily_rank
                        || (candidate.daily_rank == remaining[selected.expect("some")].daily_rank
                            && candidate.recommendation.work.id
                                < remaining[selected.expect("some")].recommendation.work.id)))
            {
                selected = Some(index);
                selected_value = adjusted;
            }
        }
        if let Some(index) = selected {
            output.push(remaining.remove(index));
        } else {
            // Counts only increase after a selection, so retrying an entirely
            // deferred set cannot make progress. Fill from it only if the head
            // would otherwise be short.
            deferred_series.append(&mut remaining);
            break;
        }
    }
    remaining.extend(deferred_series);
    remaining.extend(negative);
    base_sort(&mut remaining);
    output.extend(remaining);
    output.truncate(limit);
    output
}

fn contrast(
    prepared: &PreparedCatalogue,
    main: &[Scored],
    eligible: &[Scored],
) -> Option<ContrastRecommendation> {
    let primary = main.first()?;
    let main_ids: BTreeSet<_> = main
        .iter()
        .map(|item| item.recommendation.work.id.as_str())
        .collect();
    let mut choices: Vec<_> = eligible
        .iter()
        .filter(|choice| {
            let id = choice.recommendation.work.id.as_str();
            id != primary.recommendation.work.id
                && !main_ids.contains(id)
                && choice.series != primary.series
                && choice.order_score >= 0.10
                && choice.recommendation.explanation.score.editorial_prior >= 0.5
                && !choice.features.is_empty()
        })
        .filter_map(|choice| {
            let distance = 1.0 - cosine(&primary.features, &choice.features);
            (distance >= 0.45).then_some((choice, distance))
        })
        .collect();
    choices.sort_by(|(left, left_distance), (right, right_distance)| {
        right_distance
            .total_cmp(left_distance)
            .then_with(|| descending_score(left, right))
    });
    let (choice, distance) = choices.into_iter().next()?;
    let differing_mechanics = choice
        .recommendation
        .work
        .mechanics
        .iter()
        .filter(|mechanic| !primary.recommendation.work.mechanics.contains(mechanic))
        .cloned()
        .collect::<Vec<_>>();
    let differing_genres = choice
        .recommendation
        .work
        .genres
        .iter()
        .filter(|genre| !primary.recommendation.work.genres.contains(genre))
        .cloned()
        .collect::<Vec<_>>();
    if differing_mechanics.is_empty() {
        return None;
    }
    let _ = prepared;
    Some(ContrastRecommendation {
        recommendation: choice.recommendation.clone(),
        compared_to: primary.recommendation.work.id.clone(),
        contrast_distance: canonical(distance),
        rationale: format!(
            "A known-feature contrast to {}: it differs in {} and retains session, state and editorial eligibility.",
            primary.recommendation.work.title,
            differing_mechanics.join(", ")
        ),
        differing_mechanics,
        differing_genres,
    })
}

pub fn recommend(
    prepared: &PreparedCatalogue,
    state: &UserState,
    device: Option<&DeviceResolution>,
    request: &RecommendationRequest,
    mode: ScoreMode,
) -> Result<RecommendationResponse> {
    if request.limit > 100 {
        return Err(CoreError::new("recommendation limit cannot exceed 100"));
    }
    if request.availability.is_empty() {
        return Err(CoreError::new(
            "at least one availability scope is required",
        ));
    }
    if ![0, 15, 30, 60, 120].contains(&request.minutes) {
        return Err(CoreError::new(
            "minutes must be one of 0, 15, 30, 60 or 120",
        ));
    }
    if request
        .platform
        .as_ref()
        .is_some_and(|platform| !prepared.catalogue.platforms.contains_key(platform))
    {
        return Err(CoreError::new("unknown recommendation platform"));
    }
    if request.request_kind == RequestKind::Daily
        && request.day_key.as_ref().is_some_and(|day| day.is_empty())
    {
        return Err(CoreError::new("daily day_key cannot be empty"));
    }
    for shape in &request.session.shapes {
        if !prepared
            .catalogue
            .taxonomy
            .session_shapes
            .contains_key(shape)
        {
            return Err(CoreError::new(format!(
                "unknown requested session shape {shape}"
            )));
        }
    }
    if let Some(value) = &request.session.minimum_interruption_tolerance {
        if interruption_rank(value).is_none() {
            return Err(CoreError::new("invalid minimum interruption tolerance"));
        }
    }
    if let Some(value) = &request.handheld.minimum_fit {
        if handheld_rank(value).is_none() {
            return Err(CoreError::new("invalid minimum handheld fit"));
        }
    }
    let mut excluded = BTreeMap::new();
    let candidates = candidates(prepared, state, device, request);
    let steam = steam_anchors(state);
    let (effective_tiers, retro) = retro_anchors(state, prepared);
    let mut eligible = Vec::new();
    for candidate in candidates {
        match eligibility(prepared, state, &candidate, request) {
            Ok(()) => {
                let direct = if matches!(
                    mode,
                    ScoreMode::Full | ScoreMode::NoNearest | ScoreMode::NoMmr | ScoreMode::TierOnly
                ) {
                    direct_tier(state, &prepared.catalogue.works[candidate.work_index].id)
                } else {
                    None
                };
                eligible.push(score_candidate(
                    prepared,
                    candidate,
                    request,
                    &steam,
                    &retro,
                    effective_tiers,
                    mode,
                    direct,
                ));
            }
            Err(reason) if reason.starts_with("invalid_request") => {
                return Err(CoreError::new(reason));
            }
            Err(reason) => *excluded.entry(reason.into()).or_insert(0) += 1,
        }
    }
    let eligible_count = eligible.len();
    let use_mmr = mode != ScoreMode::NoMmr
        && !matches!(
            mode,
            ScoreMode::Editorial | ScoreMode::SeededRandom(_) | ScoreMode::FeatureCosine
        );
    let main = diversify(eligible.clone(), request.limit, use_mmr);
    let contrast = if request.include_contrast {
        contrast(prepared, &main, &eligible)
    } else {
        None
    };
    let shortlist = state
        .work_states
        .iter()
        .filter(|(_, work)| work.status == WorkStatus::Shortlisted)
        .map(|(id, _)| id.clone())
        .collect();
    Ok(RecommendationResponse {
        algorithm_version: ALGORITHM_VERSION.into(),
        catalogue_revision: prepared.catalogue.catalogue_revision.clone(),
        cold_start: steam.is_empty() && effective_tiers == 0,
        eligible_candidates: eligible_count,
        excluded,
        main: main.into_iter().map(|item| item.recommendation).collect(),
        contrast,
        shortlist,
    })
}
