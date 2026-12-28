//! Deterministic synthetic and public-content release evaluation.
//! No private Steam export, local override, browser storage, or real playtime is read.

use crate::general::{self, EvaluationVariant as GeneralVariant};
use crate::hybrid;
use crate::model::{Filters, Game, Preferences, Recommendation, Tier, TierSnapshot};
use crate::semantic::SemanticMap;
use crate::{GENERAL_ALGORITHM_VERSION, ROGUELITE_ALGORITHM_VERSION, legacy_v5, recommender};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const FIXTURE_VERSION: &str = "roguelite-synthetic-evaluation-2.0";
const HEAD: usize = 10;

#[derive(Clone, Copy)]
enum EngineKind {
    Tier,
    V5,
    General,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Rich,
    Small,
    Noisy,
    Cold,
}

#[derive(Clone)]
struct Query {
    name: &'static str,
    anchors: Vec<&'static str>,
    relevant: Vec<(&'static str, u8)>,
    mode: Mode,
    mood: &'static str,
    measure_relevance: bool,
}

#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    fixture: &'static str,
    synthetic_works: usize,
    profiles: usize,
    ranking_profiles: usize,
    algorithms: BTreeMap<&'static str, &'static str>,
    engines: BTreeMap<&'static str, EngineReport>,
    semantic_proxy: SemanticProxyReport,
    checks: BTreeMap<&'static str, bool>,
}

#[derive(Serialize)]
struct EngineReport {
    variants: BTreeMap<String, VariantReport>,
}

#[derive(Serialize)]
struct VariantReport {
    metrics: Metrics,
    queries: Vec<QueryReport>,
}

#[derive(Serialize)]
struct QueryReport {
    profile: &'static str,
    ranked_ids: Vec<String>,
    contrast_id: Option<String>,
}

#[derive(Serialize, Default)]
struct Metrics {
    ndcg_at_10: f64,
    recall_at_5: f64,
    recall_at_10: f64,
    mrr: f64,
    intra_list_similarity: f64,
    catalogue_coverage: f64,
    recommendation_coverage: f64,
    calibration_error: f64,
    explanation_coverage: f64,
    anchor_explanation_coverage: f64,
    contrast_distance: f64,
    contrast_coverage: f64,
    bridge_coverage: f64,
    top4_mechanic_diversity: f64,
    two_hop_explanation_coverage: f64,
    semantic_explanation_coverage: f64,
}

#[derive(Default)]
struct Totals {
    metrics: Metrics,
    ranking_count: usize,
    contrast_distances: usize,
    bridge_count: usize,
    calibration_count: usize,
}

#[derive(Serialize)]
struct SemanticProxyReport {
    scope: &'static str,
    curated_pairs: usize,
    raw: SemanticProxyMetrics,
    mean_centred: SemanticProxyMetrics,
    quantization_mean_absolute_dimension_error: f64,
    quantization_max_mean_absolute_dimension_error: f64,
}

#[derive(Serialize)]
struct SemanticProxyMetrics {
    recall_at_5: f64,
    mrr_at_5: f64,
}

fn synthetic_games() -> Vec<Game> {
    serde_json::from_str(include_str!("../data/synthetic-catalogue.json"))
        .expect("synthetic catalogue must be valid")
}

fn synthetic_semantics() -> &'static SemanticMap {
    static MAP: OnceLock<SemanticMap> = OnceLock::new();
    MAP.get_or_init(|| {
        SemanticMap::from_json(
            include_str!("../data/evaluation-semantic-embeddings.json"),
            include_str!("../evaluation/synthetic-semantic-neighbours.json"),
        )
        .expect("synthetic semantic assets must be valid")
    })
}

fn query(name: &'static str, categories: &[&'static str], mode: Mode, mood: &'static str) -> Query {
    Query {
        name,
        anchors: categories
            .iter()
            .map(|category| match *category {
                "deck" => "synthetic-deck-a",
                "bullet" => "synthetic-bullet-a",
                "action" => "synthetic-action-a",
                "tactics" => "synthetic-tactics-a",
                "platform" => "synthetic-platform-a",
                "story" => "synthetic-story-a",
                _ => panic!("unknown anchor category"),
            })
            .collect(),
        relevant: {
            let mut targets = BTreeMap::new();
            for category in categories {
                let (primary, secondary) = match *category {
                    "deck" => ("synthetic-deck-c", "synthetic-tactics-c"),
                    "bullet" => ("synthetic-bullet-c", "synthetic-action-c"),
                    "action" => ("synthetic-action-c", "synthetic-bullet-c"),
                    "tactics" => ("synthetic-tactics-c", "synthetic-deck-c"),
                    "platform" => ("synthetic-platform-c", "synthetic-action-c"),
                    "story" => ("synthetic-story-c", "synthetic-tactics-c"),
                    _ => panic!("unknown target category"),
                };
                targets.insert(primary, 3);
                targets
                    .entry(secondary)
                    .and_modify(|gain| *gain = (*gain).max(2))
                    .or_insert(2);
            }
            targets.into_iter().collect()
        },
        mode,
        mood,
        measure_relevance: true,
    }
}

fn queries() -> Vec<Query> {
    let mut result = vec![
        query("deckbuilder", &["deck"], Mode::Rich, "all"),
        query("bullet-heaven", &["bullet"], Mode::Rich, "all"),
        query("action-roguelite", &["action"], Mode::Rich, "all"),
        query("tactics", &["tactics"], Mode::Rich, "all"),
        query("platforming", &["platform"], Mode::Rich, "all"),
        query("fast-sessions", &["deck", "action"], Mode::Rich, "quick"),
        query("slow-sessions", &["tactics", "story"], Mode::Rich, "all"),
        query("rich-mixed", &["deck", "bullet"], Mode::Rich, "all"),
        query("sparse-new", &["deck"], Mode::Rich, "all"),
        query("noisy-playtime", &["action"], Mode::Noisy, "all"),
        query("small-library", &["deck"], Mode::Small, "all"),
        query("popularity-isolation", &["deck"], Mode::Rich, "all"),
    ];
    // Exactly one explicit anchor for the sparse profile.
    result[8].anchors.truncate(1);
    result.push(Query {
        name: "cold-start",
        anchors: Vec::new(),
        relevant: Vec::new(),
        mode: Mode::Cold,
        mood: "all",
        measure_relevance: false,
    });
    result
}

