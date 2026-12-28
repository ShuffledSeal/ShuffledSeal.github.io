//! Roguelite v2: explicit tiers + robust implicit evidence + bounded public-content graph.
//! Every component is deterministic, local and individually ablatable.

use crate::graph::ItemGraph;
use crate::model::{
    Evidence, Filters, Game, Neighbour, Neighbourhood, Preferences, Profile, RankedGame,
    Recommendation, TierSnapshot,
};
use crate::recommender::{FeatureSpace, curated_relationship, feature_weight, trait_label, traits};
use crate::semantic::{self, SemanticMap};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const EPSILON: f64 = 1.0e-12;
const RERANK_POOL: usize = 72;
const RAW_POOL: usize = 48;
const RERANK_HEAD: usize = 4;

#[derive(Clone)]
struct Config {
    use_idf: bool,
    use_semantic: bool,
    use_graph: bool,
    use_playtime: bool,
    use_rerank: bool,
    use_constraints: bool,
    use_bridge_contrast: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            use_idf: true,
            use_semantic: true,
            use_graph: true,
            use_playtime: true,
            use_rerank: true,
            use_constraints: true,
            use_bridge_contrast: true,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum EvaluationVariant {
    Full,
    GeneralInformed,
    NoSemantic,
    NoGraph,
    NoRerank,
    NoConstraints,
    NoPlaytime,
    NoIdf,
    Familiar,
    Surprising,
    NoBridgeContrast,
}

#[derive(Clone)]
struct Anchor {
    index: usize,
    weight: f64,
    tier: Option<String>,
}

#[derive(Clone)]
struct Match {
    anchor: Anchor,
    similarity: f64,
    support: f64,
    bridge: Option<usize>,
    semantic_assist: bool,
}

#[derive(Clone, Default)]
struct Affinity {
    value: f64,
    nearest: Option<Match>,
    anchors_used: usize,
}

struct Prepared {
    features: FeatureSpace,
    graph: ItemGraph,
    quality: Vec<f64>,
    typical_hours: Vec<f64>,
}

#[derive(Clone)]
struct Scored {
    index: usize,
    raw_score: f64,
    match_index: f64,
    percentile: u8,
    tier: Affinity,
    play: Affinity,
    session: Affinity,
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.retain(|value| value.is_finite());
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    })
}

fn review_counts(game: &Game) -> Option<(f64, f64)> {
    if let Some(metadata) = &game.general {
        if let (Some(positive), Some(negative)) =
            (metadata.positive_reviews, metadata.negative_reviews)
        {
            if positive + negative > 0 {
                return Some((positive as f64, negative as f64));
            }
        }
    }
    let percent = game.positive?;
    let reviews = game.reviews?;
    if reviews == 0 {
        return None;
    }
    let positive = (reviews as f64 * f64::from(percent) / 100.0).round();
    Some((positive, reviews as f64 - positive))
}

pub(crate) fn qualities(games: &[Game]) -> Vec<f64> {
    let counts = games.iter().map(review_counts).collect::<Vec<_>>();
    let prior = median(
        counts
            .iter()
            .filter_map(|counts| {
                counts.and_then(|(positive, negative)| {
                    (positive + negative >= 20.0).then_some(positive / (positive + negative))
                })
            })
            .collect(),
    )
    .unwrap_or(0.5);
    counts
        .iter()
        .map(|counts| {
            counts.map_or(prior, |(positive, negative)| {
                (positive + 200.0 * prior) / (positive + negative + 200.0)
            })
        })
        .collect()
}

fn engagement(hours: f64, typical: f64) -> f64 {
    if hours <= 0.0 {
        return 0.0;
    }
    let log_ratio = ((hours + 0.5) / (typical.max(0.0) + 0.5))
        .ln()
        .clamp(-4.0, 4.0);
    let preference = 1.0 / (1.0 + (-log_ratio / 2.0).exp());
    let confidence = (hours / (hours + 2.0)).min(0.95);
    preference * confidence
}

fn typical_hours(games: &[Game], features: &FeatureSpace) -> Vec<f64> {
    let global = median(
        games
            .iter()
            .filter(|game| game.mins > 0)
            .map(|game| game.hours())
            .collect(),
    )
    .unwrap_or(4.0);
    let mut groups = HashMap::<&'static str, Vec<f64>>::new();
    for (index, game) in games.iter().enumerate() {
        if game.mins > 0 {
            groups
                .entry(primary_trait(features, index))
                .or_default()
                .push(game.hours());
        }
    }
    let group_medians = groups
        .into_iter()
        .map(|(feature, values)| {
            let enough = values.len() >= 4;
            (feature, median(values).filter(|_| enough).unwrap_or(global))
        })
        .collect::<HashMap<_, _>>();
    games
        .iter()
        .enumerate()
        .map(|(index, game)| {
            game.general
                .as_ref()
                .and_then(|metadata| metadata.median_mins)
                .filter(|minutes| *minutes > 0)
                .map_or_else(
                    || {
                        group_medians
                            .get(primary_trait(features, index))
                            .copied()
                            .unwrap_or(global)
                    },
                    |minutes| minutes as f64 / 60.0,
                )
        })
        .collect()
}

