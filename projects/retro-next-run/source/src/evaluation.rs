use crate::engine::Engine;
use crate::error::Result;
use crate::features::cosine;
use crate::model::*;
use crate::recommend::{PreparedCatalogue, RecommendationResponse, ScoreMode, ALGORITHM_VERSION};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const EVALUATION_FIXTURE_VERSION: &str = "synthetic-evaluation-1.0";
pub const SEEDED_RANDOM_SEED: u64 = 0x5eed_2026;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EvaluationMetrics {
    pub ndcg_at_10: f64,
    pub recall_at_5: f64,
    pub recall_at_10: f64,
    pub mrr: f64,
    pub pairwise_relevance_accuracy: f64,
    pub intra_list_similarity: f64,
    pub distinct_genres_at_10: f64,
    pub distinct_platforms_at_10: f64,
    pub distinct_series_at_10: f64,
    pub relevance_loss: f64,
    pub recommendation_coverage: f64,
    pub explanation_coverage: f64,
    pub contrast_distance: f64,
    pub contrast_coverage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueryEvaluation {
    pub profile: String,
    pub main_work_ids: Vec<String>,
    pub contrast_work_id: Option<String>,
    pub contrast_distance: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VariantEvaluation {
    pub variant: String,
    pub metrics: EvaluationMetrics,
    pub queries: Vec<QueryEvaluation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EvaluationReport {
    pub fixture_version: String,
    pub algorithm_version: String,
    pub fixture_notice: String,
    pub profiles: usize,
    pub candidate_works: usize,
    pub seeded_random_seed: u64,
    pub metric_definitions: BTreeMap<String, String>,
    pub variants: Vec<VariantEvaluation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParityFixture {
    pub fixture_version: String,
    pub catalogue: Catalogue,
    pub state: UserState,
    pub request: RecommendationRequest,
    pub expected: RecommendationResponse,
}

struct QueryFixture {
    name: &'static str,
    state: UserState,
    relevance: BTreeMap<&'static str, u32>,
}

fn source() -> Source {
    Source::OriginalEditorial {
        revision: "synthetic-1".into(),
        url: None,
        license: "CC0-1.0".into(),
        notes: "Entirely synthetic evaluation fixture; no personal or third-party records.".into(),
    }
}

fn taxonomy() -> Taxonomy {
    let mechanics = [
        "action-horror",
        "arcade-difficulty",
        "beat-em-up",
        "bullet-hell",
        "co-op-campaign",
        "deck-construction",
        "exploration",
        "grid-tactics",
        "local-co-op",
        "management",
        "nonlinear-exploration",
        "party-rpg",
        "precision-platforming",
        "puzzle",
        "run-and-gun",
        "racing",
        "real-time-strategy",
        "score-chasing",
        "shmup",
        "survival-horror",
        "survival-resource-management",
        "time-attack",
        "tower-defense",
        "turn-based-rpg",
        "turn-based-strategy",
        "twin-stick-shooter",
        "vehicle-combat",
    ];
    Taxonomy {
        genres: [
            "action",
            "card-game",
            "platformer",
            "puzzle",
            "racing",
            "role-playing",
            "shooter",
            "strategy",
            "survival-horror",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        mechanics: mechanics
            .into_iter()
            .map(|id| (id.into(), format!("Synthetic definition of {id}.")))
            .collect(),
        session_shapes: ["rounds", "levels", "missions", "campaign"]
            .into_iter()
            .map(|id| (id.into(), format!("Synthetic {id}.")))
            .collect(),
        interruption_tolerance: ["low", "medium", "high"]
            .into_iter()
            .map(|id| (id.into(), format!("Synthetic {id}.")))
            .collect(),
        handheld_fit: ["conditional", "good", "excellent"]
            .into_iter()
            .map(|id| (id.into(), format!("Synthetic {id}.")))
            .collect(),
    }
}

#[allow(clippy::too_many_arguments)]
fn synthetic_work(
    id: &str,
    series: &str,
    genre: &str,
    mechanics: &[&str],
    platform: &str,
    year: u16,
    session: &str,
    interruption: &str,
    handheld: &str,
    confidence: &str,
) -> Work {
    Work {
        id: id.into(),
        title: format!("Synthetic {}", id.replace('-', " ")),
        kind: WorkKind::Game,
        series: Some(series.into()),
        aliases: Vec::new(),
        releases: vec![Release {
            platform: platform.into(),
            year,
            title: format!("Synthetic {id}"),
            source_ids: vec!["synthetic-editorial".into()],
            confidence: confidence.into(),
        }],
        genres: vec![genre.into()],
        mechanics: mechanics.iter().map(|id| (*id).into()).collect(),
        description: format!("Permission-free synthetic description for {id}."),
        session_fit: SessionFit {
            session: session.into(),
            interruption_tolerance: interruption.into(),
            handheld_fit: handheld.into(),
            note: "Synthetic fit label for deterministic evaluation.".into(),
        },
        included_work_ids: Vec::new(),
        recommendation_eligible: true,
        confidence: confidence.into(),
        provenance: vec![Provenance {
            source_id: "synthetic-editorial".into(),
            fields: vec!["genres".into(), "mechanics".into(), "session_fit".into()],
            confidence: confidence.into(),
        }],
        artwork: Artwork {
            kind: "generated-placeholder".into(),
            uri: None,
        },
    }
}

pub fn synthetic_catalogue() -> Catalogue {
    let platforms: BTreeMap<String, Platform> = [
        "arcade", "gb", "gba", "gbc", "gc", "genesis", "ms-dos", "ngpc", "psx", "psp", "snes",
    ]
    .into_iter()
    .map(|id| {
        (
            id.into(),
            Platform {
                name: format!("Synthetic {id}"),
                kind: if ["gb", "gba", "gbc", "ngpc", "psp"].contains(&id) {
                    "handheld"
                } else {
                    "console"
                }
                .into(),
            },
        )
    })
    .collect();
    let works = vec![
        synthetic_work(
            "alpha-shmup",
            "Vector",
            "shooter",
            &["shmup", "score-chasing", "arcade-difficulty"],
            "arcade",
            1987,
            "rounds",
            "medium",
            "excellent",
            "high",
        ),
        synthetic_work(
            "beta-shmup",
            "Vector",
            "shooter",
            &["shmup", "score-chasing"],
            "snes",
            1992,
            "levels",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "gamma-shmup",
            "Nebula",
            "shooter",
            &["shmup", "score-chasing"],
            "gb",
            1991,
            "rounds",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "gamma-bullet",
            "Nebula",
            "shooter",
            &["bullet-hell", "shmup", "arcade-difficulty"],
            "arcade",
            1997,
            "rounds",
            "low",
            "conditional",
            "high",
        ),
        synthetic_work(
            "delta-run-gun",
            "Vector",
            "action",
            &["run-and-gun", "score-chasing"],
            "genesis",
            1993,
            "levels",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "epsilon-twin",
            "Nebula",
            "shooter",
            &["twin-stick-shooter", "score-chasing"],
            "gc",
            2001,
            "rounds",
            "medium",
            "good",
            "medium",
        ),
        synthetic_work(
            "alpha-tactics",
            "Command",
            "strategy",
            &["grid-tactics", "turn-based-strategy"],
            "snes",
            1994,
            "missions",
            "high",
            "good",
            "high",
        ),
        synthetic_work(
            "beta-tactics",
            "Command",
            "strategy",
            &["grid-tactics", "turn-based-rpg", "party-rpg"],
            "gba",
            2002,
            "missions",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "gamma-tactics",
            "Command",
            "strategy",
            &["grid-tactics", "turn-based-strategy"],
            "psx",
            1998,
            "campaign",
            "high",
            "good",
            "high",
        ),
        synthetic_work(
            "gamma-rts",
            "Command",
            "strategy",
            &["real-time-strategy", "management"],
            "ms-dos",
            1995,
            "campaign",
            "low",
            "conditional",
            "medium",
        ),
        synthetic_work(
            "delta-tower",
            "Command",
            "strategy",
            &["tower-defense", "management"],
            "gbc",
            2000,
            "levels",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "alpha-metroid",
            "Labyrinth",
            "platformer",
            &[
                "nonlinear-exploration",
                "exploration",
                "precision-platforming",
            ],
            "snes",
            1994,
            "campaign",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "beta-metroid",
            "Labyrinth",
            "platformer",
            &["nonlinear-exploration", "exploration"],
            "gba",
            2003,
            "campaign",
            "medium",
            "excellent",
            "high",
        ),
        synthetic_work(
            "gamma-platformer",
            "Labyrinth",
            "platformer",
            &["precision-platforming", "score-chasing"],
            "genesis",
            1992,
            "levels",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "alpha-survival",
            "Night",
            "survival-horror",
            &[
                "survival-horror",
                "survival-resource-management",
                "exploration",
            ],
            "psx",
            1999,
            "campaign",
            "low",
            "conditional",
            "high",
        ),
        synthetic_work(
            "beta-survival",
            "Night",
            "survival-horror",
            &["survival-resource-management", "management"],
            "gbc",
            2000,
            "missions",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "alpha-deck",
            "Cards",
            "card-game",
            &["deck-construction", "turn-based-rpg"],
            "psx",
            1999,
            "campaign",
            "high",
            "good",
            "high",
        ),
        synthetic_work(
            "beta-deck",
            "Cards",
            "card-game",
            &["deck-construction", "grid-tactics"],
            "ngpc",
            2000,
            "rounds",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "gamma-deck",
            "Cards",
            "card-game",
            &["deck-construction", "management"],
            "gbc",
            2001,
            "campaign",
            "high",
            "excellent",
            "medium",
        ),
        synthetic_work(
            "alpha-rpg",
            "Chronicle",
            "role-playing",
            &["turn-based-rpg", "party-rpg", "exploration"],
            "snes",
            1995,
            "campaign",
            "high",
            "good",
            "high",
        ),
        synthetic_work(
            "alpha-brawler",
            "Streets",
            "action",
            &["beat-em-up", "local-co-op"],
            "arcade",
            1991,
            "rounds",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "beta-brawler",
            "Streets",
            "action",
            &["beat-em-up", "co-op-campaign"],
            "genesis",
            1993,
            "levels",
            "medium",
            "good",
            "high",
        ),
        synthetic_work(
            "alpha-puzzle",
            "Blocks",
            "puzzle",
            &["puzzle", "score-chasing"],
            "gb",
            1989,
            "rounds",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "beta-puzzle",
            "Blocks",
            "puzzle",
            &["puzzle", "time-attack"],
            "psp",
            2005,
            "rounds",
            "high",
            "excellent",
            "high",
        ),
        synthetic_work(
            "delta-puzzle",
            "Blocks",
            "puzzle",
            &["puzzle"],
            "gbc",
            1999,
            "levels",
            "high",
            "excellent",
            "medium",
        ),
        synthetic_work(
            "alpha-racing",
            "Circuit",
            "racing",
            &["racing", "time-attack"],
            "arcade",
            1988,
            "rounds",
            "low",
            "conditional",
            "high",
        ),
        synthetic_work(
            "beta-racing",
            "Circuit",
            "racing",
            &["racing", "vehicle-combat"],
            "gc",
            2002,
            "rounds",
            "medium",
            "good",
            "high",
        ),
    ];
    let discovery_ids: BTreeSet<&str> = [
        "beta-shmup",
        "beta-tactics",
        "beta-metroid",
        "beta-survival",
        "beta-deck",
        "beta-puzzle",
        "beta-racing",
    ]
    .into_iter()
    .collect();
    let discovery_pool = works
        .iter()
        .filter(|work| discovery_ids.contains(work.id.as_str()))
        .map(|work| Discovery {
            work_id: work.id.clone(),
            reason: "Synthetic editorial coverage marker.".into(),
            language_note: None,
            absence_evidence: AbsenceEvidence::WorkLevelExclusionPassed,
        })
        .collect();
    let mut catalogue = Catalogue {
        schema_version: "1.0".into(),
        catalogue_revision: "synthetic-2026-01".into(),
        title: "Synthetic recommendation evaluation catalogue".into(),
        deterministic: true,
        license: License {
            spdx: "CC0-1.0".into(),
            url: "https://example.invalid/synthetic-license".into(),
            attribution: "No real persons, games, play histories or inventories.".into(),
        },
        scope: Scope {
            minimum_original_year: 1975,
            maximum_original_year: 2011,
            rule: "Synthetic retro-scoped works.".into(),
            recommendation_rule: "Only eligible synthetic games.".into(),
            ownership_rule: "Synthetic device entries prove nothing.".into(),
        },
        sources: BTreeMap::from([("synthetic-editorial".into(), source())]),
        platforms,
        taxonomy: taxonomy(),
        works,
        discovery_pool,
    };
    crate::validate::catalogue(&catalogue).expect("valid synthetic catalogue");
    // Keep source order explicit even if the fixture is edited later.
    catalogue.works.sort_by(|a, b| a.id.cmp(&b.id));
    catalogue
}

#[doc(hidden)]
pub fn synthetic_device(catalogue: &Catalogue) -> DeviceResolution {
    let entries = catalogue
        .works
        .iter()
        .enumerate()
        .map(|(index, work)| DeviceEntry {
            device_entry_id: format!("synthetic-{index:03}"),
            system: work.releases[0].platform.clone(),
            original_filename: format!("synthetic-{index:03}.zip"),
            relative_path: format!("synthetic/{index:03}.zip"),
            status: DeviceStatus::ResolvedCatalogue,
            canonical_work_id: Some(work.id.clone()),
            catalogue_work_id: Some(work.id.clone()),
            resolved_title: Some(work.title.clone()),
            release: Some(ReleaseEvidence {
                platform: work.releases[0].platform.clone(),
                year: Some(work.releases[0].year),
                source_ids: vec!["synthetic-editorial".into()],
                year_basis: "synthetic-explicit".into(),
            }),
            match_evidence: MatchEvidence {
                method: Some("synthetic-exact-id".into()),
                confidence: "high".into(),
                source_ids: vec!["synthetic-editorial".into()],
                reason: "Synthetic fixture join; not a real file.".into(),
            },
            variant: Variant {
                kind: VariantKind::Standard,
                regions: vec!["Synthetic".into()],
                languages: Vec::new(),
                translation_languages: Vec::new(),
                fan_translations: Vec::new(),
                modifications: Vec::new(),
                rom_flags: Vec::new(),
                revision: None,
                disc_number: None,
                included_work_ids: Vec::new(),
                parent_work_id: None,
                mame_romset: None,
                mame_cloneof: None,
            },
            recommendation_eligible: true,
            content_verified: false,
        })
        .collect();
    DeviceResolution {
        schema_version: "1.0".into(),
        catalogue_revision: catalogue.catalogue_revision.clone(),
        private: true,
        distribution: "Synthetic evaluation only; no personal files.".into(),
        source_device_sha256: None,
        limitations: vec!["Synthetic filename evidence only.".into()],
        summary: serde_json::json!({"synthetic": true}),
        entries,
        present_work_ids: catalogue.works.iter().map(|work| work.id.clone()).collect(),
        unresolved_entry_ids: Vec::new(),
    }
}

fn anchor(id: u64, minutes: u64, tags: &[&str]) -> TasteAnchor {
    TasteAnchor {
        id: format!("steam:{id}"),
        source: AnchorSource::Steam,
        label: format!("Synthetic Anchor {id}"),
        playtime_minutes: Some(minutes),
        preference_tags: tags.iter().map(|tag| (*tag).into()).collect(),
        enabled: true,
        global_median_minutes: None,
    }
}

fn profile(anchors: Vec<TasteAnchor>, s_tier: &str, a_tier: &str) -> UserState {
    let mut state = UserState {
        taste_anchors: anchors,
        ..UserState::default()
    };
    state.retro_tiers.insert(Tier::S, vec![s_tier.into()]);
    state.retro_tiers.insert(Tier::A, vec![a_tier.into()]);
    // Completed does not imply loved by itself: these works remain evidence
    // because their independent tier was explicit, while leaving the head.
    for id in [s_tier, a_tier] {
        state.work_states.insert(
            id.into(),
            WorkState {
                status: WorkStatus::Completed,
            },
        );
    }
    state
}

fn queries() -> Vec<QueryFixture> {
    vec![
        QueryFixture {
            name: "shmup-and-score",
            state: profile(
                vec![
                    anchor(900101, 900, &["shoot 'em up", "score attack"]),
                    anchor(900102, 240, &["bullet hell", "arcade"]),
                ],
                "alpha-shmup",
                "delta-run-gun",
            ),
            relevance: BTreeMap::from([
                ("beta-shmup", 3),
                ("gamma-shmup", 3),
                ("gamma-bullet", 3),
                ("epsilon-twin", 2),
                ("alpha-racing", 1),
                ("alpha-brawler", 1),
                ("gamma-platformer", 1),
            ]),
        },
        QueryFixture {
            name: "grid-and-deck",
            state: profile(
                vec![
                    anchor(
                        900201,
                        1200,
                        &["grid-based movement", "turn-based strategy"],
                    ),
                    anchor(900202, 600, &["deckbuilding", "turn-based"]),
                ],
                "alpha-tactics",
                "alpha-deck",
            ),
            relevance: BTreeMap::from([
                ("beta-tactics", 3),
                ("gamma-tactics", 3),
                ("beta-deck", 3),
                ("gamma-deck", 3),
                ("gamma-rts", 2),
                ("delta-tower", 2),
                ("alpha-rpg", 1),
            ]),
        },
        QueryFixture {
            name: "explore-and-survive",
            state: profile(
                vec![
                    anchor(900301, 800, &["metroidvania", "exploration"]),
                    anchor(900302, 200, &["survival horror", "resource management"]),
                ],
                "alpha-metroid",
                "alpha-survival",
            ),
            relevance: BTreeMap::from([
                ("beta-metroid", 3),
                ("gamma-platformer", 2),
                ("beta-survival", 2),
                ("alpha-rpg", 2),
                ("beta-deck", 1),
                ("alpha-puzzle", 1),
            ]),
        },
    ]
}

fn prepared_engine(state: &UserState) -> Result<Engine> {
    let mut engine = Engine::from_catalogue(synthetic_catalogue())?;
    engine.commit_device(synthetic_device(engine.catalogue()))?;
    engine.replace_state_json(&serde_json::to_string(state)?)?;
    Ok(engine)
}

fn dcg(relevance: &BTreeMap<&str, u32>, ids: &[String], limit: usize) -> f64 {
    ids.iter()
        .take(limit)
        .enumerate()
        .map(|(index, id)| {
            let gain = relevance.get(id.as_str()).copied().unwrap_or(0) as f64;
            (2.0_f64.powf(gain) - 1.0) / (index as f64 + 2.0).log2()
        })
        .sum()
}

fn ideal_ids(relevance: &BTreeMap<&str, u32>) -> Vec<String> {
    let mut ids: Vec<_> = relevance
        .iter()
        .filter(|(_, relevance)| **relevance > 0)
        .map(|(id, relevance)| ((*id).to_owned(), *relevance))
        .collect();
    ids.sort_by(|(left_id, left), (right_id, right)| {
        right.cmp(left).then_with(|| left_id.cmp(right_id))
    });
    ids.into_iter().map(|(id, _)| id).collect()
}

fn recall(relevance: &BTreeMap<&str, u32>, ids: &[String], limit: usize) -> f64 {
    let total = relevance.values().filter(|value| **value > 0).count();
    if total == 0 {
        return 0.0;
    }
    ids.iter()
        .take(limit)
        .filter(|id| relevance.get(id.as_str()).is_some_and(|value| *value > 0))
        .count() as f64
        / total as f64
}

fn round(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

fn evaluate_variant(
    name: &str,
    mode: ScoreMode,
    fixture: &[QueryFixture],
) -> Result<VariantEvaluation> {
    let mut ndcg = 0.0;
    let mut recall5 = 0.0;
    let mut recall10 = 0.0;
    let mut mrr = 0.0;
    let mut pair_correct = 0.0;
    let mut pair_total = 0.0;
    let mut similarity = 0.0;
    let mut genres = 0.0;
    let mut platforms = 0.0;
    let mut series = 0.0;
    let mut relevance_loss = 0.0;
    let mut coverage = 0.0;
    let mut explanation_coverage = 0.0;
    let mut contrast_distance = 0.0;
    let mut contrasts = 0.0;
    let mut query_results = Vec::new();

    for query in fixture {
        let engine = prepared_engine(&query.state)?;
        let request = RecommendationRequest {
            limit: 10,
            availability: vec![AvailabilityScope::OnDevice],
            include_contrast: true,
            ..RecommendationRequest::default()
        };
        let response = engine.recommend_with_mode(&request, mode)?;
        let ids: Vec<String> = response
            .main
            .iter()
            .map(|item| item.work.id.clone())
            .collect();
        let ideal = ideal_ids(&query.relevance);
        let ideal_dcg = dcg(&query.relevance, &ideal, 10);
        ndcg += if ideal_dcg > 0.0 {
            dcg(&query.relevance, &ids, 10) / ideal_dcg
        } else {
            0.0
        };
        recall5 += recall(&query.relevance, &ids, 5);
        recall10 += recall(&query.relevance, &ids, 10);
        mrr += ids
            .iter()
            .position(|id| query.relevance.get(id.as_str()).is_some_and(|rel| *rel > 0))
            .map(|index| 1.0 / (index as f64 + 1.0))
            .unwrap_or(0.0);
        let positions: BTreeMap<&str, usize> = ids
            .iter()
            .enumerate()
            .map(|(index, id)| (id.as_str(), index))
            .collect();
        let relevant: Vec<_> = query
            .relevance
            .iter()
            .filter(|(_, relevance)| **relevance > 0)
            .collect();
        for (left_index, (left_id, left_relevance)) in relevant.iter().enumerate() {
            for (right_id, right_relevance) in relevant.iter().skip(left_index + 1) {
                if left_relevance == right_relevance {
                    continue;
                }
                let (higher, lower) = if left_relevance > right_relevance {
                    (left_id, right_id)
                } else {
                    (right_id, left_id)
                };
                pair_total += 1.0;
                pair_correct += match (positions.get(**higher), positions.get(**lower)) {
                    (Some(high), Some(low)) if high < low => 1.0,
                    (Some(_), None) => 1.0,
                    (None, None) => 0.5,
                    (Some(_), Some(_)) | (None, Some(_)) => 0.0,
                };
            }
        }
        let prepared = PreparedCatalogue::new(synthetic_catalogue())?;
        let mut pair_count = 0;
        let mut pair_similarity = 0.0;
        let mut genre_set = BTreeSet::new();
        let mut platform_set = BTreeSet::new();
        let mut series_set = BTreeSet::new();
        for (left_index, left) in response.main.iter().enumerate() {
            let left_index_in_catalogue = prepared.work_index(&left.work.id).expect("fixture work");
            genre_set.extend(left.work.genres.iter().cloned());
            platform_set.extend(
                left.work
                    .releases
                    .iter()
                    .map(|release| release.platform.clone()),
            );
            if let Some(value) = &left.work.series {
                series_set.insert(value.clone());
            }
            for right in response.main.iter().skip(left_index + 1) {
                let right_index = prepared.work_index(&right.work.id).expect("fixture work");
                pair_similarity += cosine(
                    &prepared.features[left_index_in_catalogue],
                    &prepared.features[right_index],
                );
                pair_count += 1;
            }
        }
        similarity += if pair_count > 0 {
            pair_similarity / pair_count as f64
        } else {
            0.0
        };
        genres += genre_set.len() as f64;
        platforms += platform_set.len() as f64;
        series += series_set.len() as f64;
        let actual_relevance: f64 = ids
            .iter()
            .map(|id| query.relevance.get(id.as_str()).copied().unwrap_or(0) as f64)
            .sum();
        let ideal_relevance: f64 = ideal
            .iter()
            .take(10)
            .filter_map(|id| query.relevance.get(id.as_str()))
            .map(|value| *value as f64)
            .sum();
        relevance_loss += if ideal_relevance > 0.0 {
            1.0 - actual_relevance / ideal_relevance
        } else {
            0.0
        };
        coverage += ids.len() as f64 / response.eligible_candidates.clamp(1, 10) as f64;
        explanation_coverage += response
            .main
            .iter()
            .filter(|item| {
                !item.explanation.availability.evidence.is_empty()
                    && item.explanation.score.match_index.is_finite()
                    && !item.explanation.caveats.is_empty()
                    && item.explanation.algorithm_version == ALGORITHM_VERSION
                    && item.explanation.catalogue_revision == engine.catalogue().catalogue_revision
                    && item
                        .explanation
                        .score
                        .nearest_steam_similarity
                        .is_none_or(|_| !item.explanation.anchors.is_empty())
            })
            .count() as f64
            / response.main.len().max(1) as f64;
        if let Some(contrast) = &response.contrast {
            contrasts += 1.0;
            contrast_distance += contrast.contrast_distance;
        }
        query_results.push(QueryEvaluation {
            profile: query.name.into(),
            main_work_ids: ids,
            contrast_work_id: response
                .contrast
                .as_ref()
                .map(|item| item.recommendation.work.id.clone()),
            contrast_distance: response
                .contrast
                .as_ref()
                .map(|item| item.contrast_distance),
        });
    }
    let n = fixture.len() as f64;
    Ok(VariantEvaluation {
        variant: name.into(),
        metrics: EvaluationMetrics {
            ndcg_at_10: round(ndcg / n),
            recall_at_5: round(recall5 / n),
            recall_at_10: round(recall10 / n),
            mrr: round(mrr / n),
            pairwise_relevance_accuracy: round(if pair_total > 0.0 {
                pair_correct / pair_total
            } else {
                0.0
            }),
            intra_list_similarity: round(similarity / n),
            distinct_genres_at_10: round(genres / n),
            distinct_platforms_at_10: round(platforms / n),
            distinct_series_at_10: round(series / n),
            relevance_loss: round(relevance_loss / n),
            recommendation_coverage: round(coverage / n),
            explanation_coverage: round(explanation_coverage / n),
            contrast_distance: round(if contrasts > 0.0 {
                contrast_distance / contrasts
            } else {
                0.0
            }),
            contrast_coverage: round(contrasts / n),
        },
        queries: query_results,
    })
}

fn metric_definitions() -> BTreeMap<String, String> {
    [
        ("ndcg_at_10", "Mean graded nDCG over three synthetic profiles."),
        ("recall_at_5", "Mean fraction of profile-relevant works returned in the first five."),
        ("recall_at_10", "Mean fraction of profile-relevant works returned in the first ten."),
        ("mrr", "Mean reciprocal rank of the first relevant result."),
        ("pairwise_relevance_accuracy", "Relevant-only pairs ordered by relevance; two unranked items count as a half-correct tie."),
        ("intra_list_similarity", "Mean pairwise curated-mechanic cosine inside each top ten; lower is more diverse, not necessarily better relevance."),
        ("distinct_genres_at_10", "Mean count of distinct genres in each top ten."),
        ("distinct_platforms_at_10", "Mean count of distinct release platforms in each top ten."),
        ("distinct_series_at_10", "Mean count of distinct series in each top ten."),
        ("relevance_loss", "One minus unweighted top-ten relevance divided by ideal top-ten relevance."),
        ("recommendation_coverage", "Mean returned count divided by min(10, eligible candidates)."),
        ("explanation_coverage", "Fraction of results with availability, finite score, versions, caveats and any expected nearest-anchor evidence."),
        ("contrast_distance", "Mean one-minus-mechanic-cosine for supplied contrasts; zero when no contrast exists."),
        ("contrast_coverage", "Fraction of queries with an eligible non-main contrast."),
    ]
    .into_iter()
    .map(|(key, value)| (key.into(), value.into()))
    .collect()
}

pub fn evaluate() -> Result<EvaluationReport> {
    let fixture = queries();
    let variants = vec![
        ("full", ScoreMode::Full),
        ("editorial_quality", ScoreMode::Editorial),
        ("seeded_random", ScoreMode::SeededRandom(SEEDED_RANDOM_SEED)),
        ("unweighted_feature_cosine", ScoreMode::FeatureCosine),
        ("steam_only", ScoreMode::SteamOnly),
        ("tier_only", ScoreMode::TierOnly),
        ("no_nearest", ScoreMode::NoNearest),
        ("no_mmr", ScoreMode::NoMmr),
    ];
    Ok(EvaluationReport {
        fixture_version: EVALUATION_FIXTURE_VERSION.into(),
        algorithm_version: ALGORITHM_VERSION.into(),
        fixture_notice: "Entirely synthetic and permission-free. Numeric anchor IDs are fictional, app counts and personal history are not measured.".into(),
        profiles: fixture.len(),
        candidate_works: synthetic_catalogue().works.len(),
        seeded_random_seed: SEEDED_RANDOM_SEED,
        metric_definitions: metric_definitions(),
        variants: variants
            .into_iter()
            .map(|(name, mode)| evaluate_variant(name, mode, &fixture))
            .collect::<Result<_>>()?,
    })
}

pub fn parity_fixture() -> Result<ParityFixture> {
    let query = &queries()[0];
    let engine = prepared_engine(&query.state)?;
    let request = RecommendationRequest {
        limit: 10,
        availability: vec![AvailabilityScope::OnDevice],
        include_contrast: true,
        ..RecommendationRequest::default()
    };
    let expected = engine.recommend(&request)?;
    Ok(ParityFixture {
        fixture_version: EVALUATION_FIXTURE_VERSION.into(),
        catalogue: synthetic_catalogue(),
        state: query.state.clone(),
        request,
        expected,
    })
}

pub fn stable_json<T: Serialize>(value: &T) -> Result<String> {
    let mut output = serde_json::to_string_pretty(value)?;
    output.push('\n');
    Ok(output)
}

pub fn markdown(report: &EvaluationReport) -> String {
    let mut output = String::from(
        "# Evaluation\n\n## Reproducible synthetic fixture\n\n\
This report is generated from **27 entirely synthetic works and three fictional profiles**. \
No personal Steam counts, device paths, exact library totals, community scores or user ratings are used. \
The `steam:*` identifiers in the fixture are invented labels for synthetic evidence, not real app records.\n\n\
Run from the repository root:\n\n```sh\nsource ~/.cargo/env\ncargo run --example evaluation -- --check\n```\n\n\
Regenerate after an intentional algorithm or fixture change:\n\n```sh\ncargo run --example evaluation -- --write\n```\n\n\
The same command also checks/writes `tests/fixtures/native-wasm-parity.json`. \
The fixture is shared by native tests and the WASM adapter, which delegates to the same core.\n\n\
## Metric results\n\n\
All values are deterministic heuristic evaluation metrics, not probabilities. Higher is better except \
`relevance_loss` and `intra_list_similarity`; similarity is a diversity diagnostic and should not be \
optimized at the expense of relevance. Contrast distance is reported only for supplied contrasts.\n\n\
| Variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise | ILS | Genres@10 | Platforms@10 | Series@10 | Relevance loss | Coverage | Explanation | Contrast distance | Contrast coverage |\n\
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for variant in &report.variants {
        let m = &variant.metrics;
        output.push_str(&format!(
            "| {} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.2} | {:.2} | {:.2} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} |\n",
            variant.variant,
            m.ndcg_at_10,
            m.recall_at_5,
            m.recall_at_10,
            m.mrr,
            m.pairwise_relevance_accuracy,
            m.intra_list_similarity,
            m.distinct_genres_at_10,
            m.distinct_platforms_at_10,
            m.distinct_series_at_10,
            m.relevance_loss,
            m.recommendation_coverage,
            m.explanation_coverage,
            m.contrast_distance,
            m.contrast_coverage,
        ));
    }
    output.push_str("\n## Definitions\n\n");
    for (name, definition) in &report.metric_definitions {
        output.push_str(&format!("- **{name}**: {definition}\n"));
    }
    output.push_str(&format!(
        "\n## Configuration\n\n- Fixture: `{}`\n- Algorithm: `{}`\n- Profiles: {}\n- Candidate works: {}\n- Seeded-random seed: `{}`\n- Head size: 10\n- Availability: synthetic `on_device`\n\n\
The full report, including every ranked list and contrast, is in [`evaluation/results.json`](evaluation/results.json). \
Baselines intentionally reuse eligibility and explanation plumbing so comparisons do not include completed or \
unknown-feature works. `no_nearest` removes the nearest-anchor term; `no_mmr` leaves score ordering untouched. \
Editorial, random and unweighted-cosine baselines do not use MMR.\n",
        report.fixture_version,
        report.algorithm_version,
        report.profiles,
        report.candidate_works,
        report.seeded_random_seed,
    ));
    output
}