fn preferences(query: &Query) -> Preferences {
    let mut preferences = Preferences {
        shortlist: BTreeSet::new(),
        dismissed: BTreeSet::from(["synthetic-puzzle-e".to_owned()]),
        completed: BTreeSet::from(["synthetic-story-e".to_owned()]),
    };
    if let Some((id, _)) = query.relevant.last() {
        preferences.shortlist.insert((*id).to_owned());
    }
    preferences
}

fn query_games(query: &Query) -> Vec<Game> {
    let mut games = synthetic_games();
    if query.mode == Mode::Small {
        games.retain(|game| {
            [
                "synthetic-deck",
                "synthetic-action",
                "synthetic-puzzle",
                "synthetic-story",
            ]
            .iter()
            .any(|prefix| game.id.starts_with(prefix))
        });
    }
    for game in &mut games {
        if query.mode == Mode::Cold {
            game.mins = 0;
        }
        if let Some(position) = query.anchors.iter().position(|id| game.id == *id) {
            game.mins = if position == 0 { 1_200 } else { 1_500 };
        }
    }
    if query.mode == Mode::Noisy {
        for game in &mut games {
            if game.id == query.anchors[0] {
                game.mins = 1;
            } else if query.anchors.get(1) == Some(&game.id.as_str()) {
                game.mins = 480_000;
            }
        }
    }
    games
}

fn query_tiers(query: &Query) -> TierSnapshot {
    let tier = |name: &str, games: &[&str]| Tier {
        name: name.to_owned(),
        color: "#ff8389".to_owned(),
        games: games.iter().map(|id| (*id).to_owned()).collect(),
    };
    TierSnapshot {
        version: 1,
        tiers: vec![
            tier("S", &query.anchors),
            tier("A", &[]),
            tier("B", &[]),
            tier("C", &[]),
            tier("D", &[]),
            tier("F", &[]),
        ],
    }
}

fn query_filters(query: &Query) -> Filters {
    Filters {
        mood: query.mood.to_owned(),
        ..Filters::default()
    }
}

fn stable_hash(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn seeded_random(query: &Query, mut recommendations: Vec<Recommendation>) -> Vec<Recommendation> {
    recommendations.sort_by(|left, right| {
        stable_hash(&format!("{}:{}", query.name, left.game.id))
            .cmp(&stable_hash(&format!("{}:{}", query.name, right.game.id)))
            .then_with(|| left.game.id.cmp(&right.game.id))
    });
    recommendations
}

fn popularity(mut recommendations: Vec<Recommendation>) -> Vec<Recommendation> {
    recommendations.sort_by(|left, right| {
        right
            .game
            .reviews
            .cmp(&left.game.reviews)
            .then_with(|| left.game.id.cmp(&right.game.id))
    });
    recommendations
}

fn bayesian_quality(
    games: &[Game],
    mut recommendations: Vec<Recommendation>,
) -> Vec<Recommendation> {
    let quality = hybrid::qualities(games);
    let by_id = games
        .iter()
        .zip(quality)
        .map(|(game, quality)| (game.id.as_str(), quality))
        .collect::<BTreeMap<_, _>>();
    recommendations.sort_by(|left, right| {
        by_id[left.game.id.as_str()]
            .total_cmp(&by_id[right.game.id.as_str()])
            .then_with(|| left.game.id.cmp(&right.game.id))
    });
    recommendations
}

fn tier_variant(
    query: &Query,
    variant: &str,
) -> (
    Vec<Game>,
    Preferences,
    Vec<Recommendation>,
    Option<Recommendation>,
) {
    let games = query_games(query);
    let preferences = preferences(query);
    let filters = query_filters(query);
    let tiers = query_tiers(query);
    let evaluated_variant = match variant {
        "full" => hybrid::EvaluationVariant::Full,
        "general_informed" => hybrid::EvaluationVariant::GeneralInformed,
        "no_semantic" => hybrid::EvaluationVariant::NoSemantic,
        "no_graph" => hybrid::EvaluationVariant::NoGraph,
        "no_rerank" => hybrid::EvaluationVariant::NoRerank,
        "no_constraints" => hybrid::EvaluationVariant::NoConstraints,
        "no_playtime" => hybrid::EvaluationVariant::NoPlaytime,
        "no_idf" => hybrid::EvaluationVariant::NoIdf,
        "familiar" => hybrid::EvaluationVariant::Familiar,
        "surprising" => hybrid::EvaluationVariant::Surprising,
        "no_bridge_contrast" => hybrid::EvaluationVariant::NoBridgeContrast,
        "quality" | "popularity" | "seeded_random" | "no_tiers" => hybrid::EvaluationVariant::Full,
        _ => panic!("unknown roguelite evaluation variant"),
    };
    let effective_tiers = if variant == "no_tiers" {
        TierSnapshot {
            version: 1,
            tiers: Vec::new(),
        }
    } else {
        tiers.clone()
    };
    let full = hybrid::recommend_for_evaluation(
        &games,
        &preferences,
        &filters,
        &effective_tiers,
        synthetic_semantics(),
        evaluated_variant,
    );
    let results = match variant {
        "quality" => bayesian_quality(&games, full),
        "popularity" => popularity(full),
        "seeded_random" => seeded_random(query, full),
        _ => full,
    };
    let contrast = match variant {
        "quality" | "popularity" | "seeded_random" => None,
        _ => hybrid::contrast_for_evaluation(
            &games,
            &preferences,
            &filters,
            &effective_tiers,
            synthetic_semantics(),
            evaluated_variant,
        ),
    };
    (games, preferences, results, contrast)
}

fn v5_variant(
    query: &Query,
    variant: &str,
) -> (
    Vec<Game>,
    Preferences,
    Vec<Recommendation>,
    Option<Recommendation>,
) {
    let games = query_games(query);
    let preferences = preferences(query);
    let filters = query_filters(query);
    let tiers = query_tiers(query);
    let full = legacy_v5::recommend(&games, &preferences, &filters, &tiers);
    let results = match variant {
        "full" => full,
        "quality" => legacy_v5::filter_library(
            full,
            &preferences,
            &Filters {
                sort: "rating".to_owned(),
                ..filters.clone()
            },
        ),
        "popularity" => popularity(full),
        "seeded_random" => seeded_random(query, full),
        _ => panic!("unknown v5 evaluation variant"),
    };
    let contrast = (variant == "full")
        .then(|| legacy_v5::contrast(&games, &preferences, &filters, &tiers))
        .flatten();
    (games, preferences, results, contrast)
}

fn general_variant(
    query: &Query,
    variant: &str,
) -> (
    Vec<Game>,
    Preferences,
    Vec<Recommendation>,
    Option<Recommendation>,
) {
    let games = query_games(query);
    let preferences = preferences(query);
    let filters = query_filters(query);
    let results = match variant {
        "full" => {
            general::recommend_for_evaluation(&games, &preferences, &filters, GeneralVariant::Full)
        }
        "no_nearest" => general::recommend_for_evaluation(
            &games,
            &preferences,
            &filters,
            GeneralVariant::NoNearest,
        ),
        "no_mmr" => {
            general::recommend_for_evaluation(&games, &preferences, &filters, GeneralVariant::NoMmr)
        }
        "quality" => general::recommend(
            &games,
            &preferences,
            &Filters {
                sort: "rating".to_owned(),
                ..filters
            },
        ),
        "popularity" => popularity(general::recommend(&games, &preferences, &filters)),
        "seeded_random" => seeded_random(query, general::recommend(&games, &preferences, &filters)),
        _ => panic!("unknown general evaluation variant"),
    };
    (games, preferences, results, None)
}

fn relevance(query: &Query) -> BTreeMap<&str, u8> {
    query.relevant.iter().copied().collect()
}

fn dcg(query: &Query, results: &[Recommendation], head: usize) -> f64 {
    let relevance = relevance(query);
    results
        .iter()
        .take(head)
        .enumerate()
        .map(|(rank, entry)| {
            let gain = f64::from(relevance.get(entry.game.id.as_str()).copied().unwrap_or(0));
            gain / (rank as f64 + 2.0).log2()
        })
        .sum()
}

fn ideal_dcg(query: &Query, head: usize) -> f64 {
    let mut gains = query
        .relevant
        .iter()
        .map(|(_, gain)| *gain)
        .collect::<Vec<_>>();
    gains.sort_unstable_by_key(|gain| std::cmp::Reverse(*gain));
    gains
        .into_iter()
        .take(head)
        .enumerate()
        .map(|(rank, gain)| f64::from(gain) / (rank as f64 + 2.0).log2())
        .sum()
}

fn feature_set(kind: EngineKind, game: &Game) -> BTreeSet<String> {
    match kind {
        EngineKind::Tier => recommender::traits(game)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        EngineKind::V5 => legacy_v5::traits(game)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        EngineKind::General => game
            .tags
            .iter()
            .map(|tag| tag.trim().to_lowercase())
            .filter(|tag| !tag.is_empty())
            .collect(),
    }
}

fn jaccard(left: &BTreeSet<String>, right: &BTreeSet<String>) -> f64 {
    let union = left.union(right).count();
    if union == 0 {
        0.0
    } else {
        left.intersection(right).count() as f64 / union as f64
    }
}

fn pairwise_similarity(kind: EngineKind, results: &[Recommendation]) -> f64 {
    let vectors = results
        .iter()
        .take(HEAD)
        .map(|entry| feature_set(kind, &entry.game))
        .collect::<Vec<_>>();
    let mut total = 0.0;
    let mut pairs = 0;
    for left in 0..vectors.len() {
        for right in left + 1..vectors.len() {
            total += jaccard(&vectors[left], &vectors[right]);
            pairs += 1;
        }
    }
    if pairs == 0 {
        0.0
    } else {
        total / pairs as f64
    }
}

fn primary_feature(features: &BTreeSet<String>) -> &'static str {
    [
        "deckbuilder",
        "bullet",
        "platformer",
        "shooter",
        "tactical",
        "action",
        "puzzle",
        "story rich",
    ]
    .into_iter()
    .find(|feature| features.contains(*feature))
    .unwrap_or("other")
}

