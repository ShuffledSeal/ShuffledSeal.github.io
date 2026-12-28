//! Deterministic, synthetic release evaluation. No personal import is read.

use crate::general::{self, EvaluationVariant};
use crate::model::{
    Filters, Game, GeneralMetadata, Preferences, Recommendation, TagVote, Tier, TierSnapshot,
};
use crate::{GENERAL_ALGORITHM_VERSION, ROGUELITE_ALGORITHM_VERSION, recommender};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const FIXTURE_VERSION: &str = "roguelite-synthetic-evaluation-1.0";
const HEAD: usize = 10;

#[derive(Clone, Copy)]
enum EngineKind {
    Tier,
    General,
}

#[derive(Clone)]
struct Query {
    name: &'static str,
    anchors: [&'static str; 2],
    relevant: [(&'static str, u8); 2],
}

#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    fixture: &'static str,
    synthetic_works: usize,
    profiles: usize,
    algorithms: BTreeMap<&'static str, &'static str>,
    engines: BTreeMap<&'static str, EngineReport>,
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
    recommendation_coverage: f64,
    explanation_coverage: f64,
    anchor_explanation_coverage: f64,
    contrast_distance: f64,
    contrast_coverage: f64,
}

#[derive(Default)]
struct Totals {
    metrics: Metrics,
    contrast_distances: usize,
}

fn categories() -> [(&'static str, &'static str); 6] {
    [
        ("deck", "Deckbuilding"),
        ("tactical", "Tactical cards"),
        ("action", "Action deckbuilding"),
        ("platform", "Platforming"),
        ("story", "Story RPG"),
        ("puzzle", "Puzzle"),
    ]
}

fn category_features(category: &str) -> (&'static [&'static str], &'static str) {
    match category {
        "deck" => (
            &["deckbuilder", "card game", "turn-based", "strategy"],
            "Build a deck, draft cards, and make turn-based decisions with upgrades.",
        ),
        "tactical" => (
            &["deckbuilder", "tactical", "turn-based", "grid", "strategy"],
            "Build a deck for turn-based tactical grid combat with party upgrades.",
        ),
        "action" => (
            &["deckbuilder", "action roguelike", "action", "builds"],
            "Build a deck during real-time action combat with weapons and upgrades.",
        ),
        "platform" => (
            &["platformer", "2d platformer", "action"],
            "Platform jumps and aerial attacks with changing upgrades.",
        ),
        "story" => (
            &["story rich", "rpg", "choices"],
            "A story campaign with narrative decisions, quests, and relationships.",
        ),
        _ => (
            &["puzzle", "logic", "short"],
            "Short standalone logic puzzles with no campaign or combat.",
        ),
    }
}

fn quality(category: &str, position: usize) -> u8 {
    let category_bonus = match category {
        "story" => 10,
        "puzzle" => 8,
        "platform" => 5,
        "action" => 4,
        "tactical" => 2,
        _ => 0,
    };
    let base = match position {
        0 => 88,
        1 => 89,
        2 => 86,
        _ => 87,
    };
    base + category_bonus
}

fn synthetic_games() -> Vec<Game> {
    let mut games = Vec::new();
    for (category, genre) in categories() {
        let (features, why) = category_features(category);
        for (position, suffix) in ["a", "b", "c", "d"].into_iter().enumerate() {
            let id = format!("synthetic-{category}-{suffix}");
            let name = format!("Synthetic {category} {suffix}");
            let score = quality(category, position);
            let tag_votes = features
                .iter()
                .enumerate()
                .map(|(rank, name)| TagVote {
                    name: (*name).to_owned(),
                    votes: 1_000 / (rank as u64 + 1),
                })
                .collect::<Vec<_>>();
            games.push(Game {
                id,
                name,
                mins: if position == 3 { 30 } else { 0 },
                group: "general".to_owned(),
                why: why.to_owned(),
                tags: features.iter().map(|tag| (*tag).to_owned()).collect(),
                score: Some(score),
                positive: Some(score),
                reviews: Some(1_000),
                release: None,
                general: Some(GeneralMetadata {
                    genres: vec!["Indie".to_owned(), genre.to_owned()],
                    tag_votes,
                    median_mins: Some(600),
                    average_mins: Some(600),
                    positive_reviews: Some(u64::from(score) * 10),
                    negative_reviews: Some(u64::from(100 - score) * 10),
                    series: Some(category.to_owned()),
                }),
            });
        }
    }
    games
}

fn queries() -> Vec<Query> {
    ["deck", "tactical", "action"]
        .into_iter()
        .map(|category| Query {
            name: match category {
                "deck" => "deck-profile",
                "tactical" => "tactical-profile",
                _ => "action-profile",
            },
            anchors: [
                match category {
                    "deck" => "synthetic-deck-a",
                    "tactical" => "synthetic-tactical-a",
                    _ => "synthetic-action-a",
                },
                match category {
                    "deck" => "synthetic-deck-b",
                    "tactical" => "synthetic-tactical-b",
                    _ => "synthetic-action-b",
                },
            ],
            relevant: [
                (
                    match category {
                        "deck" => "synthetic-deck-c",
                        "tactical" => "synthetic-tactical-c",
                        _ => "synthetic-action-c",
                    },
                    3,
                ),
                (
                    match category {
                        "deck" => "synthetic-deck-d",
                        "tactical" => "synthetic-tactical-d",
                        _ => "synthetic-action-d",
                    },
                    2,
                ),
            ],
        })
        .collect()
}

fn preferences() -> Preferences {
    Preferences {
        shortlist: BTreeSet::new(),
        dismissed: BTreeSet::from(["synthetic-puzzle-c".to_owned()]),
        completed: BTreeSet::from(["synthetic-story-c".to_owned()]),
    }
}

fn query_games(query: &Query) -> Vec<Game> {
    let mut games = synthetic_games();
    for game in &mut games {
        if game.id == query.anchors[0] {
            game.mins = 1_200;
        } else if game.id == query.anchors[1] {
            game.mins = 1_500;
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

fn stable_hash(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn seeded_random(query: &Query, mut recommendations: Vec<Recommendation>) -> Vec<Recommendation> {
    recommendations.sort_by_key(|entry| stable_hash(&format!("{}:{}", query.name, entry.game.id)));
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
    let mut preferences = preferences();
    preferences.shortlist.insert(query.relevant[1].0.to_owned());
    let tiers = query_tiers(query);
    let full = recommender::recommend(&games, &preferences, &Filters::default(), &tiers);
    let (results, contrast) = match variant {
        "full" => {
            let contrast = recommender::contrast(&games, &preferences, &Filters::default(), &tiers);
            (full, contrast)
        }
        "quality" => (
            recommender::filter_library(
                full,
                &preferences,
                &Filters {
                    sort: "rating".to_owned(),
                    ..Filters::default()
                },
            ),
            None,
        ),
        "seeded_random" => (seeded_random(query, full), None),
        "no_tiers" => (
            recommender::recommend(
                &games,
                &preferences,
                &Filters::default(),
                &TierSnapshot {
                    version: 1,
                    tiers: Vec::new(),
                },
            ),
            None,
        ),
        _ => panic!("unknown tier evaluation variant"),
    };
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
    let mut preferences = preferences();
    preferences.shortlist.insert(query.relevant[1].0.to_owned());
    let filters = Filters::default();
    let results = match variant {
        "full" => general::recommend_for_evaluation(
            &games,
            &preferences,
            &filters,
            EvaluationVariant::Full,
        ),
        "no_nearest" => general::recommend_for_evaluation(
            &games,
            &preferences,
            &filters,
            EvaluationVariant::NoNearest,
        ),
        "no_mmr" => general::recommend_for_evaluation(
            &games,
            &preferences,
            &filters,
            EvaluationVariant::NoMmr,
        ),
        "quality" => general::recommend(
            &games,
            &preferences,
            &Filters {
                sort: "rating".to_owned(),
                ..filters
            },
        ),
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

fn contrast_distance(query: &Query, contrast: Option<&Recommendation>) -> Option<f64> {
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
    let candidate = feature_set(EngineKind::Tier, &contrast.game);
    let closest = anchors
        .into_iter()
        .map(|anchor| jaccard(&candidate, &feature_set(EngineKind::Tier, anchor)))
        .fold(0.0, f64::max);
    Some(1.0 - closest)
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
            game.hours() < 10.0
                && !preferences.completed.contains(&game.id)
                && !preferences.dismissed.contains(&game.id)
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
    let count = results.len().max(1) as f64;
    let distance = contrast_distance(query, contrast);
    let metrics = Metrics {
        ndcg_at_10: if ideal_dcg(query, HEAD) > 0.0 {
            dcg(query, results, HEAD) / ideal_dcg(query, HEAD)
        } else {
            0.0
        },
        recall_at_5: recall(5),
        recall_at_10: recall(HEAD),
        mrr: first.map_or(0.0, |position| 1.0 / (position + 1) as f64),
        intra_list_similarity: pairwise_similarity(kind, results),
        recommendation_coverage: if eligible == 0 {
            0.0
        } else {
            results.len() as f64 / eligible as f64
        },
        explanation_coverage: explanation as f64 / count,
        anchor_explanation_coverage: anchored as f64 / count,
        contrast_distance: distance.unwrap_or(0.0),
        contrast_coverage: if contrast.is_some() { 1.0 } else { 0.0 },
    };
    (
        QueryReport {
            profile: query.name,
            ranked_ids: results.iter().map(|entry| entry.game.id.clone()).collect(),
            contrast_id: contrast.map(|entry| entry.game.id.clone()),
        },
        Totals {
            metrics,
            contrast_distances: usize::from(distance.is_some()),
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
    total.explanation_coverage += value.explanation_coverage;
    total.anchor_explanation_coverage += value.anchor_explanation_coverage;
    total.contrast_distance += value.contrast_distance;
    total.contrast_coverage += value.contrast_coverage;
}

fn average(mut total: Metrics, count: usize, contrast_count: usize) -> Metrics {
    let n = count as f64;
    total.ndcg_at_10 = round_six(total.ndcg_at_10 / n);
    total.recall_at_5 = round_six(total.recall_at_5 / n);
    total.recall_at_10 = round_six(total.recall_at_10 / n);
    total.mrr = round_six(total.mrr / n);
    total.intra_list_similarity = round_six(total.intra_list_similarity / n);
    total.recommendation_coverage = round_six(total.recommendation_coverage / n);
    total.explanation_coverage = round_six(total.explanation_coverage / n);
    total.anchor_explanation_coverage = round_six(total.anchor_explanation_coverage / n);
    total.contrast_distance = if contrast_count == 0 {
        0.0
    } else {
        round_six(total.contrast_distance / contrast_count as f64)
    };
    total.contrast_coverage = round_six(total.contrast_coverage / n);
    total
}

fn evaluate_variants(
    kind: EngineKind,
    variants: &[&str],
) -> (BTreeMap<String, VariantReport>, bool) {
    let queries = queries();
    let mut output = BTreeMap::new();
    let mut deterministic = true;
    for variant in variants {
        let mut totals = Metrics::default();
        let mut reports = Vec::new();
        let mut contrast_count = 0;
        for query in &queries {
            let run = match kind {
                EngineKind::Tier => tier_variant(query, variant),
                EngineKind::General => general_variant(query, variant),
            };
            let repeat = match kind {
                EngineKind::Tier => tier_variant(query, variant).2,
                EngineKind::General => general_variant(query, variant).2,
            };
            deterministic &= repeat
                .iter()
                .map(|entry| &entry.game.id)
                .eq(run.2.iter().map(|entry| &entry.game.id));
            deterministic &= repeat.iter().zip(&run.2).all(|(left, right)| {
                left.score == right.score
                    && left.reason == right.reason
                    && left.raw_score == right.raw_score
            });
            let (report, query_totals) =
                measure(kind, query, &run.0, &run.1, &run.2, run.3.as_ref());
            add(&mut totals, &query_totals.metrics);
            contrast_count += query_totals.contrast_distances;
            reports.push(report);
        }
        output.insert(
            (*variant).to_owned(),
            VariantReport {
                metrics: average(totals, queries.len(), contrast_count),
                queries: reports,
            },
        );
    }
    (output, deterministic)
}

fn state_checks() -> BTreeMap<&'static str, bool> {
    let query = &queries()[0];
    let games = query_games(query);
    let tiers = query_tiers(query);
    let mut with_queue = preferences();
    with_queue.shortlist.insert(query.relevant[1].0.to_owned());
    let without_queue = Preferences {
        shortlist: BTreeSet::new(),
        ..with_queue.clone()
    };
    let ranked_with = recommender::recommend(&games, &with_queue, &Filters::default(), &tiers);
    let ranked_without =
        recommender::recommend(&games, &without_queue, &Filters::default(), &tiers);
    let shortlist_neutral = ranked_with
        .iter()
        .zip(&ranked_without)
        .all(|(a, b)| a.game.id == b.game.id && a.raw_score == b.raw_score && a.reason == b.reason);
    let mut reversed = tiers.clone();
    reversed.tiers[0].games.reverse();
    let left_order = recommender::profile(&games, &tiers).anchors[0].game.id
        != recommender::profile(&games, &reversed).anchors[0].game.id;
    let excluded = ranked_with.iter().all(|entry| {
        entry.game.id != "synthetic-story-c"
            && entry.game.id != "synthetic-puzzle-c"
            && entry.game.hours() < 10.0
    });
    BTreeMap::from([
        ("completed_dismissed_and_cap", excluded),
        ("left_order_changes_anchor_priority", left_order),
        ("shortlist_is_score_neutral", shortlist_neutral),
    ])
}

pub fn evaluate() -> Report {
    let (roguelite_variants, roguelite_deterministic) = evaluate_variants(
        EngineKind::Tier,
        &["full", "quality", "seeded_random", "no_tiers"],
    );
    let (general_variants, general_deterministic) = evaluate_variants(
        EngineKind::General,
        &["full", "quality", "seeded_random", "no_nearest", "no_mmr"],
    );
    let mut checks = state_checks();
    checks.insert(
        "repeat_determinism",
        roguelite_deterministic && general_deterministic,
    );
    Report {
        schema: "roguelite-next-run-evaluation-1",
        fixture: FIXTURE_VERSION,
        synthetic_works: synthetic_games().len(),
        profiles: queries().len(),
        algorithms: BTreeMap::from([
            ("general", GENERAL_ALGORITHM_VERSION),
            ("roguelite", ROGUELITE_ALGORITHM_VERSION),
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
        ]),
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
        "contrast": recommender::contrast(games, preferences, &filters, tiers),
        "ranked_games": tiers.tiers.iter().map(|tier| tier.games.len()).sum::<usize>(),
        "engine": "Rust WebAssembly",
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
    let preferences = preferences();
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
        "schema": "roguelite-next-run-native-wasm-parity-1",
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
    let mut text = String::from(
        "# Evaluation\n\n## Reproducible synthetic fixture\n\nThe generated report uses **24 entirely synthetic games and three fictional profiles**. Names and `synthetic-*` IDs are invented; no Steam export, local override, browser storage, personal playtime, or real community record is read. Tactical and action records deliberately include deckbuilding to exercise the tier engine without relying on production app-ID membership tables.\n\nRun from the repository root:\n\n```sh\nsource ~/.cargo/env\ncargo run --example evaluation -- --check\n```\n\nRegenerate after an intentional algorithm or fixture change:\n\n```sh\ncargo run --example evaluation -- --write\n```\n\nThe command checks byte-stable `evaluation/results.json`, this document, and `tests/fixtures/native-wasm-parity.json`. The parity fixture contains synthetic inputs plus the exact expected native JSON.\n\n## Results\n\nAll numbers are deterministic diagnostics on the small synthetic fixture, **not probabilities, personal satisfaction, or evidence that playtime proves liking**. Higher is better except intra-list similarity, which is a diversity diagnostic rather than a quality target. Zero contrast distance with zero contrast coverage means no contrast was supplied.\n\n| Engine / variant | nDCG@10 | Recall@5 | Recall@10 | MRR | Pairwise Jaccard | Coverage | Explanation | Anchor evidence | Contrast distance | Contrast coverage |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    for (engine, engine_report) in &report.engines {
        for (variant, variant_report) in &engine_report.variants {
            let m = &variant_report.metrics;
            text.push_str(&format!(
                "| {engine} / {variant} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} | {:.6} |\n",
                m.ndcg_at_10,
                m.recall_at_5,
                m.recall_at_10,
                m.mrr,
                m.intra_list_similarity,
                m.recommendation_coverage,
                m.explanation_coverage,
                m.anchor_explanation_coverage,
                m.contrast_distance,
                m.contrast_coverage,
            ));
        }
    }
    let general = &report.engines["general"].variants;
    let full = &general["full"].metrics;
    let no_mmr = &general["no_mmr"].metrics;
    text.push_str(&format!(
        "\n## Definitions and scope\n\n- **nDCG@10**: mean normalized discounted cumulative gain using the two linear graded targets in each profile.\n- **Recall@5 / Recall@10**: mean fraction of the two relevant synthetic targets appearing in the first five/ten results.\n- **MRR**: mean reciprocal rank of the first relevant target.\n- **Pairwise Jaccard / intra_list_similarity**: mean pairwise Jaccard overlap in the top ten. The roguelite engine uses its exposed traits; general uses raw normalized metadata tag strings. This is not the engines' internal cosine and lower is not automatically better.\n- **recommendation_coverage**: returned eligible results divided by independently counted eligible fixture games after the strict cap, completed and dismissed exclusions.\n- **explanation_coverage**: fraction of returned results with a nonempty reason and finite native score.\n- **anchor_explanation_coverage**: fraction with at least one actual anchor ID. Cold-start and quality lists may legitimately score lower.\n- **contrast_distance**: mean one-minus-maximum trait Jaccard against the two positive anchors, only over supplied contrasts.\n- **contrast_coverage**: fraction of profiles with a contrast. Only the full roguelite variant is assigned its production contrast; main-list baselines are not given a free contrast credit. The general engine has no contrast lane.\n\nQuality sorts the same eligible full candidate pool by the existing rating view. Seeded random deterministically reorders that pool with FNV-1a over profile and game ID; it adds no RNG dependency. `no_tiers` supplies an empty snapshot, `no_nearest` removes only the general nearest-reference term, and `no_mmr` leaves general raw-score ordering intact. Baselines reuse eligibility and explanation plumbing so they do not smuggle completed or over-cap games into the comparison.\n\nEvery profile marks an unrelated story game completed, dismisses an unrelated puzzle game, and shortlists one target. The report checks exclusion, strict playtime caps, shortlist score-neutrality, left-order anchor priority, and repeated-run determinism. Full ranked ID lists and contrast picks are in [`evaluation/results.json`](evaluation/results.json).\n\n## Native/WASM parity and deterministic web rebuilds\n\n```sh\n./tools/build_web.sh\npython3 tools/browser_smoke.py --browser chromium\npython3 tools/browser_smoke.py --browser firefox\npython3 tools/check_rebuild.py\n```\n\nThe browser check runs the actual wasm-bindgen adapter against the native parity fixture and compares recommendation IDs, scores, prose, profiles, CSV output and normalized tier JSON. Browser results are written separately to `evaluation/browser-results.json` because browser versions and validation timing are not part of the deterministic native report. `check_rebuild.py` hashes the complete `dist/` tree, rebuilds it, and requires byte-identical files.\n\n## Honest tradeoffs\n\nOn this fixture, general full has nDCG@10 **{:.6}** and pairwise Jaccard **{:.6}**, while no-MMR has **{:.6}** and **{:.6}**, respectively. These values are reported whether or not MMR wins a relevance metric. The fixture is intentionally small and cannot establish real-world relevance, calibration, diversity satisfaction, or catalogue coverage. Unknown-game behavior, metadata sparsity and the production curated-ID relationships require separate review.\n",
        full.ndcg_at_10, full.intra_list_similarity, no_mmr.ndcg_at_10, no_mmr.intra_list_similarity
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_is_synthetic_and_all_checks_pass() {
        let report = evaluate();
        assert_eq!(report.synthetic_works, 24);
        assert_eq!(report.profiles, 3);
        assert!(report.checks.values().all(|check| *check));
        assert!(parity_fixture().to_string().contains("synthetic-deck-a"));
        assert!(!parity_fixture().to_string().contains("steam-library.csv"));
    }

    #[test]
    fn ablations_keep_the_same_eligible_pool() {
        let report = evaluate();
        for engine in report.engines.values() {
            for variant in engine.variants.values() {
                assert_eq!(variant.metrics.recommendation_coverage, 1.0);
                assert_eq!(variant.queries.len(), 3);
            }
        }
    }
}
