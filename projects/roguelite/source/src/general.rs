use crate::model::{Filters, Game, Preferences, Profile, RankedGame, Recommendation};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const NON_GAME_IDS: &[&str] = &["1281930", "431960", "993090"];
const NON_GAME_GENRES: &[&str] = &[
    "utilities",
    "software",
    "software training",
    "game development",
    "animation & modeling",
    "design & illustration",
    "video production",
    "audio production",
    "web publishing",
    "photo editing",
    "accounting",
];
const EPSILON: f64 = 1.0e-12;
const MMR_HEAD: usize = 25;

type Vector = Vec<(usize, f64)>;

#[derive(Clone)]
struct Config {
    max_log_ratio: f64,
    max_engagement_confidence: f64,
    tag_saturation: f64,
    tag_length_norm: f64,
    genre_weight: f64,
    quality_prior_reviews: f64,
    series_anchor_cap: f64,
    profile_weight: f64,
    quality_weight: f64,
    mmr_relevance: f64,
    mmr_pool: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_log_ratio: 4.0,
            max_engagement_confidence: 0.95,
            tag_saturation: 0.05,
            tag_length_norm: 0.25,
            genre_weight: 0.15,
            quality_prior_reviews: 200.0,
            series_anchor_cap: 1.5,
            // Strong, specific nearest references should not be flattened by
            // broad library-wide genres; the profile remains a 35% signal.
            profile_weight: 0.35,
            quality_weight: 0.15,
            mmr_relevance: 0.875,
            mmr_pool: 40,
        }
    }
}

#[derive(Default)]
struct RawFeatures {
    tags: BTreeMap<String, u64>,
    genres: BTreeSet<String>,
}

struct Prepared {
    playable: Vec<bool>,
    vectors: Vec<Vector>,
    reliability: Vec<f64>,
    typical_hours: Vec<f64>,
    quality: Vec<f64>,
    feature_names: Vec<String>,
    normalized_titles: Vec<String>,
}

#[derive(Clone)]
struct Anchor {
    index: usize,
    weight: f64,
    reference_weight: f64,
}

struct UserProfile {
    anchors: Vec<Anchor>,
    vector: Vector,
    confidence: f64,
}

#[derive(Clone)]
struct Reference {
    anchor: usize,
    shared: Vec<usize>,
}

#[derive(Clone)]
struct Scored {
    index: usize,
    raw_score: f64,
    match_index: f64,
    percentile: u8,
    quality: f64,
    profile_affinity: f64,
    profile_tags: Vec<usize>,
    reference: Option<Reference>,
}

fn canonical(value: &str) -> String {
    let lower = value
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    match lower.as_str() {
        "deckbuilding" | "deckbuilder" | "deck-building" | "deck building" => {
            "deckbuilder".to_owned()
        }
        "co-op" | "coop" | "co operative" | "cooperative" | "online co-op" | "online coop"
        | "local co-op" | "local coop" => "co-op".to_owned(),
        "single player" | "single-player" | "singleplayer" => "singleplayer".to_owned(),
        "multi-player" | "multiplayer" => "multiplayer".to_owned(),
        "open-world" | "open world" => "open world".to_owned(),
        "story-rich" | "story rich" => "story rich".to_owned(),
        "rogue-like" | "roguelike" | "rogue-lite" | "roguelite" => "roguelite".to_owned(),
        "short game" | "short" => "short".to_owned(),
        _ => lower,
    }
}