fn contrast_distance(
    kind: EngineKind,
    query: &Query,
    contrast: Option<&Recommendation>,
) -> Option<(f64, bool)> {
    let contrast = contrast?;
    let games = query_games(query);
    let anchors = query
        .anchors
        .iter()
        .filter_map(|id| games.iter().find(|game| game.id == *id))
        .collect::<Vec<_>>();
    if anchors.is_empty() {
        return None;
    }
    let candidate = feature_set(kind, &contrast.game);
    let closest = anchors
        .iter()
        .map(|anchor| jaccard(&candidate, &feature_set(kind, anchor)))
        .fold(0.0, f64::max);
    let bridged = anchors.iter().any(|anchor| {
        let anchor_features = feature_set(kind, anchor);
        let meaningful_shared = candidate
            .intersection(&anchor_features)
            .any(|feature| recommender::feature_weight(feature) >= 0.40);
        let meaningful_difference = primary_feature(&candidate)
            != primary_feature(&anchor_features)
            || candidate
                .difference(&anchor_features)
                .any(|feature| recommender::feature_weight(feature) >= 0.40);
        meaningful_shared && meaningful_difference && (0.10..=0.80).contains(&closest)
    });
    Some((1.0 - closest, bridged))
}

fn calibration_error(kind: EngineKind, query: &Query, results: &[Recommendation]) -> Option<f64> {
    if query.anchors.is_empty() {
        return None;
    }
    let games = query_games(query);
    let anchors = query
        .anchors
        .iter()
        .filter_map(|id| games.iter().find(|game| game.id == *id))
        .collect::<Vec<_>>();
    let mut distribution = BTreeMap::<String, f64>::new();
    for anchor in &anchors {
        for feature in feature_set(kind, anchor) {
            *distribution.entry(feature).or_default() += 1.0 / anchors.len() as f64;
        }
    }
    let total = distribution.values().sum::<f64>();
    if total <= 0.0 {
        return None;
    }
    for value in distribution.values_mut() {
        *value /= total;
    }
    let head = results.iter().take(HEAD).collect::<Vec<_>>();
    if head.is_empty() {
        return Some(1.0);
    }
    let mut recommended = BTreeMap::<String, f64>::new();
    for entry in &head {
        for feature in feature_set(kind, &entry.game) {
            *recommended.entry(feature).or_default() += 1.0 / head.len() as f64;
        }
    }
    let total = recommended.values().sum::<f64>();
    if total <= 0.0 {
        return Some(1.0);
    }
    for value in recommended.values_mut() {
        *value /= total;
    }
    let features = distribution
        .keys()
        .chain(recommended.keys())
        .collect::<BTreeSet<_>>();
    Some(
        0.5 * features
            .into_iter()
            .map(|feature| {
                (distribution.get(feature).copied().unwrap_or(0.0)
                    - recommended.get(feature).copied().unwrap_or(0.0))
                .abs()
            })
            .sum::<f64>(),
    )
}