fn prepare(games: &[Game], semantic: &SemanticMap, config: &Config) -> Prepared {
    let features = FeatureSpace::new(games, config.use_idf);
    let graph = ItemGraph::build(
        games,
        &features,
        semantic,
        config.use_graph,
        config.use_semantic,
    );
    let typical_hours = typical_hours(games, &features);
    Prepared {
        features,
        graph,
        quality: qualities(games),
        typical_hours,
    }
}

fn tier_weight(name: &str, position: usize) -> f64 {
    match name.trim().to_uppercase().as_str() {
        "S+" | "S" => 14.0,
        "A" | "A+" | "A-" => 10.0,
        "B" | "B+" | "B-" => 6.5,
        "C" | "C+" | "C-" => 3.5,
        "D" | "D+" | "D-" => -2.0,
        "F" => -10.0,
        _ => 10.0 - position as f64 * 2.0,
    }
}

pub(crate) fn ranked_games(games: &[Game], snapshot: &TierSnapshot) -> Vec<RankedGame> {
    let indices = games
        .iter()
        .enumerate()
        .map(|(index, game)| (game.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let mut ranked = Vec::new();
    for (position, tier) in snapshot.tiers.iter().enumerate() {
        let base = tier_weight(&tier.name, position);
        for (game_position, id) in tier.games.iter().enumerate() {
            let Some(index) = indices.get(id.as_str()).copied() else {
                continue;
            };
            ranked.push(RankedGame {
                game: games[index].clone(),
                tier: tier.name.clone(),
                weight: base * (1.08 - game_position as f64 * 0.04).max(0.70),
            });
        }
    }
    ranked.sort_by(|left, right| {
        right
            .weight
            .total_cmp(&left.weight)
            .then_with(|| left.game.name.cmp(&right.game.name))
            .then_with(|| left.game.id.cmp(&right.game.id))
    });
    ranked
}

fn primary_trait(features: &FeatureSpace, index: usize) -> &'static str {
    for feature in [
        "deckbuilder",
        "bullet",
        "platformer",
        "shooter",
        "tactical",
        "action",
    ] {
        if features.of(index).contains(feature) {
            return feature;
        }
    }
    "builds"
}

fn candidate_tier_bonus(index: usize, games: &[Game], ranked: &[RankedGame]) -> f64 {
    ranked
        .iter()
        .find(|entry| entry.game.id == games[index].id)
        .map_or(0.0, |entry| {
            if entry.weight < 0.0 {
                entry.weight * 2.0
            } else {
                (entry.weight / 4.0).min(3.0)
            }
        })
}

fn direct_similarity(
    games: &[Game],
    prepared: &Prepared,
    semantic: &SemanticMap,
    config: &Config,
    anchor: usize,
    candidate: usize,
) -> (f64, bool) {
    let mechanical = prepared.features.similarity_games(games, anchor, candidate);
    if !config.use_semantic {
        return (mechanical, false);
    }
    let semantic_score = semantic
        .cosine(&games[anchor].id, &games[candidate].id)
        .unwrap_or(0.0)
        .max(0.0);
    let fused = if mechanical > 0.0 {
        0.90 * mechanical + 0.10 * semantic_score
    } else {
        0.04 * semantic_score
    };
    (fused.clamp(0.0, 1.0), semantic_score > 0.0)
}

fn affinity(
    games: &[Game],
    prepared: &Prepared,
    semantic: &SemanticMap,
    config: &Config,
    filters: &Filters,
    anchors: &[Anchor],
    candidate: usize,
) -> Affinity {
    let threshold = match filters.curiosity.as_str() {
        "familiar" => 0.18,
        "surprising" => 0.06,
        _ => 0.08,
    };
    let mut matches = Vec::new();
    for anchor in anchors {
        if anchor.index == candidate {
            continue;
        }
        let (direct, semantic_assist) =
            direct_similarity(games, prepared, semantic, config, anchor.index, candidate);
        let two_hop = prepared
            .graph
            .two_hop(anchor.index, candidate, &filters.curiosity);
        let (similarity, bridge) = if direct >= two_hop.map_or(0.0, |(score, _)| score) {
            (direct, None)
        } else {
            (
                two_hop.map_or(0.0, |(score, _)| score),
                two_hop.map(|(_, bridge)| bridge),
            )
        };
        if similarity < threshold {
            continue;
        }
        matches.push(Match {
            support: similarity * anchor.weight.max(0.0).sqrt(),
            anchor: anchor.clone(),
            similarity,
            bridge,
            semantic_assist,
        });
    }
    matches.sort_by(|left, right| {
        right
            .support
            .total_cmp(&left.support)
            .then_with(|| right.similarity.total_cmp(&left.similarity))
            .then_with(|| {
                games[left.anchor.index]
                    .id
                    .cmp(&games[right.anchor.index].id)
            })
    });
    let anchors_used = matches.len();
    let nearest = matches.first().cloned();
    let top = matches.into_iter().take(8).collect::<Vec<_>>();
    let total = top
        .iter()
        .map(|entry| entry.anchor.weight.max(0.0).powf(1.6))
        .sum::<f64>();
    let value = if total > EPSILON {
        let weighted = top
            .iter()
            .map(|entry| entry.similarity.powi(2) * entry.anchor.weight.max(0.0).powf(1.6))
            .sum::<f64>()
            / total;
        0.40 * weighted + 0.60 * nearest.as_ref().map_or(0.0, |entry| entry.support)
    } else {
        0.0
    };
    Affinity {
        value,
        nearest,
        anchors_used,
    }
}

fn tier_anchors(games: &[Game], ranked: &[RankedGame]) -> Vec<Anchor> {
    let indices = games
        .iter()
        .enumerate()
        .map(|(index, game)| (game.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    ranked
        .iter()
        .filter(|entry| entry.weight > 0.0)
        .filter_map(|entry| {
            indices.get(entry.game.id.as_str()).map(|index| Anchor {
                index: *index,
                weight: (entry.weight / 14.0).clamp(0.01, 1.08),
                tier: Some(entry.tier.clone()),
            })
        })
        .collect()
}

fn play_anchors(
    games: &[Game],
    prepared: &Prepared,
    preferences: &Preferences,
    config: &Config,
) -> Vec<Anchor> {
    if !config.use_playtime {
        return Vec::new();
    }
    games
        .iter()
        .enumerate()
        .filter_map(|(index, game)| {
            if game.mins == 0
                || preferences.dismissed.contains(&game.id)
                || prepared.features.of(index).is_empty()
            {
                return None;
            }
            let weight = engagement(game.hours(), prepared.typical_hours[index]);
            (weight > EPSILON).then_some(Anchor {
                index,
                weight,
                tier: None,
            })
        })
        .collect()
}

fn eligible(game: &Game, preferences: &Preferences, filters: &Filters) -> bool {
    game.hours() < filters.cap
        && !preferences.dismissed.contains(&game.id)
        && !preferences.completed.contains(&game.id)
        && game.id != "606140"
}

fn run(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
    semantic: &SemanticMap,
    config: &Config,
) -> (Prepared, Vec<Scored>, Vec<RankedGame>) {
    let prepared = prepare(games, semantic, config);
    let ranked = ranked_games(games, snapshot);
    let tier_anchors = tier_anchors(games, &ranked);
    let play_anchors = play_anchors(games, &prepared, preferences, config);
    let indices = games
        .iter()
        .enumerate()
        .map(|(index, game)| (game.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let reference_anchor = indices.get(filters.reference.as_str()).map(|index| {
        vec![Anchor {
            index: *index,
            weight: 1.0,
            tier: Some("Session".to_owned()),
        }]
    });
    let avoid = indices.get(filters.avoid.as_str()).copied();
    let negative = ranked
        .iter()
        .filter(|entry| entry.weight < 0.0)
        .filter_map(|entry| {
            indices
                .get(entry.game.id.as_str())
                .map(|index| (*index, entry.weight))
        })
        .collect::<Vec<_>>();
    let tier_confidence = if tier_anchors.is_empty() {
        0.0
    } else {
        1.0 - (-tier_anchors
            .iter()
            .map(|anchor| anchor.weight.min(1.0))
            .sum::<f64>()
            / 3.0)
            .exp()
    };
    let play_confidence = if play_anchors.is_empty() {
        0.0
    } else {
        1.0 - (-play_anchors.iter().map(|anchor| anchor.weight).sum::<f64>() / 4.0).exp()
    };

    let mut scored = Vec::new();
    for (index, game) in games.iter().enumerate() {
        if !eligible(game, preferences, filters)
            || negative.iter().any(|(anchor, weight)| {
                *anchor == index
                    && ranked.iter().any(|entry| {
                        entry.game.id == game.id
                            && entry.tier.eq_ignore_ascii_case("F")
                            && *weight < 0.0
                    })
            })
        {
            continue;
        }
        if filters.mood != "all" && !prepared.features.of(index).contains(filters.mood.as_str()) {
            continue;
        }
        let tier = affinity(
            games,
            &prepared,
            semantic,
            config,
            filters,
            &tier_anchors,
            index,
        );
        let play = affinity(
            games,
            &prepared,
            semantic,
            config,
            filters,
            &play_anchors,
            index,
        );
        let session = reference_anchor
            .as_ref()
            .map_or_else(Affinity::default, |anchors| {
                affinity(games, &prepared, semantic, config, filters, anchors, index)
            });
        let mut fit = if tier_anchors.is_empty() {
            play.value
        } else if play_anchors.is_empty() {
            tier.value
        } else {
            0.82 * tier.value + 0.18 * play.value
        };
        if reference_anchor.is_some() && session.nearest.is_some() {
            fit = 0.55 * fit + 0.45 * session.value;
        }
        let mut confidence = if tier_anchors.is_empty() {
            play_confidence
        } else {
            tier_confidence + (1.0 - tier_confidence) * 0.35 * play_confidence
        };
        if session.nearest.is_some() {
            confidence = confidence.max(0.85 * session.value);
        }
        let quality = prepared.quality[index];
        let nearest_similarity = tier
            .nearest
            .as_ref()
            .or(play.nearest.as_ref())
            .map_or(0.0, |entry| entry.similarity);
        let novelty_weight = match filters.curiosity.as_str() {
            "familiar" => 0.0,
            "surprising" => 4.0,
            _ => 0.75,
        };
        let novelty = if nearest_similarity > 0.0 {
            novelty_weight * (1.0 - nearest_similarity)
        } else {
            0.0
        };
        let negative_penalty = negative
            .iter()
            .filter(|(anchor, _)| *anchor != index)
            .map(|(anchor, weight)| {
                direct_similarity(games, &prepared, semantic, config, *anchor, index).0
                    * weight.abs()
                    * 1.4
            })
            .fold(0.0, f64::max);
        let avoid_penalty = avoid
            .filter(|anchor| *anchor != index)
            .map_or(0.0, |anchor| {
                12.0 * direct_similarity(games, &prepared, semantic, config, anchor, index).0
            });
        let base = (1.0 - confidence) * quality + confidence * (0.85 * fit + 0.15 * quality);
        let discovery = if game.mins == 0 { 1.5 } else { 0.5 };
        let raw_score =
            (100.0 * base + candidate_tier_bonus(index, games, &ranked) + discovery + novelty
                - negative_penalty
                - avoid_penalty)
                .clamp(1.0, 99.0);
        scored.push(Scored {
            index,
            raw_score,
            match_index: 0.0,
            percentile: 1,
            tier,
            play,
            session,
        });
    }
    sort_scored(&mut scored, games);
    assign_percentiles(&mut scored);
    (prepared, scored, ranked)
}

fn sort_scored(scored: &mut [Scored], games: &[Game]) {
    scored.sort_by(|left, right| {
        right
            .raw_score
            .total_cmp(&left.raw_score)
            .then_with(|| games[left.index].id.cmp(&games[right.index].id))
    });
}

fn assign_percentiles(scored: &mut [Scored]) {
    let mut sorted = scored
        .iter()
        .map(|entry| entry.raw_score)
        .collect::<Vec<_>>();
    sorted.sort_by(f64::total_cmp);
    let count = sorted.len();
    let mut start = 0;
    while start < count {
        let mut end = start + 1;
        while end < count && sorted[end] == sorted[start] {
            end += 1;
        }
        let match_index = (start as f64 + 0.5 * (end - start) as f64) / count as f64;
        for entry in scored
            .iter_mut()
            .filter(|entry| entry.raw_score == sorted[start])
        {
            entry.match_index = match_index;
            entry.percentile = (1.0 + 98.0 * match_index).round().clamp(1.0, 99.0) as u8;
        }
        start = end;
    }
}

fn family_key(game: &Game) -> String {
    if let Some(series) = game
        .general
        .as_ref()
        .and_then(|metadata| metadata.series.as_deref())
    {
        return series.trim().to_lowercase();
    }
    let base = game.name.split(':').next().unwrap_or(&game.name);
    let mut words = base
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if words.last().is_some_and(|word| {
        word.parse::<u8>().is_ok() || ["ii", "iii", "iv"].contains(&word.as_str())
    }) {
        words.pop();
    }
    words.join(" ")
}

fn retrieve(
    mut scored: Vec<Scored>,
    games: &[Game],
    prepared: &Prepared,
    ranked: &[RankedGame],
    semantic: &SemanticMap,
    filters: &Filters,
    config: &Config,
) -> Vec<Scored> {
    if !config.use_rerank || scored.len() < 2 {
        return scored;
    }
    let mut tail = scored.split_off(RAW_POOL.min(scored.len()));
    let indices = games
        .iter()
        .enumerate()
        .map(|(index, game)| (game.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let anchors = ranked
        .iter()
        .filter(|entry| entry.weight > 0.0)
        .filter_map(|entry| indices.get(entry.game.id.as_str()).copied())
        .chain(indices.get(filters.reference.as_str()).copied())
        .collect::<BTreeSet<_>>();
    let mut wanted = BTreeSet::new();
    for anchor in anchors {
        for edge in prepared.graph.neighbours(anchor) {
            wanted.insert(edge.other);
        }
        if config.use_semantic {
            for id in semantic.neighbours(&games[anchor].id) {
                if let Some(index) = indices.get(id.as_str()) {
                    wanted.insert(*index);
                }
            }
        }
    }
    let mut retrieved = Vec::new();
    let mut remaining = Vec::new();
    for entry in tail.drain(..) {
        if wanted.contains(&entry.index) && scored.len() + retrieved.len() < RERANK_POOL {
            retrieved.push(entry);
        } else {
            remaining.push(entry);
        }
    }
    retrieved.sort_by(|left, right| {
        right
            .raw_score
            .total_cmp(&left.raw_score)
            .then_with(|| games[left.index].id.cmp(&games[right.index].id))
    });
    scored.extend(retrieved);
    tail = remaining;
    sort_scored(&mut scored, games);
    let pool = scored;
    let relevance = match filters.curiosity.as_str() {
        "familiar" => 0.98,
        "surprising" => 0.88,
        _ if filters.mood != "all" || !filters.q.trim().is_empty() => 0.975,
        _ => 0.95,
    };
    let context = MmrContext {
        games,
        prepared,
        semantic,
        config,
        relevance,
    };
    let mut remaining = pool;
    let mut hand = vec![remaining.remove(0)];
    while !remaining.is_empty() && hand.len() < RERANK_HEAD {
        if let Some(position) = best_mmr(&remaining, &hand, &context, true) {
            hand.push(remaining.remove(position));
        } else {
            let position = best_mmr(&remaining, &hand, &context, false)
                .expect("nonempty MMR pool must have a fallback");
            hand.push(remaining.remove(position));
        }
    }
    sort_scored(&mut remaining, games);
    hand.extend(remaining);
    hand.extend(tail);
    hand
}

struct MmrContext<'a> {
    games: &'a [Game],
    prepared: &'a Prepared,
    semantic: &'a SemanticMap,
    config: &'a Config,
    relevance: f64,
}

fn best_mmr(
    remaining: &[Scored],
    hand: &[Scored],
    context: &MmrContext<'_>,
    constrained: bool,
) -> Option<usize> {
    let games = context.games;
    let prepared = context.prepared;
    let semantic = context.semantic;
    let config = context.config;
    let relevance = context.relevance;
    let mut best: Option<(usize, f64)> = None;
    for (position, candidate) in remaining.iter().enumerate() {
        if constrained && config.use_constraints && hand.len() < 4 {
            let established = hand.iter().any(|other| {
                other.tier.nearest.is_some()
                    || other.play.nearest.is_some()
                    || other.session.nearest.is_some()
            });
            let strongest_evidence = [
                candidate.tier.nearest.as_ref(),
                candidate.play.nearest.as_ref(),
                candidate.session.nearest.as_ref(),
            ]
            .into_iter()
            .flatten()
            .map(|entry| entry.similarity)
            .fold(0.0, f64::max);
            let sparse = candidate.tier.anchors_used < 2 && candidate.play.anchors_used < 2;
            let evidence_floor = if sparse || relevance <= 0.90 {
                0.08
            } else if relevance >= 0.98 {
                0.18
            } else {
                0.12
            };
            if established && strongest_evidence < evidence_floor {
                continue;
            }
            let family_clash = hand.iter().any(|other| {
                !family_key(&games[candidate.index]).is_empty()
                    && family_key(&games[candidate.index]) == family_key(&games[other.index])
            });
            let mechanic_count = hand
                .iter()
                .filter(|other| {
                    primary_trait(&prepared.features, candidate.index)
                        == primary_trait(&prepared.features, other.index)
                })
                .count();
            let near_duplicate = hand.iter().any(|other| {
                direct_similarity(
                    games,
                    prepared,
                    semantic,
                    config,
                    candidate.index,
                    other.index,
                )
                .0 >= 0.96
            });
            if family_clash || mechanic_count >= 2 || near_duplicate {
                continue;
            }
        }
        let redundancy = hand
            .iter()
            .map(|other| {
                let similarity = direct_similarity(
                    games,
                    prepared,
                    semantic,
                    config,
                    candidate.index,
                    other.index,
                )
                .0;
                if !family_key(&games[candidate.index]).is_empty()
                    && family_key(&games[candidate.index]) == family_key(&games[other.index])
                {
                    similarity.max(0.98)
                } else {
                    similarity
                }
            })
            .fold(0.0, f64::max);
        let value = relevance * candidate.match_index - (1.0 - relevance) * redundancy;
        if best.is_none_or(|(best_position, best_value)| {
            value > best_value
                || (value == best_value
                    && (remaining[best_position].raw_score < candidate.raw_score
                        || (remaining[best_position].raw_score == candidate.raw_score
                            && games[remaining[best_position].index].id
                                > games[candidate.index].id)))
        }) {
            best = Some((position, value));
        }
    }
    best.map(|(position, _)| position)
}

fn shared_labels(prepared: &Prepared, left: usize, right: usize) -> Vec<String> {
    prepared
        .features
        .shared(left, right)
        .into_iter()
        .take(3)
        .map(trait_label)
        .map(str::to_owned)
        .collect()
}

fn explanation(
    entry: &Scored,
    games: &[Game],
    prepared: &Prepared,
    filters: &Filters,
) -> (String, Vec<String>, Evidence, Option<String>) {
    let session_match = entry
        .session
        .nearest
        .as_ref()
        .filter(|_| !filters.reference.is_empty());
    let chosen = session_match
        .or(entry.tier.nearest.as_ref())
        .or(entry.play.nearest.as_ref());
    let Some(nearest) = chosen else {
        return (
            if entry.tier.anchors_used == 0 && entry.play.anchors_used == 0 {
                "Cold start: Bayesian community quality only. Rank games or import playtime for personal mechanic matches.".to_owned()
            } else {
                "Limited personal evidence; quality-led discovery rather than an invented match."
                    .to_owned()
            },
            Vec::new(),
            Evidence {
                level: "cold".to_owned(),
                summary: "No usable personal reference".to_owned(),
                shared: Vec::new(),
                path: None,
            },
            None,
        );
    };
    let anchor = nearest.anchor.index;
    let bridge = nearest.bridge.unwrap_or(anchor);
    let shared = shared_labels(prepared, bridge, entry.index);
    let anchor_game = &games[anchor];
    let mut ids = vec![anchor_game.id.clone()];
    if nearest.bridge.is_some() {
        ids.push(games[bridge].id.clone());
    }
    if session_match.is_none() {
        if let Some(tier) = &entry.tier.nearest {
            if tier.anchor.index != anchor {
                ids.push(games[tier.anchor.index].id.clone());
            }
        }
    }
    let mut text = if session_match.is_some() {
        format!("For this session, more like {}.", anchor_game.name)
    } else if let Some(tier) = &nearest.anchor.tier {
        if let Some((_, description)) =
            curated_relationship(&anchor_game.id, &games[entry.index].id)
        {
            format!(
                "{description}. Because you placed {} in {tier} tier.",
                anchor_game.name
            )
        } else {
            format!("Because you placed {} in {tier} tier.", anchor_game.name)
        }
    } else {
        format!(
            "Weak playtime evidence from {} ({}); playtime is not liking.",
            anchor_game.name,
            anchor_game.playtime()
        )
    };
    if let Some(bridge_index) = nearest.bridge {
        text.push_str(&format!(
            " Two-step link through {}.",
            games[bridge_index].name
        ));
    }
    if !shared.is_empty() {
        text.push_str(&format!(" Shared: {}.", shared.join(", ")));
    }
    if nearest.semantic_assist {
        text.push_str(" Public-description similarity adds bounded support.");
    }
    if !filters.avoid.is_empty() {
        text.push_str(" The temporary Less-like-this adjustment is applied.");
    }
    let path = if nearest.bridge.is_some() {
        Some(format!("Two-hop via {}", games[bridge].name))
    } else if nearest.semantic_assist {
        Some("Direct mechanics with semantic support".to_owned())
    } else {
        Some("Direct item evidence".to_owned())
    };
    let direct = nearest.bridge.is_none();
    let level = if nearest.anchor.tier.is_some()
        && entry.tier.anchors_used >= 2
        && nearest.similarity >= 0.45
        && direct
    {
        "high"
    } else if nearest.similarity >= 0.12 {
        "medium"
    } else {
        "low"
    };
    let evidence = Evidence {
        level: level.to_owned(),
        summary: if nearest.anchor.tier.is_some() {
            format!(
                "{} supporting ranked references",
                entry.tier.anchors_used.max(1)
            )
        } else {
            "Robust, weak playtime evidence".to_owned()
        },
        shared: shared.clone(),
        path,
    };
    let tradeoff = tradeoff(games, prepared, anchor, entry.index);
    (text, ids, evidence, tradeoff)
}

fn tradeoff(
    games: &[Game],
    prepared: &Prepared,
    anchor: usize,
    candidate: usize,
) -> Option<String> {
    let anchor_features = prepared.features.of(anchor);
    let candidate_features = prepared.features.of(candidate);
    if candidate_features.contains("challenging") && !anchor_features.contains("challenging") {
        return Some(format!("More demanding than {}.", games[anchor].name));
    }
    if candidate_features.contains("long_runs") && anchor_features.contains("quick") {
        return Some(format!("Longer runs than {}.", games[anchor].name));
    }
    if candidate_features.contains("quick") && anchor_features.contains("long_runs") {
        return Some(format!("Shorter runs than {}.", games[anchor].name));
    }
    let candidate_primary = primary_trait(&prepared.features, candidate);
    let anchor_primary = primary_trait(&prepared.features, anchor);
    if candidate_primary != anchor_primary {
        return Some(format!(
            "Different emphasis: {} rather than {}.",
            trait_label(candidate_primary),
            trait_label(anchor_primary)
        ));
    }
    None
}

fn materialize(
    scored: Vec<Scored>,
    games: &[Game],
    prepared: &Prepared,
    filters: &Filters,
) -> Vec<Recommendation> {
    scored
        .into_iter()
        .map(|entry| {
            let (reason, anchor_ids, evidence, tradeoff) =
                explanation(&entry, games, prepared, filters);
            Recommendation {
                game: games[entry.index].clone(),
                score: entry.raw_score.round().clamp(1.0, 99.0) as u8,
                reason,
                traits: prepared.features.of(entry.index).iter().copied().collect(),
                anchor_ids,
                percentile: Some(entry.percentile),
                evidence: Some(evidence),
                tradeoff,
                raw_score: entry.raw_score,
            }
        })
        .collect()
}

fn recommend_with(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
    semantic: &SemanticMap,
    config: &Config,
) -> Vec<Recommendation> {
    let (prepared, scored, ranked) = run(games, preferences, filters, snapshot, semantic, config);
    let scored = retrieve(scored, games, &prepared, &ranked, semantic, filters, config);
    materialize(scored, games, &prepared, filters)
}

pub fn recommend(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
) -> Vec<Recommendation> {
    recommend_with(
        games,
        preferences,
        filters,
        snapshot,
        semantic::production(),
        &Config::default(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn recommend_for_evaluation(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
    semantic: &SemanticMap,
    variant: EvaluationVariant,
) -> Vec<Recommendation> {
    let mut config = Config::default();
    let mut filters = filters.clone();
    match variant {
        EvaluationVariant::Full => {}
        EvaluationVariant::GeneralInformed => {
            config.use_semantic = false;
            config.use_graph = false;
            config.use_rerank = false;
            config.use_bridge_contrast = false;
        }
        EvaluationVariant::NoSemantic => config.use_semantic = false,
        EvaluationVariant::NoGraph => config.use_graph = false,
        EvaluationVariant::NoRerank => config.use_rerank = false,
        EvaluationVariant::NoConstraints => config.use_constraints = false,
        EvaluationVariant::NoPlaytime => config.use_playtime = false,
        EvaluationVariant::NoIdf => config.use_idf = false,
        EvaluationVariant::Familiar => filters.curiosity = "familiar".to_owned(),
        EvaluationVariant::Surprising => filters.curiosity = "surprising".to_owned(),
        EvaluationVariant::NoBridgeContrast => config.use_bridge_contrast = false,
    }
    recommend_with(games, preferences, &filters, snapshot, semantic, &config)
}

pub fn filter_library(
    mut recommendations: Vec<Recommendation>,
    preferences: &Preferences,
    filters: &Filters,
) -> Vec<Recommendation> {
    let query = normalise(&filters.q);
    recommendations.retain(|recommendation| {
        let game = &recommendation.game;
        let search =
            query.is_empty() || normalise(&format!("{} {}", game.name, game.why)).contains(&query);
        let play = match filters.play.as_str() {
            "unplayed" => game.mins == 0,
            "started" => game.mins > 0,
            "queue" => preferences.shortlist.contains(&game.id),
            _ => true,
        };
        search && play
    });
    match filters.sort.as_str() {
        "rating" => recommendations.sort_by(|left, right| {
            right
                .game
                .score
                .cmp(&left.game.score)
                .then_with(|| left.game.name.cmp(&right.game.name))
                .then_with(|| left.game.id.cmp(&right.game.id))
        }),
        "least" => recommendations.sort_by(|left, right| {
            left.game
                .mins
                .cmp(&right.game.mins)
                .then_with(|| right.raw_score.total_cmp(&left.raw_score))
                .then_with(|| left.game.id.cmp(&right.game.id))
        }),
        "name" => recommendations.sort_by(|left, right| {
            left.game
                .name
                .cmp(&right.game.name)
                .then_with(|| left.game.id.cmp(&right.game.id))
        }),
        _ => {}
    }
    recommendations
}

fn normalise(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric() || character.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn profile(games: &[Game], snapshot: &TierSnapshot) -> Profile {
    let anchors = ranked_games(games, snapshot)
        .into_iter()
        .filter(|entry| entry.weight > 0.0)
        .collect::<Vec<_>>();
    let mut totals = BTreeMap::<&'static str, f64>::new();
    for anchor in &anchors {
        for feature in traits(&anchor.game) {
            if [
                "action",
                "deckbuilder",
                "tactical",
                "shooter",
                "bullet",
                "strategy",
            ]
            .contains(&feature)
            {
                *totals.entry(feature).or_default() += anchor.weight;
            }
        }
    }
    let maximum = totals.values().copied().fold(1.0, f64::max);
    let mut leanings = totals
        .into_iter()
        .map(|(name, value)| {
            (
                trait_label(name).to_owned(),
                (value / maximum * 100.0) as u8,
            )
        })
        .collect::<Vec<_>>();
    leanings.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    leanings.truncate(4);
    Profile {
        anchors: anchors
            .into_iter()
            .take(5)
            .map(|mut entry| {
                entry.weight = (entry.weight * 1.0e12).round() / 1.0e12;
                entry
            })
            .collect(),
        leanings,
    }
}

#[allow(dead_code)]
pub fn neighbourhoods(games: &[Game], snapshot: &TierSnapshot) -> Vec<Neighbourhood> {
    let config = Config::default();
    let semantic = semantic::production();
    let prepared = prepare(games, semantic, &config);
    ranked_games(games, snapshot)
        .into_iter()
        .filter(|entry| entry.weight > 0.0)
        .take(3)
        .filter_map(|entry| {
            let anchor = games.iter().position(|game| game.id == entry.game.id)?;
            let neighbours = prepared
                .graph
                .neighbours(anchor)
                .iter()
                .take(3)
                .map(|edge| Neighbour {
                    id: games[edge.other].id.clone(),
                    name: games[edge.other].name.clone(),
                    shared: shared_labels(&prepared, anchor, edge.other),
                    semantic: semantic
                        .neighbours(&games[anchor].id)
                        .contains(&games[edge.other].id),
                })
                .collect::<Vec<_>>();
            (!neighbours.is_empty()).then_some(Neighbourhood {
                anchor_id: entry.game.id,
                anchor_name: entry.game.name,
                tier: entry.tier,
                neighbours,
            })
        })
        .collect()
}

fn contrast_with(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
    semantic: &SemanticMap,
    config: &Config,
) -> Option<Recommendation> {
    let prepared = prepare(games, semantic, config);
    let ranked = ranked_games(games, snapshot);
    let indices = games
        .iter()
        .enumerate()
        .map(|(index, game)| (game.id.as_str(), index))
        .collect::<HashMap<_, _>>();
    let anchors = ranked
        .iter()
        .filter(|entry| entry.weight > 0.0)
        .filter_map(|entry| indices.get(entry.game.id.as_str()).copied())
        .collect::<Vec<_>>();
    let mut choices = Vec::new();
    for (index, game) in games.iter().enumerate() {
        if !eligible(game, preferences, filters)
            || ranked.iter().any(|entry| entry.game.id == game.id)
        {
            continue;
        }
        let mut best: Option<(f64, usize, Vec<&'static str>)> = None;
        for anchor in &anchors {
            let similarity =
                direct_similarity(games, &prepared, semantic, config, *anchor, index).0;
            let shared = prepared.features.shared(*anchor, index);
            if best
                .as_ref()
                .is_none_or(|(score, _, _)| similarity > *score)
            {
                best = Some((similarity, *anchor, shared));
            }
        }
        let Some((closest, anchor, shared)) = best else {
            continue;
        };
        let novelty = prepared
            .features
            .of(index)
            .iter()
            .filter(|feature| {
                anchors
                    .iter()
                    .all(|anchor| !prepared.features.of(*anchor).contains(**feature))
            })
            .map(|feature| feature_weight(feature))
            .sum::<f64>()
            .min(12.0)
            / 12.0;
        let quality = prepared.quality[index];
        let raw_score = if config.use_bridge_contrast {
            let bridge = shared
                .iter()
                .copied()
                .filter(|feature| feature_weight(feature) >= 0.40)
                .take(2)
                .collect::<Vec<_>>();
            let different = primary_trait(&prepared.features, index)
                != primary_trait(&prepared.features, anchor)
                || prepared.features.of(index).contains("challenging")
                    != prepared.features.of(anchor).contains("challenging")
                || prepared.features.of(index).contains("quick")
                    != prepared.features.of(anchor).contains("quick")
                || novelty > 0.0;
            if bridge.is_empty() || !different || !(0.08..=0.72).contains(&closest) {
                continue;
            }
            let bridge_fit = (1.0 - (closest - 0.40).abs() / 0.40).clamp(0.0, 1.0);
            100.0 * (0.45 * quality + 0.35 * bridge_fit + 0.20 * novelty)
        } else {
            100.0
                * ((1.0 - closest) * 0.60
                    + quality * 0.24
                    + novelty * 0.12
                    + if game.mins == 0 { 0.03 } else { 0.0 })
        }
        .clamp(1.0, 99.0);
        let shared_text = shared
            .iter()
            .filter(|feature| feature_weight(feature) >= 0.40)
            .take(2)
            .map(|feature| trait_label(feature))
            .collect::<Vec<_>>()
            .join(", ");
        let anchor_tier = ranked
            .iter()
            .find(|entry| entry.game.id == games[anchor].id)
            .map(|entry| entry.tier.as_str())
            .unwrap_or("ranked");
        let reason = if config.use_bridge_contrast {
            format!(
                "A connected change of pace from {anchor_tier}-tier {}: shared {}. {}",
                games[anchor].name, shared_text, game.why
            )
        } else {
            format!(
                "{} Minimal overlap with your ranked profile makes this an unbridged contrast.",
                game.why
            )
        };
        let evidence = Evidence {
            level: "medium".to_owned(),
            summary: if config.use_bridge_contrast {
                "Explicit mechanic bridge plus a meaningful difference".to_owned()
            } else {
                "Maximum-distance contrast ablation".to_owned()
            },
            shared: shared
                .iter()
                .map(|feature| trait_label(feature).to_owned())
                .collect(),
            path: Some(format!(
                "Contrast from {anchor_tier}-tier {}",
                games[anchor].name
            )),
        };
        choices.push(Recommendation {
            game: game.clone(),
            score: raw_score.round() as u8,
            reason,
            traits: prepared.features.of(index).iter().copied().collect(),
            anchor_ids: vec![games[anchor].id.clone()],
            percentile: None,
            evidence: Some(evidence),
            tradeoff: tradeoff(games, &prepared, anchor, index),
            raw_score,
        });
    }
    choices.sort_by(|left, right| {
        right
            .raw_score
            .total_cmp(&left.raw_score)
            .then_with(|| left.game.id.cmp(&right.game.id))
    });
    choices.into_iter().next()
}

pub fn contrast(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
) -> Option<Recommendation> {
    contrast_with(
        games,
        preferences,
        filters,
        snapshot,
        semantic::production(),
        &Config::default(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
pub fn contrast_for_evaluation(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
    semantic: &SemanticMap,
    variant: EvaluationVariant,
) -> Option<Recommendation> {
    let mut config = Config::default();
    match variant {
        EvaluationVariant::GeneralInformed | EvaluationVariant::NoBridgeContrast => {
            config.use_semantic = false;
            config.use_graph = false;
            config.use_bridge_contrast = false;
        }
        EvaluationVariant::NoSemantic => config.use_semantic = false,
        EvaluationVariant::NoGraph => config.use_graph = false,
        EvaluationVariant::NoPlaytime => config.use_playtime = false,
        EvaluationVariant::NoIdf => config.use_idf = false,
        _ => {}
    }
    let mut filters = filters.clone();
    if matches!(variant, EvaluationVariant::Familiar) {
        filters.curiosity = "familiar".to_owned();
    }
    if matches!(variant, EvaluationVariant::Surprising) {
        filters.curiosity = "surprising".to_owned();
    }
    contrast_with(games, preferences, &filters, snapshot, semantic, &config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engagement_is_robust_bounded_and_zero_when_unplayed() {
        assert_eq!(engagement(0.0, 4.0), 0.0);
        assert_eq!(engagement(1.0, 0.0), engagement(1.0, 0.0));
        assert!(engagement(100_000.0, 0.1).is_finite());
        for hours in [0.01, 0.2, 1.0, 10.0, 100_000.0] {
            assert!((0.0..=0.95).contains(&engagement(hours, 4.0)));
        }
        assert!(engagement(8.0, 4.0) > engagement(0.2, 4.0));
    }

    #[test]
    fn low_review_quality_is_shrunk_toward_the_library_prior() {
        let make = |id: &str, positive: u8, reviews: u64| Game {
            id: id.to_owned(),
            name: id.to_owned(),
            mins: 0,
            group: "core".to_owned(),
            why: "Synthetic deckbuilding turns and upgrades.".to_owned(),
            tags: vec!["Roguelite".to_owned()],
            score: Some(positive),
            positive: Some(positive),
            reviews: Some(reviews),
            release: None,
            general: None,
        };
        let games = vec![
            make("a", 80, 1000),
            make("b", 90, 1000),
            make("low", 100, 1),
        ];
        let quality = qualities(&games);
        assert!(quality[2] < 0.90);
        assert!(quality[2] > 0.80);
    }
}