fn display_feature(value: &str) -> String {
    match value {
        "co-op" => "Co-op".to_owned(),
        "deckbuilder" => "Deckbuilder".to_owned(),
        "rpg" | "jrpg" | "crpg" => value.to_uppercase(),
        "fps" => "FPS".to_owned(),
        "2d" => "2D".to_owned(),
        "3d" => "3D".to_owned(),
        _ => value
            .split_whitespace()
            .map(|word| {
                let mut chars = word.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn normalized_title(name: &str) -> String {
    name.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn genres(game: &Game) -> Vec<String> {
    if let Some(metadata) = &game.general {
        return metadata.genres.clone();
    }
    game.why
        .split(',')
        .map(str::trim)
        .filter(|genre| !genre.is_empty())
        .map(str::to_owned)
        .collect()
}

fn playable(game: &Game) -> bool {
    if NON_GAME_IDS.contains(&game.id.as_str()) {
        return false;
    }
    let name = game.name.trim().to_lowercase();
    if name.ends_with(" demo")
        || name.contains(" demo ver")
        || name.contains("public test")
        || name.contains("playtest")
        || name.ends_with(" test branch")
        || name.ends_with(" - unstable")
    {
        return false;
    }
    !genres(game)
        .iter()
        .any(|genre| NON_GAME_GENRES.contains(&genre.trim().to_lowercase().as_str()))
}

fn raw_features(game: &Game) -> RawFeatures {
    let mut raw = RawFeatures::default();
    if let Some(metadata) = &game.general {
        for tag in &metadata.tag_votes {
            let name = canonical(&tag.name);
            if !name.is_empty() {
                let votes = raw.tags.entry(name).or_insert(0);
                *votes = (*votes).max(tag.votes);
            }
        }
        raw.genres = metadata
            .genres
            .iter()
            .map(|genre| canonical(genre))
            .filter(|genre| !genre.is_empty())
            .collect();
    } else {
        for tag in &game.tags {
            let name = canonical(tag);
            if !name.is_empty() {
                raw.tags.entry(name).or_insert(1);
            }
        }
        raw.genres = genres(game)
            .iter()
            .map(|genre| canonical(genre))
            .filter(|genre| !genre.is_empty())
            .collect();
    }
    raw
}

fn normalize(mut vector: Vector) -> Vector {
    vector.retain(|(_, value)| value.is_finite() && *value > EPSILON);
    vector.sort_by_key(|(feature, _)| *feature);
    let norm = vector
        .iter()
        .map(|(_, value)| value * value)
        .sum::<f64>()
        .sqrt();
    if norm <= EPSILON {
        return Vec::new();
    }
    for (_, value) in &mut vector {
        *value /= norm;
    }
    vector
}

fn dot(left: &Vector, right: &Vector) -> f64 {
    let mut a = 0;
    let mut b = 0;
    let mut result = 0.0;
    while a < left.len() && b < right.len() {
        match left[a].0.cmp(&right[b].0) {
            Ordering::Less => a += 1,
            Ordering::Greater => b += 1,
            Ordering::Equal => {
                result += left[a].1 * right[b].1;
                a += 1;
                b += 1;
            }
        }
    }
    if result.is_finite() {
        result.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn vector_norm(vector: &Vector) -> f64 {
    vector
        .iter()
        .map(|(_, value)| value * value)
        .sum::<f64>()
        .sqrt()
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

fn facet(feature: &str) -> &str {
    match feature {
        "deckbuilder" | "card game" | "card battler" => "cards",
        "co-op"
        | "multiplayer"
        | "local multiplayer"
        | "online multiplayer"
        | "massively multiplayer" => "multiplayer-group",
        "rpg" | "action rpg" | "jrpg" | "crpg" => "rpg-group",
        "fps" | "first-person" => "first-person-combat",
        "platformer" | "2d platformer" | "3d platformer" => "platformer-group",
        "roguelite" | "action roguelike" => "roguelite-group",
        "open world" | "open world survival craft" => "open-world-group",
        _ => feature,
    }
}

fn prepare(games: &[Game], config: &Config) -> Prepared {
    let playable_games = games.iter().map(playable).collect::<Vec<_>>();
    let raw = games
        .iter()
        .zip(&playable_games)
        .map(|(game, playable)| {
            if *playable {
                raw_features(game)
            } else {
                RawFeatures::default()
            }
        })
        .collect::<Vec<_>>();
    let corpus_size = playable_games.iter().filter(|playable| **playable).count();

    let mut document_frequency = BTreeMap::<String, usize>::new();
    for features in &raw {
        let unique = features
            .tags
            .keys()
            .chain(features.genres.iter())
            .collect::<BTreeSet<_>>();
        for feature in unique {
            *document_frequency.entry(feature.clone()).or_insert(0) += 1;
        }
    }
    let feature_ids = document_frequency
        .keys()
        .enumerate()
        .map(|(index, name)| (name.clone(), index))
        .collect::<BTreeMap<_, _>>();
    let feature_names = document_frequency.keys().cloned().collect::<Vec<_>>();
    let idf = document_frequency
        .iter()
        .map(|(name, frequency)| {
            let n = corpus_size as f64;
            let df = *frequency as f64;
            (name.clone(), (1.0 + (n - df + 0.5) / (df + 0.5)).ln())
        })
        .collect::<HashMap<_, _>>();
    let average_tag_count = median(
        raw.iter()
            .filter(|features| !features.tags.is_empty())
            .map(|features| features.tags.len() as f64)
            .collect(),
    )
    .unwrap_or(1.0);

    let mut vectors = vec![Vec::new(); games.len()];
    let mut reliability = vec![0.0; games.len()];
    for (index, features) in raw.iter().enumerate() {
        if !playable_games[index] {
            continue;
        }
        let total_votes = features.tags.values().sum::<u64>() as f64;
        let mut sorted_tags = features.tags.iter().collect::<Vec<_>>();
        sorted_tags.sort_by(|(name_a, votes_a), (name_b, votes_b)| {
            votes_b.cmp(votes_a).then_with(|| name_a.cmp(name_b))
        });
        let length_norm = 1.0 - config.tag_length_norm
            + config.tag_length_norm * features.tags.len() as f64 / average_tag_count.max(1.0);
        let mut tag_vector = Vec::new();
        if total_votes > 0.0 {
            for (rank, (name, votes)) in sorted_tags.into_iter().enumerate() {
                let probability = *votes as f64 / total_votes;
                let adjusted = probability / length_norm;
                let saturation = adjusted / (config.tag_saturation + adjusted);
                let rank_strength = 0.85 + 0.15 / (rank as f64 + 1.0).sqrt();
                tag_vector.push((feature_ids[name], idf[name] * saturation * rank_strength));
            }
        }
        let tag_vector = normalize(tag_vector);
        let genre_vector = normalize(
            features
                .genres
                .iter()
                .map(|name| {
                    (
                        feature_ids[name],
                        idf[name] / features.genres.len().max(1) as f64,
                    )
                })
                .collect(),
        );
        let mut combined = BTreeMap::<usize, f64>::new();
        for (feature, value) in tag_vector {
            *combined.entry(feature).or_insert(0.0) += (1.0 - config.genre_weight) * value;
        }
        for (feature, value) in genre_vector {
            *combined.entry(feature).or_insert(0.0) += config.genre_weight * value;
        }
        let mut facet_counts = HashMap::<&str, usize>::new();
        for feature in combined.keys() {
            *facet_counts
                .entry(facet(&feature_names[*feature]))
                .or_insert(0) += 1;
        }
        vectors[index] = normalize(
            combined
                .into_iter()
                .map(|(feature, value)| {
                    let count = facet_counts[facet(&feature_names[feature])];
                    (feature, value / (count as f64).sqrt())
                })
                .collect(),
        );
        let vote_reliability = total_votes / (total_votes + 200.0);
        reliability[index] = vote_reliability.max(if features.genres.is_empty() {
            0.0
        } else {
            0.25
        });
    }

    let global_typical = median(
        games
            .iter()
            .zip(&playable_games)
            .filter_map(|(game, playable)| {
                if *playable {
                    game.general
                        .as_ref()
                        .and_then(|metadata| metadata.median_mins)
                        .filter(|minutes| *minutes > 0)
                        .map(|minutes| minutes as f64 / 60.0)
                } else {
                    None
                }
            })
            .collect(),
    )
    .unwrap_or(4.0);
    let mut genre_medians = BTreeMap::<String, Vec<f64>>::new();
    for (index, features) in raw.iter().enumerate() {
        let Some(metadata) = &games[index].general else {
            continue;
        };
        let Some(minutes) = metadata.median_mins.filter(|minutes| *minutes > 0) else {
            continue;
        };
        for genre in &features.genres {
            genre_medians
                .entry(genre.clone())
                .or_default()
                .push(minutes as f64 / 60.0);
        }
    }
    let genre_medians = genre_medians
        .into_iter()
        .map(|(genre, values)| {
            let enough = values.len() >= 8;
            (
                genre,
                median(values).filter(|_| enough).unwrap_or(global_typical),
            )
        })
        .collect::<HashMap<_, _>>();
    let typical_hours = games
        .iter()
        .zip(&raw)
        .zip(&playable_games)
        .map(|((game, features), playable)| {
            if !playable {
                return global_typical;
            }
            if let Some(minutes) = game
                .general
                .as_ref()
                .and_then(|metadata| metadata.median_mins)
                .filter(|minutes| *minutes > 0)
            {
                return minutes as f64 / 60.0;
            }
            if features.genres.is_empty() {
                global_typical
            } else {
                let log_mean = features
                    .genres
                    .iter()
                    .map(|genre| {
                        genre_medians
                            .get(genre)
                            .copied()
                            .unwrap_or(global_typical)
                            .ln()
                    })
                    .sum::<f64>()
                    / features.genres.len() as f64;
                log_mean.exp()
            }
        })
        .collect::<Vec<_>>();

    let counts = games.iter().map(review_counts).collect::<Vec<_>>();
    let quality_prior = median(
        counts
            .iter()
            .zip(&playable_games)
            .filter_map(|(counts, playable)| {
                if !*playable {
                    return None;
                }
                counts.and_then(|(positive, negative)| {
                    (positive + negative >= 20.0).then_some(positive / (positive + negative))
                })
            })
            .collect(),
    )
    .unwrap_or(0.5);
    let quality = counts
        .iter()
        .map(|counts| {
            counts.map_or(quality_prior, |(positive, negative)| {
                (positive + config.quality_prior_reviews * quality_prior)
                    / (positive + negative + config.quality_prior_reviews)
            })
        })
        .collect();

    Prepared {
        playable: playable_games,
        vectors,
        reliability,
        typical_hours,
        quality,
        feature_names,
        normalized_titles: games
            .iter()
            .map(|game| normalized_title(&game.name))
            .collect(),
    }
}

fn engagement(hours: f64, typical: f64, config: &Config) -> f64 {
    if hours <= 0.0 {
        return 0.0;
    }
    let log_ratio = ((hours + 0.5) / (typical.max(0.0) + 0.5))
        .ln()
        .clamp(-config.max_log_ratio, config.max_log_ratio);
    let preference = 1.0 / (1.0 + (-log_ratio / 2.0).exp());
    let confidence = (hours / (hours + 2.0)).min(config.max_engagement_confidence);
    preference * confidence
}

fn build_profile(
    games: &[Game],
    prepared: &Prepared,
    preferences: &Preferences,
    config: &Config,
) -> UserProfile {
    let mut anchors = games
        .iter()
        .enumerate()
        .filter_map(|(index, game)| {
            if !prepared.playable[index]
                || game.mins == 0
                || prepared.vectors[index].is_empty()
                || preferences.dismissed.contains(&game.id)
            {
                return None;
            }
            let weight = engagement(game.hours(), prepared.typical_hours[index], config)
                * prepared.reliability[index];
            (weight > 0.0).then_some(Anchor {
                index,
                weight,
                reference_weight: weight,
            })
        })
        .collect::<Vec<_>>();

    let mut series_sums = HashMap::<&str, f64>::new();
    let mut title_sums = HashMap::<&str, f64>::new();
    for anchor in &anchors {
        if let Some(series) = games[anchor.index]
            .general
            .as_ref()
            .and_then(|metadata| metadata.series.as_deref())
        {
            *series_sums.entry(series).or_insert(0.0) += anchor.weight;
        }
        *title_sums
            .entry(&prepared.normalized_titles[anchor.index])
            .or_insert(0.0) += anchor.weight;
    }
    for anchor in &mut anchors {
        let series_scale = games[anchor.index]
            .general
            .as_ref()
            .and_then(|metadata| metadata.series.as_deref())
            .map(|series| (config.series_anchor_cap / series_sums[series]).min(1.0))
            .unwrap_or(1.0);
        let title_scale =
            (1.0 / title_sums[prepared.normalized_titles[anchor.index].as_str()]).min(1.0);
        anchor.weight *= series_scale * title_scale;
    }

    let mut profile = BTreeMap::<usize, f64>::new();
    for anchor in &anchors {
        for (feature, value) in &prepared.vectors[anchor.index] {
            *profile.entry(*feature).or_insert(0.0) += anchor.weight * value;
        }
    }
    let total = anchors.iter().map(|anchor| anchor.weight).sum::<f64>();
    UserProfile {
        anchors,
        vector: profile.into_iter().collect(),
        confidence: 1.0 - (-total / 4.0).exp(),
    }
}

fn subtract_anchor(profile: &Vector, candidate: &Vector, weight: f64) -> Vector {
    if weight <= 0.0 {
        return profile.clone();
    }
    let mut values = profile.iter().copied().collect::<BTreeMap<_, _>>();
    for (feature, value) in candidate {
        let adjusted = values.get(feature).copied().unwrap_or(0.0) - weight * value;
        if adjusted > EPSILON {
            values.insert(*feature, adjusted);
        } else {
            values.remove(feature);
        }
    }
    values.into_iter().collect()
}

fn contributions(candidate: &Vector, other: &Vector, take: usize) -> (f64, Vec<usize>) {
    let mut terms = Vec::new();
    let mut a = 0;
    let mut b = 0;
    let mut total = 0.0;
    while a < candidate.len() && b < other.len() {
        match candidate[a].0.cmp(&other[b].0) {
            Ordering::Less => a += 1,
            Ordering::Greater => b += 1,
            Ordering::Equal => {
                let value = candidate[a].1 * other[b].1;
                if value > EPSILON {
                    terms.push((candidate[a].0, value));
                    total += value;
                }
                a += 1;
                b += 1;
            }
        }
    }
    terms.sort_by(|(feature_a, value_a), (feature_b, value_b)| {
        value_b
            .total_cmp(value_a)
            .then_with(|| feature_a.cmp(feature_b))
    });
    (
        total,
        terms
            .into_iter()
            .take(take)
            .map(|(feature, _)| feature)
            .collect(),
    )
}

fn affinity(
    candidate: usize,
    games: &[Game],
    prepared: &Prepared,
    profile: &UserProfile,
    config: &Config,
) -> (f64, f64, f64, Vec<usize>, Option<Reference>) {
    let anchor_weight = profile
        .anchors
        .iter()
        .find(|anchor| anchor.index == candidate)
        .map(|anchor| anchor.weight)
        .unwrap_or(0.0);
    let without_self =
        subtract_anchor(&profile.vector, &prepared.vectors[candidate], anchor_weight);
    let norm = vector_norm(&without_self);
    let (profile_dot, profile_tags) = contributions(&prepared.vectors[candidate], &without_self, 2);
    let profile_affinity = if norm > EPSILON {
        (profile_dot / norm).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut best: Option<(f64, usize)> = None;
    for anchor in &profile.anchors {
        if anchor.index == candidate {
            continue;
        }
        let similarity = dot(
            &prepared.vectors[candidate],
            &prepared.vectors[anchor.index],
        );
        let supported_similarity = similarity * anchor.reference_weight.sqrt();
        if best.is_none_or(|(best_support, best_index)| {
            supported_similarity > best_support
                || (supported_similarity == best_support
                    && games[anchor.index].id < games[best_index].id)
        }) {
            best = Some((supported_similarity, anchor.index));
        }
    }
    let reference = best.and_then(|(similarity, anchor)| {
        if similarity <= EPSILON {
            return None;
        }
        let (_, shared) = contributions(&prepared.vectors[candidate], &prepared.vectors[anchor], 3);
        Some(Reference { anchor, shared })
    });
    let reference_affinity = best.map_or(0.0, |(similarity, _)| similarity);
    let raw = config.profile_weight * profile_affinity
        + (1.0 - config.profile_weight) * reference_affinity;
    (
        raw,
        profile_affinity,
        reference_affinity,
        profile_tags,
        reference,
    )
}

fn base_indices(
    games: &[Game],
    prepared: &Prepared,
    preferences: &Preferences,
    cap: f64,
) -> Vec<usize> {
    games
        .iter()
        .enumerate()
        .filter_map(|(index, game)| {
            (prepared.playable[index]
                && game.hours() < cap
                && !preferences.dismissed.contains(&game.id)
                && !preferences.completed.contains(&game.id))
            .then_some(index)
        })
        .collect()
}

fn score_base(
    games: &[Game],
    prepared: &Prepared,
    profile: &UserProfile,
    preferences: &Preferences,
    cap: f64,
    config: &Config,
) -> Vec<Scored> {
    let indices = base_indices(games, prepared, preferences, cap);
    let affinities = indices
        .iter()
        .map(|index| affinity(*index, games, prepared, profile, config))
        .collect::<Vec<_>>();
    let neutral_affinity = median(
        indices
            .iter()
            .zip(&affinities)
            .filter_map(|(index, affinity)| {
                (prepared.reliability[*index] >= 0.5 && !prepared.vectors[*index].is_empty())
                    .then_some(affinity.0)
            })
            .collect(),
    )
    .unwrap_or(0.0);

    let mut scored = indices
        .iter()
        .zip(affinities)
        .map(
            |(
                index,
                (raw_affinity, profile_affinity, _reference_affinity, profile_tags, reference),
            )| {
                let index = *index;
                let reliability = prepared.reliability[index];
                let personal_affinity =
                    reliability * raw_affinity + (1.0 - reliability) * neutral_affinity;
                let quality = prepared.quality[index];
                let score = (1.0 - profile.confidence) * quality
                    + profile.confidence
                        * ((1.0 - config.quality_weight) * personal_affinity
                            + config.quality_weight * quality);
                Scored {
                    index,
                    raw_score: (score * 100.0).clamp(0.0, 100.0),
                    match_index: 0.0,
                    percentile: 1,
                    quality,
                    profile_affinity,
                    profile_tags,
                    reference,
                }
            },
        )
        .collect::<Vec<_>>();
    scored.sort_by(|left, right| {
        right
            .raw_score
            .total_cmp(&left.raw_score)
            .then_with(|| games[left.index].id.cmp(&games[right.index].id))
    });
    let mut seen_titles = HashSet::new();
    scored.retain(|entry| {
        let title = &prepared.normalized_titles[entry.index];
        if title.is_empty() {
            true
        } else {
            seen_titles.insert(title.clone())
        }
    });

    let ascending = scored
        .iter()
        .map(|entry| entry.raw_score)
        .collect::<Vec<_>>();
    let count = ascending.len();
    let mut sorted = ascending;
    sorted.sort_by(f64::total_cmp);
    let mut start = 0;
    while start < count {
        let mut end = start + 1;
        while end < count && sorted[end] == sorted[start] {
            end += 1;
        }
        let percentile =
            ((start as f64 + 0.5 * (end - start) as f64) / count as f64).clamp(0.0, 1.0);
        for entry in scored
            .iter_mut()
            .filter(|entry| entry.raw_score == sorted[start])
        {
            entry.match_index = percentile;
            entry.percentile = (1.0 + 98.0 * percentile).round().clamp(1.0, 99.0) as u8;
        }
        start = end;
    }
    scored
}

fn feature_list(prepared: &Prepared, features: &[usize]) -> String {
    features
        .iter()
        .map(|feature| display_feature(&prepared.feature_names[*feature]))
        .collect::<Vec<_>>()
        .join(", ")
}

fn anchor_hours(game: &Game) -> String {
    if game.mins < 60 {
        format!("{} min", game.mins)
    } else {
        format!("{:.1} h", game.hours())
    }
}

fn explanation(
    entry: &Scored,
    games: &[Game],
    prepared: &Prepared,
    profile: &UserProfile,
) -> (String, Vec<String>) {
    if let Some(reference) = &entry.reference {
        let anchor = &games[reference.anchor];
        let shared = feature_list(prepared, &reference.shared);
        let mut text = String::new();
        if entry.profile_affinity > EPSILON && !entry.profile_tags.is_empty() {
            text.push_str(&format!(
                "Profile: {}. ",
                feature_list(prepared, &entry.profile_tags)
            ));
        }
        text.push_str(&format!(
            "Nearest: {} ({}); shared: {}.",
            anchor.name,
            anchor_hours(anchor),
            shared
        ));
        return (text, vec![anchor.id.clone()]);
    }
    if entry.profile_affinity > EPSILON && !entry.profile_tags.is_empty() {
        return (
            format!(
                "Broader profile support: {}; no single played reference.",
                feature_list(prepared, &entry.profile_tags)
            ),
            Vec::new(),
        );
    }
    if profile.confidence <= EPSILON {
        return (
            "Library cold start: ranked by shrunk community quality.".to_owned(),
            Vec::new(),
        );
    }
    (
        "No played-game reference; sparse-metadata quality discovery.".to_owned(),
        Vec::new(),
    )
}

fn canonical_features(prepared: &Prepared, index: usize) -> HashSet<&str> {
    prepared.vectors[index]
        .iter()
        .map(|(feature, _)| prepared.feature_names[*feature].as_str())
        .collect()
}

fn visible(
    games: &[Game],
    prepared: &Prepared,
    preferences: &Preferences,
    filters: &Filters,
    entry: &Scored,
) -> bool {
    let game = &games[entry.index];
    let query = filters.q.trim().to_lowercase();
    if !query.is_empty() {
        let text = format!("{} {}", game.name, game.tags.join(" ")).to_lowercase();
        let canonical_query = canonical(&query);
        let alias_match =
            canonical_features(prepared, entry.index).contains(canonical_query.as_str());
        if !text.contains(&query) && !alias_match {
            return false;
        }
    }
    if filters.mood != "all" {
        let mut mood = canonical(&filters.mood);
        if mood == "quick" {
            mood = "short".to_owned();
        }
        let features = canonical_features(prepared, entry.index);
        let mood_match = if mood == "rpg" {
            features.iter().any(|feature| feature.contains("rpg"))
        } else {
            features.contains(mood.as_str())
        };
        if !mood_match {
            return false;
        }
    }
    match filters.play.as_str() {
        "unplayed" if game.mins > 0 => false,
        "started" if game.mins == 0 => false,
        "queue" if !preferences.shortlist.contains(&game.id) => false,
        _ => true,
    }
}

fn series_of(games: &[Game], index: usize) -> Option<&str> {
    games[index]
        .general
        .as_ref()
        .and_then(|metadata| metadata.series.as_deref())
}

fn diversify(
    mut ranked: Vec<Scored>,
    games: &[Game],
    prepared: &Prepared,
    profile: &UserProfile,
    filters: &Filters,
    config: &Config,
) -> Vec<Scored> {
    if ranked.len() < 2 || config.mmr_relevance >= 1.0 {
        return ranked;
    }
    let pool_size = config.mmr_pool.min(ranked.len());
    let head_size = MMR_HEAD.min(pool_size);
    let tail = ranked.split_off(pool_size);
    let mut remaining = ranked;
    let mut selected = vec![remaining.remove(0)];
    let enough_references = selected
        .iter()
        .chain(remaining.iter())
        .filter(|entry| entry.reference.is_some())
        .count()
        >= head_size;
    let relevance_weight = if filters.mood == "all" && filters.q.trim().is_empty() {
        config.mmr_relevance
    } else {
        config.mmr_relevance.max(0.975)
    };

    // Diversify only the visible head. Continuing MMR through the whole pool
    // repeatedly penalises close matches and can bury them behind weaker tail items.
    while !remaining.is_empty() && selected.len() < head_size {
        let mut best: Option<(usize, f64)> = None;
        for (position, candidate) in remaining.iter().enumerate() {
            if profile.confidence > EPSILON && enough_references && candidate.reference.is_none() {
                continue;
            }
            let redundancy = selected
                .iter()
                .map(|other| {
                    let similarity = dot(
                        &prepared.vectors[candidate.index],
                        &prepared.vectors[other.index],
                    );
                    if series_of(games, candidate.index).is_some()
                        && series_of(games, candidate.index) == series_of(games, other.index)
                    {
                        similarity.max(0.95)
                    } else {
                        similarity
                    }
                })
                .fold(0.0, f64::max);
            let value =
                relevance_weight * candidate.match_index - (1.0 - relevance_weight) * redundancy;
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
        let Some((position, _)) = best else {
            break;
        };
        selected.push(remaining.remove(position));
    }
    remaining.sort_by(|left, right| {
        right
            .raw_score
            .total_cmp(&left.raw_score)
            .then_with(|| games[left.index].id.cmp(&games[right.index].id))
    });
    selected.extend(remaining);
    selected.extend(tail);
    selected
}

fn materialize(
    mut scored: Vec<Scored>,
    games: &[Game],
    prepared: &Prepared,
    profile: &UserProfile,
    preferences: &Preferences,
    filters: &Filters,
    config: &Config,
) -> Vec<Recommendation> {
    scored.retain(|entry| visible(games, prepared, preferences, filters, entry));
    match filters.sort.as_str() {
        "rating" => scored.sort_by(|left, right| {
            right
                .quality
                .total_cmp(&left.quality)
                .then_with(|| games[left.index].id.cmp(&games[right.index].id))
        }),
        "least" => scored.sort_by(|left, right| {
            games[left.index]
                .mins
                .cmp(&games[right.index].mins)
                .then_with(|| games[left.index].id.cmp(&games[right.index].id))
        }),
        "name" => scored.sort_by(|left, right| {
            games[left.index]
                .name
                .cmp(&games[right.index].name)
                .then_with(|| games[left.index].id.cmp(&games[right.index].id))
        }),
        _ => {
            scored.sort_by(|left, right| {
                right
                    .raw_score
                    .total_cmp(&left.raw_score)
                    .then_with(|| games[left.index].id.cmp(&games[right.index].id))
            });
            scored = diversify(scored, games, prepared, profile, filters, config);
        }
    }
    scored
        .into_iter()
        .map(|entry| {
            let (reason, anchor_ids) = explanation(&entry, games, prepared, profile);
            Recommendation {
                game: games[entry.index].clone(),
                score: entry.percentile,
                reason,
                traits: Vec::new(),
                anchor_ids,
                percentile: Some(entry.percentile),
                evidence: None,
                tradeoff: None,
                raw_score: entry.raw_score,
            }
        })
        .collect()
}

fn run(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    config: &Config,
) -> (Prepared, UserProfile, Vec<Scored>) {
    let prepared = prepare(games, config);
    let profile = build_profile(games, &prepared, preferences, config);
    let scored = score_base(games, &prepared, &profile, preferences, filters.cap, config);
    (prepared, profile, scored)
}

pub fn recommend(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
) -> Vec<Recommendation> {
    let config = Config::default();
    let (prepared, profile, scored) = run(games, preferences, filters, &config);
    materialize(
        scored,
        games,
        &prepared,
        &profile,
        preferences,
        filters,
        &config,
    )
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
pub(crate) enum EvaluationVariant {
    Full,
    NoNearest,
    NoMmr,
}

/// Internal ablation entry point. Production calls above retain the defaults.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn recommend_for_evaluation(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    variant: EvaluationVariant,
) -> Vec<Recommendation> {
    let mut config = Config::default();
    match variant {
        EvaluationVariant::Full => {}
        EvaluationVariant::NoNearest => config.profile_weight = 1.0,
        EvaluationVariant::NoMmr => config.mmr_relevance = 1.0,
    }
    let (prepared, profile, scored) = run(games, preferences, filters, &config);
    materialize(
        scored,
        games,
        &prepared,
        &profile,
        preferences,
        filters,
        &config,
    )
}

pub fn recommend_bundle(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
) -> (Vec<Recommendation>, Vec<Recommendation>, Profile) {
    let config = Config::default();
    let (prepared, profile, scored) = run(games, preferences, filters, &config);
    let base_filters = Filters {
        cap: filters.cap,
        ..Filters::default()
    };
    let recommendations = materialize(
        scored.clone(),
        games,
        &prepared,
        &profile,
        preferences,
        &base_filters,
        &config,
    );
    let visible = materialize(
        scored,
        games,
        &prepared,
        &profile,
        preferences,
        filters,
        &config,
    );
    let profile = profile_view(games, &prepared, &profile);
    (recommendations, visible, profile)
}

fn profile_view(games: &[Game], prepared: &Prepared, profile: &UserProfile) -> Profile {
    let mut anchors = profile.anchors.clone();
    anchors.sort_by(|left, right| {
        right
            .weight
            .total_cmp(&left.weight)
            .then_with(|| games[left.index].id.cmp(&games[right.index].id))
    });
    let maximum = profile
        .vector
        .iter()
        .map(|(_, value)| *value)
        .fold(0.0, f64::max);
    let mut leanings = if maximum > EPSILON {
        profile
            .vector
            .iter()
            .map(|(feature, value)| {
                (
                    display_feature(&prepared.feature_names[*feature]),
                    (value / maximum * 100.0).round().clamp(0.0, 100.0) as u8,
                )
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    leanings.sort_by(|(name_a, value_a), (name_b, value_b)| {
        value_b.cmp(value_a).then_with(|| name_a.cmp(name_b))
    });
    Profile {
        anchors: anchors
            .into_iter()
            .take(5)
            .map(|anchor| RankedGame {
                game: games[anchor.index].clone(),
                tier: "Played".to_owned(),
                weight: (anchor.weight * 1.0e12).round() / 1.0e12,
            })
            .collect(),
        leanings: leanings.into_iter().take(4).collect(),
    }
}

pub fn profile(games: &[Game]) -> Profile {
    profile_with_preferences(games, &Preferences::default())
}

pub fn profile_with_preferences(games: &[Game], preferences: &Preferences) -> Profile {
    let config = Config::default();
    let prepared = prepare(games, &config);
    let profile = build_profile(games, &prepared, preferences, &config);
    profile_view(games, &prepared, &profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GeneralMetadata, TagVote};

    fn fixture() -> Vec<Game> {
        serde_json::from_str(include_str!("../data/general-library.json")).unwrap()
    }

    fn position(results: &[Recommendation], id: &str) -> usize {
        results
            .iter()
            .position(|entry| entry.game.id == id)
            .unwrap()
    }

    #[test]
    fn general_picks_are_finite_playable_and_deduplicated() {
        let results = recommend(&fixture(), &Preferences::default(), &Filters::default());
        // Four real games recover from community-tag false positives; Starbound's
        // unstable branch and one duplicate Metro Exodus app are removed.
        assert_eq!(results.len(), 593);
        assert!(results.iter().all(|entry| entry.game.hours() < 10.0));
        assert!(results.iter().all(|entry| playable(&entry.game)));
        assert!(results.iter().all(|entry| entry.raw_score.is_finite()));
        assert!(
            results
                .iter()
                .all(|entry| !entry.anchor_ids.contains(&entry.game.id))
        );
        let titles = results
            .iter()
            .map(|entry| normalized_title(&entry.game.name))
            .collect::<HashSet<_>>();
        assert_eq!(titles.len(), results.len());
        assert_eq!(
            results
                .iter()
                .filter(|entry| entry.game.name == "Metro Exodus")
                .count(),
            1
        );
    }

    #[test]
    fn completed_and_dismissed_games_do_not_return() {
        let games = fixture();
        let baseline = recommend(&games, &Preferences::default(), &Filters::default());
        assert!(baseline.iter().any(|entry| entry.game.id == "1658150"));
        assert!(baseline.iter().any(|entry| entry.game.id == "211820"));

        let mut preferences = Preferences::default();
        preferences.completed.insert("1658150".to_owned());
        preferences.dismissed.insert("211820".to_owned());
        let results = recommend(&games, &preferences, &Filters::default());
        assert!(results.iter().all(|entry| entry.game.id != "1658150"));
        assert!(results.iter().all(|entry| entry.game.id != "211820"));
        assert!(results.iter().any(|entry| entry.game.id == "1621690"));
    }

    #[test]
    fn close_general_games_keep_real_references() {
        let results = recommend(&fixture(), &Preferences::default(), &Filters::default());
        let anchor = |id: &str| results[position(&results, id)].anchor_ids.clone();
        assert_eq!(anchor("1658150"), vec!["413150"]);
        assert_eq!(anchor("211820"), vec!["105600"]);
        assert_eq!(anchor("1621690"), vec!["105600"]);
        for entry in results.iter().take(25) {
            assert!(
                !entry.anchor_ids.is_empty(),
                "unmatched: {}",
                entry.game.name
            );
            assert!(!entry.reason.contains("Similarity"));
            assert!(!entry.reason.contains("similar gameplay profile"));
        }
    }

    #[test]
    fn nearest_references_stay_near_top_and_beat_moonstone() {
        let results = recommend(&fixture(), &Preferences::default(), &Filters::default());
        let moonstone = position(&results, "1658150");
        for id in ["1158160", "211820", "1621690"] {
            let position = position(&results, id);
            assert!(
                position < MMR_HEAD,
                "{id} fell outside the recommendation head"
            );
            assert!(position < moonstone, "{id} did not outrank Moonstone");
        }
    }

    #[test]
    fn non_games_cannot_be_candidates_or_anchors() {
        let games = fixture();
        let config = Config::default();
        let prepared = prepare(&games, &config);
        let profile = build_profile(&games, &prepared, &Preferences::default(), &config);
        for id in NON_GAME_IDS {
            let index = games.iter().position(|game| game.id == *id).unwrap();
            assert!(!prepared.playable[index]);
            assert!(profile.anchors.iter().all(|anchor| anchor.index != index));
        }
        assert!(
            profile
                .anchors
                .iter()
                .all(|anchor| prepared.playable[anchor.index])
        );
    }

    #[test]
    fn dismissed_anchors_are_removed_but_completed_are_not() {
        let games = fixture();
        let config = Config::default();
        let prepared = prepare(&games, &config);
        let index = games.iter().position(|game| game.id == "105600").unwrap();
        let mut preferences = Preferences::default();
        preferences.completed.insert("105600".to_owned());
        let completed = build_profile(&games, &prepared, &preferences, &config);
        assert!(completed.anchors.iter().any(|anchor| anchor.index == index));
        preferences.completed.clear();
        preferences.dismissed.insert("105600".to_owned());
        let dismissed = build_profile(&games, &prepared, &preferences, &config);
        assert!(dismissed.anchors.iter().all(|anchor| anchor.index != index));
    }

    #[test]
    fn aliases_merge_instead_of_double_counting() {
        let make = |tags: Vec<(&str, u64)>| Game {
            id: "1".to_owned(),
            name: "Synthetic".to_owned(),
            mins: 0,
            group: "general".to_owned(),
            why: "Indie".to_owned(),
            tags: tags.iter().map(|(name, _)| (*name).to_owned()).collect(),
            score: None,
            positive: None,
            reviews: None,
            release: None,
            general: Some(GeneralMetadata {
                genres: vec!["Indie".to_owned()],
                tag_votes: tags
                    .into_iter()
                    .map(|(name, votes)| TagVote {
                        name: name.to_owned(),
                        votes,
                    })
                    .collect(),
                ..GeneralMetadata::default()
            }),
        };
        let single = make(vec![("Deckbuilding", 100), ("Co-op", 80)]);
        let duplicate = make(vec![
            ("Deckbuilding", 100),
            ("Deckbuilder", 100),
            ("Co-op", 80),
            ("Online Co-op", 80),
        ]);
        let config = Config::default();
        let a = prepare(&[single], &config);
        let b = prepare(&[duplicate], &config);
        assert_eq!(a.vectors[0], b.vectors[0]);
    }

    #[test]
    fn mood_aliases_cover_deckbuilding_coop_and_short() {
        let games = fixture();
        for (mood, expected) in [("deckbuilding", 13), ("co-op", 168), ("short", 27)] {
            let filters = Filters {
                mood: mood.to_owned(),
                ..Filters::default()
            };
            let results = recommend(&games, &Preferences::default(), &filters);
            assert_eq!(results.len(), expected, "{mood}");
        }
        let deckbuilder = Filters {
            mood: "deckbuilder".to_owned(),
            ..Filters::default()
        };
        let deckbuilding = Filters {
            mood: "deckbuilding".to_owned(),
            ..Filters::default()
        };
        assert_eq!(
            recommend(&games, &Preferences::default(), &deckbuilder).len(),
            recommend(&games, &Preferences::default(), &deckbuilding).len()
        );
        let online = Filters {
            mood: "online co-op".to_owned(),
            ..Filters::default()
        };
        let coop = Filters {
            mood: "co-op".to_owned(),
            ..Filters::default()
        };
        assert_eq!(
            recommend(&games, &Preferences::default(), &online).len(),
            recommend(&games, &Preferences::default(), &coop).len()
        );
        let quick = Filters {
            mood: "quick".to_owned(),
            ..Filters::default()
        };
        let short = Filters {
            mood: "short".to_owned(),
            ..Filters::default()
        };
        assert_eq!(
            recommend(&games, &Preferences::default(), &quick).len(),
            recommend(&games, &Preferences::default(), &short).len()
        );
    }

    #[test]
    fn adding_a_weak_anchor_never_dilutes_nearest_reference() {
        let mut games = fixture();
        let candidate = games.iter().position(|game| game.id == "1658150").unwrap();
        let added = games.iter().position(|game| game.id == "282800").unwrap();
        let config = Config::default();
        let prepared = prepare(&games, &config);
        let before_profile = build_profile(&games, &prepared, &Preferences::default(), &config);
        let before = affinity(candidate, &games, &prepared, &before_profile, &config).2;
        games[added].mins = 1;
        let prepared = prepare(&games, &config);
        let after_profile = build_profile(&games, &prepared, &Preferences::default(), &config);
        let after = affinity(candidate, &games, &prepared, &after_profile, &config).2;
        assert!(after + EPSILON >= before);
    }

    #[test]
    fn mmr_improves_diversity_without_catastrophic_relevance_loss() {
        fn pairwise(entries: &[Scored], prepared: &Prepared) -> f64 {
            let mut total = 0.0;
            let mut pairs = 0;
            for left in 0..entries.len() {
                for right in left + 1..entries.len() {
                    total += dot(
                        &prepared.vectors[entries[left].index],
                        &prepared.vectors[entries[right].index],
                    );
                    pairs += 1;
                }
            }
            total / pairs as f64
        }

        let games = fixture();
        let preferences = Preferences::default();
        let filters = Filters::default();
        let config = Config::default();
        let (prepared, profile, scored) = run(&games, &preferences, &filters, &config);
        let base = &scored[..MMR_HEAD];
        let base_similarity = pairwise(base, &prepared);
        let base_points = base
            .iter()
            .map(|entry| entry.percentile as f64)
            .sum::<f64>()
            / MMR_HEAD as f64;
        let diversified = diversify(
            scored.clone(),
            &games,
            &prepared,
            &profile,
            &filters,
            &config,
        );
        assert_eq!(base[0].index, diversified[0].index);

        // High-percentile references may move within or just beyond the head,
        // but must not be repeatedly penalised into the tail by MMR.
        for entry in base.iter().take(15) {
            let rank = diversified
                .iter()
                .position(|other| other.index == entry.index)
                .unwrap();
            assert!(
                rank < 35,
                "base #{} {} fell to final #{}",
                base.iter()
                    .position(|other| other.index == entry.index)
                    .unwrap()
                    + 1,
                games[entry.index].name,
                rank + 1
            );
        }
        assert!(diversified[MMR_HEAD..].windows(2).all(|entries| {
            entries[0]
                .raw_score
                .total_cmp(&entries[1].raw_score)
                .is_ge()
        }));

        let head = &diversified[..MMR_HEAD];
        let diversified_similarity = pairwise(head, &prepared);
        let reduction = (base_similarity - diversified_similarity) / base_similarity;
        let points = head
            .iter()
            .map(|entry| entry.percentile as f64)
            .sum::<f64>()
            / MMR_HEAD as f64;
        println!(
            "MMR similarity {base_similarity:.4} -> {diversified_similarity:.4} ({:.1}% lower); mean P {base_points:.2} -> {points:.2}",
            reduction * 100.0
        );
        assert!(reduction >= 0.15);
        assert!(diversified_similarity <= 0.13);
        assert!(base_points - points <= 1.0);
        assert!(head.iter().all(|entry| entry.reference.is_some()));
    }

    #[test]
    fn engagement_is_bounded_and_all_played_anchors_are_retained() {
        let config = Config::default();
        assert_eq!(engagement(0.0, 4.0, &config), 0.0);
        assert!(engagement(0.25, 4.0, &config) < engagement(2.0, 4.0, &config));
        assert!(engagement(2_176.0, 8.0, &config) <= config.max_engagement_confidence);
        let games = fixture();
        let prepared = prepare(&games, &config);
        let profile = build_profile(&games, &prepared, &Preferences::default(), &config);
        assert!(profile.anchors.len() > 260);
        for series in ["bioshock", "far-cry", "metro"] {
            let total = profile
                .anchors
                .iter()
                .filter(|anchor| series_of(&games, anchor.index) == Some(series))
                .map(|anchor| anchor.weight)
                .sum::<f64>();
            assert!(total <= config.series_anchor_cap + EPSILON);
        }
    }

    #[test]
    fn unknown_games_are_honest_cold_discoveries_not_top_personalised_picks() {
        let mut games = fixture();
        let mut unknown = games[0].clone();
        unknown.id = "unknown-app".to_owned();
        unknown.name = "Unknown App".to_owned();
        unknown.mins = 0;
        unknown.why.clear();
        unknown.tags.clear();
        unknown.score = None;
        unknown.positive = None;
        unknown.reviews = None;
        unknown.release = None;
        unknown.general = None;
        games.push(unknown);
        let results = recommend(&games, &Preferences::default(), &Filters::default());
        let position = position(&results, "unknown-app");
        let entry = &results[position];
        assert!(position >= 25);
        assert!(entry.anchor_ids.is_empty());
        assert!(entry.reason.contains("sparse-metadata"));
        assert!(entry.raw_score.is_finite());
    }

    #[test]
    fn zero_playtime_library_uses_quality_without_fake_references() {
        let mut games = fixture();
        for game in &mut games {
            game.mins = 0;
        }
        let results = recommend(&games, &Preferences::default(), &Filters::default());
        assert!(!results.is_empty());
        assert!(results.iter().all(|entry| entry.anchor_ids.is_empty()));
        assert!(
            results
                .iter()
                .all(|entry| entry.reason.contains("cold start"))
        );
        assert!(results.iter().all(|entry| entry.raw_score.is_finite()));
        assert!(profile(&games).anchors.is_empty());
    }

    #[test]
    fn bundle_and_single_call_have_identical_ordering() {
        let games = fixture();
        let preferences = Preferences::default();
        let filters = Filters {
            mood: "puzzle".to_owned(),
            ..Filters::default()
        };
        let direct = recommend(&games, &preferences, &filters);
        let (_, visible, _) = recommend_bundle(&games, &preferences, &filters);
        let direct_ids = direct
            .iter()
            .map(|entry| &entry.game.id)
            .collect::<Vec<_>>();
        let visible_ids = visible
            .iter()
            .map(|entry| &entry.game.id)
            .collect::<Vec<_>>();
        assert_eq!(direct_ids, visible_ids);
        assert!(direct.iter().zip(&visible).all(|(a, b)| {
            a.score == b.score && a.reason == b.reason && a.raw_score == b.raw_score
        }));
        let unfiltered = recommend(&games, &preferences, &Filters::default());
        for entry in &direct {
            assert_eq!(
                entry.score,
                unfiltered[position(&unfiltered, &entry.game.id)].score
            );
        }
    }
}