fn top4_mechanic_diversity(kind: EngineKind, results: &[Recommendation]) -> f64 {
    let head = results.iter().take(4).collect::<Vec<_>>();
    if head.is_empty() {
        return 0.0;
    }
    let primaries = head
        .iter()
        .map(|entry| primary_feature(&feature_set(kind, &entry.game)))
        .collect::<BTreeSet<_>>();
    primaries.len() as f64 / head.len().min(4) as f64
}

fn round_six(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

fn measure(
    kind: EngineKind,
    query: &Query,
    games: &[Game],
    preferences: &Preferences,
    results: &[Recommendation],
    contrast: Option<&Recommendation>,
) -> (QueryReport, Totals) {
    let relevant = relevance(query);
    let relevant_count = relevant.values().filter(|gain| **gain > 0).count();
    let recall = |head: usize| {
        if relevant_count == 0 {
            return 0.0;
        }
        let found = results
            .iter()
            .take(head)
            .filter(|entry| relevant.contains_key(entry.game.id.as_str()))
            .count();
        found as f64 / relevant_count as f64
    };
    let first = results
        .iter()
        .position(|entry| relevant.contains_key(entry.game.id.as_str()));
    let eligible = games
        .iter()
        .filter(|game| {
            game.hours() < query_filters(query).cap
                && !preferences.completed.contains(&game.id)
                && !preferences.dismissed.contains(&game.id)
                && (query.mood == "all"
                    || (query.mood == "quick"
                        && (game.tags.iter().any(|tag| tag == "short")
                            || game.why.contains("short dungeon"))))
        })
        .count();
    let explanation = results
        .iter()
        .filter(|entry| !entry.reason.trim().is_empty() && entry.raw_score.is_finite())
        .count();
    let anchored = results
        .iter()
        .filter(|entry| !entry.anchor_ids.is_empty())
        .count();
    let two_hop = results
        .iter()
        .filter(|entry| {
            entry
                .evidence
                .as_ref()
                .and_then(|evidence| evidence.path.as_deref())
                .is_some_and(|path| path.starts_with("Two-hop"))
        })
        .count();
    let semantic = results
        .iter()
        .filter(|entry| {
            entry
                .evidence
                .as_ref()
                .and_then(|evidence| evidence.path.as_deref())
                .is_some_and(|path| path.contains("semantic"))
        })
        .count();
    let count = results.len().max(1) as f64;
    let distance = contrast_distance(kind, query, contrast);
    let calibration = calibration_error(kind, query, results);
    let metrics = Metrics {
        ndcg_at_10: if query.measure_relevance && ideal_dcg(query, HEAD) > 0.0 {
            dcg(query, results, HEAD) / ideal_dcg(query, HEAD)
        } else {
            0.0
        },
        recall_at_5: recall(5),
        recall_at_10: recall(HEAD),
        mrr: first.map_or(0.0, |position| 1.0 / (position + 1) as f64),
        intra_list_similarity: pairwise_similarity(kind, results),
        catalogue_coverage: 0.0,
        recommendation_coverage: if eligible == 0 {
            0.0
        } else {
            results.len() as f64 / eligible as f64
        },
        calibration_error: calibration.unwrap_or(0.0),
        explanation_coverage: explanation as f64 / count,
        anchor_explanation_coverage: anchored as f64 / count,
        contrast_distance: distance.map_or(0.0, |(distance, _)| distance),
        contrast_coverage: if contrast.is_some() { 1.0 } else { 0.0 },
        bridge_coverage: if distance.is_some_and(|(_, bridge)| bridge) {
            1.0
        } else {
            0.0
        },
        top4_mechanic_diversity: top4_mechanic_diversity(kind, results),
        two_hop_explanation_coverage: two_hop as f64 / count,
        semantic_explanation_coverage: semantic as f64 / count,
    };
    (
        QueryReport {
            profile: query.name,
            ranked_ids: results.iter().map(|entry| entry.game.id.clone()).collect(),
            contrast_id: contrast.map(|entry| entry.game.id.clone()),
        },
        Totals {
            metrics,
            ranking_count: usize::from(query.measure_relevance),
            contrast_distances: usize::from(distance.is_some()),
            bridge_count: usize::from(distance.is_some()),
            calibration_count: usize::from(calibration.is_some()),
        },
    )
}

fn add(total: &mut Metrics, value: &Metrics) {
    total.ndcg_at_10 += value.ndcg_at_10;
    total.recall_at_5 += value.recall_at_5;
    total.recall_at_10 += value.recall_at_10;
    total.mrr += value.mrr;
    total.intra_list_similarity += value.intra_list_similarity;
    total.recommendation_coverage += value.recommendation_coverage;
    total.calibration_error += value.calibration_error;
    total.explanation_coverage += value.explanation_coverage;
    total.anchor_explanation_coverage += value.anchor_explanation_coverage;
    total.contrast_distance += value.contrast_distance;
    total.contrast_coverage += value.contrast_coverage;
    total.bridge_coverage += value.bridge_coverage;
    total.top4_mechanic_diversity += value.top4_mechanic_diversity;
    total.two_hop_explanation_coverage += value.two_hop_explanation_coverage;
    total.semantic_explanation_coverage += value.semantic_explanation_coverage;
}

fn average(
    mut total: Metrics,
    count: usize,
    totals: &Totals,
    reports: &[QueryReport],
    catalogue_size: usize,
) -> Metrics {
    let n = count as f64;
    let ranking = totals.ranking_count.max(1) as f64;
    total.ndcg_at_10 = round_six(total.ndcg_at_10 / ranking);
    total.recall_at_5 = round_six(total.recall_at_5 / ranking);
    total.recall_at_10 = round_six(total.recall_at_10 / ranking);
    total.mrr = round_six(total.mrr / ranking);
    total.intra_list_similarity = round_six(total.intra_list_similarity / n);
    total.recommendation_coverage = round_six(total.recommendation_coverage / n);
    total.calibration_error = if totals.calibration_count == 0 {
        0.0
    } else {
        round_six(total.calibration_error / totals.calibration_count as f64)
    };
    total.explanation_coverage = round_six(total.explanation_coverage / n);
    total.anchor_explanation_coverage = round_six(total.anchor_explanation_coverage / n);
    total.contrast_distance = if totals.contrast_distances == 0 {
        0.0
    } else {
        round_six(total.contrast_distance / totals.contrast_distances as f64)
    };
    total.contrast_coverage = round_six(total.contrast_coverage / n);
    total.bridge_coverage = if totals.bridge_count == 0 {
        0.0
    } else {
        round_six(total.bridge_coverage / totals.bridge_count as f64)
    };
    total.top4_mechanic_diversity = round_six(total.top4_mechanic_diversity / n);
    total.two_hop_explanation_coverage = round_six(total.two_hop_explanation_coverage / n);
    total.semantic_explanation_coverage = round_six(total.semantic_explanation_coverage / n);
    let covered = reports
        .iter()
        .flat_map(|report| report.ranked_ids.iter().take(HEAD))
        .collect::<BTreeSet<_>>();
    total.catalogue_coverage = round_six(covered.len() as f64 / catalogue_size.max(1) as f64);
    total
}

fn run_variant(kind: EngineKind, query: &Query, variant: &str) -> Run {
    let (games, preferences, results, contrast) = match kind {
        EngineKind::Tier => tier_variant(query, variant),
        EngineKind::V5 => v5_variant(query, variant),
        EngineKind::General => general_variant(query, variant),
    };
    Run {
        games,
        preferences,
        results,
        contrast,
    }
}

struct Run {
    games: Vec<Game>,
    preferences: Preferences,
    results: Vec<Recommendation>,
    contrast: Option<Recommendation>,
}

fn evaluate_variants(
    kind: EngineKind,
    variants: &[&str],
) -> (BTreeMap<String, VariantReport>, bool) {
    let queries = queries();
    let mut output = BTreeMap::new();
    let mut deterministic = true;
    for variant in variants {
        let mut total = Metrics::default();
        let mut reports = Vec::new();
        let mut totals = Totals::default();
        for query in &queries {
            let run = run_variant(kind, query, variant);
            let repeat = run_variant(kind, query, variant).results;
            deterministic &= repeat
                .iter()
                .map(|entry| &entry.game.id)
                .eq(run.results.iter().map(|entry| &entry.game.id));
            deterministic &= repeat.iter().zip(&run.results).all(|(left, right)| {
                left.score == right.score
                    && left.reason == right.reason
                    && left.raw_score == right.raw_score
            });
            let (report, query_totals) = measure(
                kind,
                query,
                &run.games,
                &run.preferences,
                &run.results,
                run.contrast.as_ref(),
            );
            add(&mut total, &query_totals.metrics);
            totals.ranking_count += query_totals.ranking_count;
            totals.contrast_distances += query_totals.contrast_distances;
            totals.bridge_count += query_totals.bridge_count;
            totals.calibration_count += query_totals.calibration_count;
            reports.push(report);
        }
        let catalogue_size = match kind {
            EngineKind::V5 | EngineKind::Tier => synthetic_games().len(),
            EngineKind::General => synthetic_games().len(),
        };
        let metrics = average(total, queries.len(), &totals, &reports, catalogue_size);
        output.insert(
            (*variant).to_owned(),
            VariantReport {
                metrics,
                queries: reports,
            },
        );
    }
    (output, deterministic)
}

#[derive(Deserialize)]
struct Audit {
    games: Vec<AuditGame>,
}
#[derive(Deserialize)]
struct AuditGame {
    id: String,
    nearest: Vec<AuditNeighbour>,
}
#[derive(Deserialize)]
struct AuditNeighbour {
    id: String,
}

fn semantic_proxy_metrics(json: &str, pairs: &[(&str, &str)]) -> SemanticProxyMetrics {
    let audit: Audit = serde_json::from_str(json).expect("semantic audit must parse");
    let by_id = audit
        .games
        .into_iter()
        .map(|game| (game.id, game.nearest))
        .collect::<BTreeMap<_, _>>();
    let mut hits = 0;
    let mut reciprocal = 0.0;
    let mut directions = 0;
    for (left, right) in pairs {
        for (anchor, target) in [(*left, *right), (*right, *left)] {
            directions += 1;
            let rank = by_id.get(anchor).and_then(|neighbours| {
                neighbours
                    .iter()
                    .position(|neighbour| neighbour.id == target)
            });
            if let Some(rank) = rank {
                hits += 1;
                reciprocal += 1.0 / (rank + 1) as f64;
            }
        }
    }
    SemanticProxyMetrics {
        recall_at_5: round_six(hits as f64 / directions as f64),
        mrr_at_5: round_six(reciprocal / directions as f64),
    }
}

fn semantic_proxy() -> SemanticProxyReport {
    let pairs = recommender::curated_pairs();
    let asset: Value = serde_json::from_str(include_str!("../data/semantic-embeddings.json"))
        .expect("semantic metadata must parse");
    SemanticProxyReport {
        scope: "Public catalogue; original editorial pairs are a proxy audit, not independent user relevance labels",
        curated_pairs: pairs.len(),
        raw: semantic_proxy_metrics(
            include_str!("../evaluation/semantic-neighbours-raw.json"),
            &pairs,
        ),
        mean_centred: semantic_proxy_metrics(
            include_str!("../evaluation/semantic-neighbours.json"),
            &pairs,
        ),
        quantization_mean_absolute_dimension_error:
            asset["quantization_mean_absolute_dimension_error"]
                .as_f64()
                .unwrap_or(0.0),
        quantization_max_mean_absolute_dimension_error:
            asset["quantization_max_mean_absolute_dimension_error"]
                .as_f64()
                .unwrap_or(0.0),
    }
}

fn state_checks() -> BTreeMap<&'static str, bool> {
    let query = &queries()[7];
    let games = query_games(query);
    let tiers = query_tiers(query);
    let filters = Filters::default();
    let with_queue = preferences(query);
    let without_queue = Preferences {
        shortlist: BTreeSet::new(),
        ..with_queue.clone()
    };
    let ranked_with = hybrid::recommend_for_evaluation(
        &games,
        &with_queue,
        &filters,
        &tiers,
        synthetic_semantics(),
        hybrid::EvaluationVariant::Full,
    );
    let ranked_without = hybrid::recommend_for_evaluation(
        &games,
        &without_queue,
        &filters,
        &tiers,
        synthetic_semantics(),
        hybrid::EvaluationVariant::Full,
    );
    let shortlist_neutral = ranked_with
        .iter()
        .zip(&ranked_without)
        .all(|(a, b)| a.game.id == b.game.id && a.raw_score == b.raw_score && a.reason == b.reason);
    let mut reversed = tiers.clone();
    reversed.tiers[0].games.reverse();
    let left_order = recommender::profile(&games, &tiers).anchors[0].game.id
        != recommender::profile(&games, &reversed).anchors[0].game.id;
    let excluded = ranked_with.iter().all(|entry| {
        entry.game.id != "synthetic-story-e"
            && entry.game.id != "synthetic-puzzle-e"
            && entry.game.hours() < 10.0
    });
    let cold = &queries()[queries().len() - 1];
    let cold_run = tier_variant(cold, "full");
    let cold_honest = cold_run
        .2
        .iter()
        .all(|entry| entry.anchor_ids.is_empty() && entry.reason.contains("Cold start"));
    let familiar = &tier_variant(query, "familiar").2;
    let surprising = &tier_variant(query, "surprising").2;
    let curiosity_changes = familiar
        .iter()
        .map(|entry| &entry.game.id)
        .ne(surprising.iter().map(|entry| &entry.game.id));
    let mut reference_filters = filters.clone();
    reference_filters.reference = "synthetic-action-a".to_owned();
    let referenced = hybrid::recommend_for_evaluation(
        &games,
        &with_queue,
        &reference_filters,
        &tiers,
        synthetic_semantics(),
        hybrid::EvaluationVariant::Full,
    );
    let reference_works = referenced
        .iter()
        .map(|entry| &entry.game.id)
        .ne(ranked_with.iter().map(|entry| &entry.game.id))
        && referenced.iter().any(|entry| {
            entry.anchor_ids.contains(&"synthetic-action-a".to_owned())
                && entry.reason.contains("For this session")
        });
    let mut avoid_filters = filters.clone();
    avoid_filters.avoid = "synthetic-deck-a".to_owned();
    let avoided = hybrid::recommend_for_evaluation(
        &games,
        &with_queue,
        &avoid_filters,
        &tiers,
        synthetic_semantics(),
        hybrid::EvaluationVariant::Full,
    );
    let avoid_is_temporary = avoided
        .iter()
        .map(|entry| &entry.game.id)
        .ne(ranked_with.iter().map(|entry| &entry.game.id))
        && !with_queue.dismissed.contains("synthetic-deck-a");
    BTreeMap::from([
        ("completed_dismissed_and_cap", excluded),
        ("left_order_changes_anchor_priority", left_order),
        ("shortlist_is_score_neutral", shortlist_neutral),
        ("cold_start_has_no_fake_anchors", cold_honest),
        ("curiosity_changes_ranking", curiosity_changes),
        ("session_reference_changes_and_explains", reference_works),
        ("less_like_this_is_not_global_dismissal", avoid_is_temporary),
    ])
}

pub fn evaluate() -> Report {
    let variants = [
        "full",
        "general_informed",
        "no_semantic",
        "no_graph",
        "no_rerank",
        "no_constraints",
        "no_playtime",
        "no_idf",
        "familiar",
        "surprising",
        "no_bridge_contrast",
        "quality",
        "popularity",
        "seeded_random",
        "no_tiers",
    ];
    let (roguelite_variants, roguelite_deterministic) =
        evaluate_variants(EngineKind::Tier, &variants);
    let (v5_variants, v5_deterministic) = evaluate_variants(
        EngineKind::V5,
        &["full", "quality", "popularity", "seeded_random"],
    );
    let (general_variants, general_deterministic) = evaluate_variants(
        EngineKind::General,
        &[
            "full",
            "quality",
            "popularity",
            "seeded_random",
            "no_nearest",
            "no_mmr",
        ],
    );
    let mut checks = state_checks();
    checks.insert(
        "repeat_determinism",
        roguelite_deterministic && v5_deterministic && general_deterministic,
    );
    Report {
        schema: "roguelite-next-run-evaluation-2",
        fixture: FIXTURE_VERSION,
        synthetic_works: synthetic_games().len(),
        profiles: queries().len(),
        ranking_profiles: queries()
            .iter()
            .filter(|query| query.measure_relevance)
            .count(),
        algorithms: BTreeMap::from([
            ("general", GENERAL_ALGORITHM_VERSION),
            ("roguelite", ROGUELITE_ALGORITHM_VERSION),
            ("roguelite_v5_baseline", "roguelite-tier-v1"),
        ]),
        engines: BTreeMap::from([
            (
                "general",
                EngineReport {
                    variants: general_variants,
                },
            ),
            (
                "roguelite",
                EngineReport {
                    variants: roguelite_variants,
                },
            ),
            (
                "roguelite_v5",
                EngineReport {
                    variants: v5_variants,
                },
            ),
        ]),
        semantic_proxy: semantic_proxy(),
        checks,
    }
}

fn roguelite_bundle(games: &[Game], tiers: &TierSnapshot, preferences: &Preferences) -> Value {
    let filters = Filters::default();
    let recommendations = recommender::recommend(games, preferences, &filters, tiers);
    let visible = recommender::filter_library(recommendations.clone(), preferences, &filters);
    json!({
        "recommendations": recommendations,
        "visible": visible,
        "profile": recommender::profile(games, tiers),
        "neighbourhoods": recommender::neighbourhoods(games, tiers),
        "contrast": recommender::contrast(games, preferences, &filters, tiers),
        "ranked_games": tiers.tiers.iter().map(|tier| tier.games.len()).sum::<usize>(),
        "engine": "Rust WebAssembly · hybrid v2",
    })
}

fn general_bundle(games: &[Game], preferences: &Preferences) -> Value {
    let (recommendations, visible, profile) =
        general::recommend_bundle(games, preferences, &Filters::default());
    json!({
        "recommendations": recommendations,
        "visible": visible,
        "profile": profile,
        "ranked_games": 0,
        "engine": "Rust WebAssembly · general library",
    })
}

/// Inputs and expected JSON for the real browser WASM adapter check.
pub fn parity_fixture() -> Value {
    let query = &queries()[0];
    let games = query_games(query);
    let tiers = query_tiers(query);
    let preferences = preferences(query);
    let catalogue: Vec<Game> = serde_json::from_str(include_str!("../data/catalogue.json"))
        .expect("public catalogue must be valid");
    let csv_games = catalogue
        .iter()
        .filter(|game| ["2379780", "2868840"].contains(&game.id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let csv_text = concat!(
        "game,id,hours,last_played,metascore,userscore,wilsonscore,sdbrating,userscore_count,release_date\n",
        "Balatro,2379780,0,,,98,98,97,1000,2024-02-20\n",
        "Slay the Spire 2,2868840,0.5,,,93,93,93,500,2026-03-01\n"
    );
    let csv_result =
        crate::import::replace_from_csv(&csv_games, csv_text).expect("synthetic CSV should parse");
    let csv_expected = json!({
        "games": csv_result.games,
        "entries": csv_result.entries,
        "matched": csv_result.matched,
        "added": csv_result.added,
        "output": 2,
    });
    json!({
        "schema": "roguelite-next-run-native-wasm-parity-2",
        "inputs": {
            "roguelite": {"games": games, "tiers": tiers, "preferences": preferences, "filters": Filters::default()},
            "general": {"games": games, "preferences": preferences, "filters": Filters::default()},
            "csv": {"games": csv_games, "csv_text": csv_text},
            "tier_backup": {"version": 1, "tiers": tiers.tiers, "seed": 23, "ignored": "extra board data"},
        },
        "expected": {
            "roguelite": roguelite_bundle(&games, &tiers, &preferences),
            "general": general_bundle(&games, &preferences),
            "csv": csv_expected,
            "tier_backup": tiers,
        },
    })
}

pub fn stable_json<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(value).map(|json| json + "\n")
}

pub fn markdown(report: &Report) -> String {
    let mut text = format!(
        "# Evaluation\n\n## Reproducible fixtures and scope\n\nThe report uses **{} entirely synthetic games and {} fictional profiles** ({} with graded relevance, plus cold start). No Steam export, local override, browser storage, personal playtime or private record is read. The public semantic proxy is separate and explicitly not an independent user-relevance benchmark. Secondary relevance labels deliberately cross into a different neighbouring mechanic (deckbuilding→tactics, bullet-heaven→action, etc.) so the fixture does not reward near-duplicate hands by construction.\n\n```sh\nsource ~/.cargo/env\ncargo run --example evaluation -- --check\n```\n\nRegenerate only after intentional algorithm/fixture changes with `--write`. The check covers this document, `evaluation/results.json` and exact native/WASM parity JSON.\n\n## Classical baseline vs recent prototype vs final hybrid\n\n- **v5** is the frozen old tier engine.\n- **general_informed** keeps robust engagement, IDF, Bayesian quality and non-diluting references but disables semantics, graph paths and constrained reranking.\n- **full** adds frozen 2024 Arctic-Embed public-text vectors, bounded graph retrieval, inference-time curiosity, constrained MMR and bridge contrast. Other rows are ablations or quality/popularity/random baselines.\n\nHigher is better except intra-list similarity and calibration error. Synthetic metrics are diagnostics, not satisfaction or proof that playtime means liking. Cold start is excluded from ranking averages rather than assigned a fake zero.\n\n| Engine / variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise Jaccard | Catalogue coverage | Calibration error | Explanation | Anchor evidence | Contrast coverage | Bridge coverage | Top-4 mechanic diversity |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
        report.synthetic_works, report.profiles, report.ranking_profiles
    );
    for (engine, engine_report) in &report.engines {
        for (variant, variant_report) in &engine_report.variants {
            let m = &variant_report.metrics;
            text.push_str(&format!(
                "| {engine} / {variant} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} |\n",
                m.ndcg_at_10,
                m.recall_at_5,
                m.recall_at_10,
                m.mrr,
                m.intra_list_similarity,
                m.catalogue_coverage,
                m.calibration_error,
                m.explanation_coverage,
                m.anchor_explanation_coverage,
                m.contrast_coverage,
                m.bridge_coverage,
                m.top4_mechanic_diversity,
            ));
        }
    }
    let v5 = &report.engines["roguelite_v5"].variants["full"].metrics;
    let baseline = &report.engines["roguelite"].variants["general_informed"].metrics;
    let full = &report.engines["roguelite"].variants["full"].metrics;
    let no_semantic = &report.engines["roguelite"].variants["no_semantic"].metrics;
    let no_rerank = &report.engines["roguelite"].variants["no_rerank"].metrics;
    let no_constraints = &report.engines["roguelite"].variants["no_constraints"].metrics;
    text.push_str(&format!(
        "\n## Exact comparisons and honest tradeoffs\n\n- v5 → final: nDCG **{:.6} → {:.6}**, recall@5 **{:.6} → {:.6}**, pairwise Jaccard **{:.6} → {:.6}**, calibration error **{:.6} → {:.6}**.\n- General-informed → final: nDCG **{:.6} → {:.6}**, Jaccard **{:.6} → {:.6}**, top-four mechanic diversity **{:.6} → {:.6}**.\n- Semantic ablation: final versus no-semantic nDCG **{:.6} / {:.6}**, Jaccard **{:.6} / {:.6}**. Any tie or regression is reported, not presented as a semantic win.\n- Constrained reranking: final versus no-rerank nDCG **{:.6} / {:.6}**, Jaccard **{:.6} / {:.6}**, top-four mechanic diversity **{:.6} / {:.6}**.\n\n`recommendation_coverage`, MRR, contrast distance and complete ranked outputs remain in `evaluation/results.json`. Aggregate catalogue coverage is unique top-ten IDs across profiles divided by all 48 synthetic works; it is not the per-query eligible-result fraction. Calibration is mean 0.5×L1 distance between normalized anchor and top-ten trait distributions. Bridge coverage requires shared and differing anchor features; it does not measure delight.\n\n## Recent semantic prototype audit\n\nPublic 170-game editorial-pair proxy (not independent relevance labels): raw Arctic recall@5 **{:.6}**, MRR@5 **{:.6}**; mean-centred/quantized recall@5 **{:.6}**, MRR@5 **{:.6}**. Mean absolute per-dimension quantization error: mean **{:.9}**, worst item **{:.9}**. Raw and centred nearest lists are in `evaluation/semantic-neighbours-raw.json` and `evaluation/semantic-neighbours.json`; synthetic nearest lists are also checked in.\n\n## Controls, state and parity checks\n\nThe suite checks exclusions/caps, shortlist score-neutrality, left-order tier priority, honest cold start, visible curiosity effects, session-reference explanations and temporary less-like-this behavior. Repeated runs require identical IDs, scores and prose. Real-browser instructions and limitations are in `README.md`; `tools/browser_smoke.py` executes production WASM, workflows, mobile layouts, CSV/tier persistence and cross-origin-request checks.\n\nNo result establishes real-user satisfaction, calibration of match probabilities, production relevance, or metadata stability. A modern method is retained only for controllable/explainable behavior and the measured multi-objective tradeoff, not for novelty alone.\n",
        v5.ndcg_at_10, full.ndcg_at_10, v5.recall_at_5, full.recall_at_5,
        v5.intra_list_similarity, full.intra_list_similarity, v5.calibration_error, full.calibration_error,
        baseline.ndcg_at_10, full.ndcg_at_10, baseline.intra_list_similarity, full.intra_list_similarity,
        baseline.top4_mechanic_diversity, full.top4_mechanic_diversity,
        full.ndcg_at_10, no_semantic.ndcg_at_10, full.intra_list_similarity, no_semantic.intra_list_similarity,
        full.ndcg_at_10, no_rerank.ndcg_at_10, full.intra_list_similarity, no_rerank.intra_list_similarity,
        full.top4_mechanic_diversity, no_rerank.top4_mechanic_diversity,
        report.semantic_proxy.raw.recall_at_5, report.semantic_proxy.raw.mrr_at_5,
        report.semantic_proxy.mean_centred.recall_at_5, report.semantic_proxy.mean_centred.mrr_at_5,
        report.semantic_proxy.quantization_mean_absolute_dimension_error,
        report.semantic_proxy.quantization_max_mean_absolute_dimension_error,
    ));
    let quality = &report.engines["roguelite"].variants["quality"].metrics;
    let no_graph = &report.engines["roguelite"].variants["no_graph"].metrics;
    let no_bridge = &report.engines["roguelite"].variants["no_bridge_contrast"].metrics;
    let familiar = &report.engines["roguelite"].variants["familiar"].metrics;
    let surprising = &report.engines["roguelite"].variants["surprising"].metrics;
    text.push_str(&format!(
        "\n### Additional tradeoffs and rejected dominance claims\n\n- Quality-only nDCG is **{:.6}** versus final **{:.6}**, but aggregate catalogue coverage is **{:.6}** versus **{:.6}** and calibration error **{:.6}** versus **{:.6}**. A quality baseline winning nDCG would be reported as a fixture/relevance warning, not hidden.\n- No-graph nDCG/calibration are **{:.6}/{:.6}** versus final **{:.6}/{:.6}**. Graph retrieval is retained for bounded path explanations and curiosity behavior, not a claim that it improves every ranking metric.\n- Full versus no-bridge contrast has bridge coverage **{:.6}/{:.6}**; identical main-list metrics are expected because this ablation changes only the separate contrast lane.\n- Anti-fatigue constraints: full versus no-constraints nDCG **{:.6}/{:.6}**, Jaccard **{:.6}/{:.6}**, top-four mechanic diversity **{:.6}/{:.6}**. This isolates hard family/mechanic/near-duplicate limits from disabling retrieval/MMR entirely.\n- Familiar/Balanced/Surprising nDCG values are **{:.6}/{:.6}/{:.6}** and Jaccard values **{:.6}/{:.6}/{:.6}**. These are explicit user-selectable operating points, not a claim that more novelty is always better.\n",
        quality.ndcg_at_10, full.ndcg_at_10, quality.catalogue_coverage, full.catalogue_coverage,
        quality.calibration_error, full.calibration_error,
        no_graph.ndcg_at_10, no_graph.calibration_error, full.ndcg_at_10, full.calibration_error,
        full.bridge_coverage, no_bridge.bridge_coverage,
        full.ndcg_at_10, no_constraints.ndcg_at_10,
        full.intra_list_similarity, no_constraints.intra_list_similarity,
        full.top4_mechanic_diversity, no_constraints.top4_mechanic_diversity,
        familiar.ndcg_at_10, full.ndcg_at_10, surprising.ndcg_at_10,
        familiar.intra_list_similarity, full.intra_list_similarity, surprising.intra_list_similarity,
    ));
    text.push_str(&format!(
        "\nTwo-hop evidence is present in **{:.6}** of final results versus **{:.6}** without graph retrieval; semantic-assisted direct evidence is present in **{:.6}** versus **{:.6}** without semantics. These coverage diagnostics show the controls/evidence are active, not that every path is a good recommendation.\n",
        full.two_hop_explanation_coverage,
        no_graph.two_hop_explanation_coverage,
        full.semantic_explanation_coverage,
        no_semantic.semantic_explanation_coverage,
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_are_synthetic_and_all_checks_pass() {
        let report = evaluate();
        assert_eq!(report.synthetic_works, 48);
        assert_eq!(report.profiles, 13);
        assert_eq!(report.ranking_profiles, 12);
        assert!(
            report.checks.values().all(|check| *check),
            "{:?}",
            report.checks
        );
        assert!(parity_fixture().to_string().contains("synthetic-deck-a"));
        assert!(!parity_fixture().to_string().contains("steam-library.csv"));
    }

    #[test]
    fn variants_have_consistent_coverage_and_semantic_assets() {
        let report = evaluate();
        for (name, engine) in &report.engines {
            for (variant, values) in &engine.variants {
                assert_eq!(values.queries.len(), 13);
                assert!(
                    values.metrics.recommendation_coverage > 0.90,
                    "{name}/{variant}: {}",
                    values.metrics.recommendation_coverage
                );
                assert!(values.metrics.explanation_coverage >= 0.99);
            }
        }
        assert!(report.semantic_proxy.mean_centred.mrr_at_5 >= report.semantic_proxy.raw.mrr_at_5);
    }
}
