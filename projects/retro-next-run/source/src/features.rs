use crate::model::{TasteAnchor, Work};
use std::collections::BTreeMap;

pub type Vector = BTreeMap<String, f64>;

/// Reviewed Steam-tag to canonical-retro-mechanic mapping. A tag is evidence,
/// not a rating; unmapped tags contribute nothing instead of being guessed.
/// Several narrow mappings are intentionally weaker than exact equivalents.
pub fn tag_mechanics(tag: &str) -> &'static [(&'static str, f64)] {
    let tag = tag.trim().to_lowercase();
    match tag.as_str() {
        "deckbuilding" | "deck-building" | "card battler" => &[("deck-construction", 1.0)],
        "cards" | "card game" => &[("deck-construction", 0.35)],
        "folder construction" => &[("folder-construction", 1.0)],
        "roguelike" | "roguelite" | "roguelike deckbuilder" => &[
            ("procedural-dungeons", 0.8),
            ("permadeath", 0.8),
            ("dungeon-crawler", 0.45),
        ],
        "procedural generation" => &[("procedural-dungeons", 0.8)],
        "perma death" | "permadeath" => &[("permadeath", 1.0)],
        "dungeon crawler" => &[("dungeon-crawler", 1.0)],
        "grid-based movement" | "turn-based tactics" | "tactical rpg" => {
            &[("grid-tactics", 1.0), ("turn-based-strategy", 0.45)]
        }
        "tactical" => &[("real-time-tactics", 0.25), ("grid-tactics", 0.2)],
        "turn-based strategy" => &[("turn-based-strategy", 1.0), ("grid-tactics", 0.3)],
        "turn-based" => &[("turn-based-strategy", 0.35), ("turn-based-rpg", 0.35)],
        "turn-based combat" => &[("turn-based-rpg", 0.7)],
        "4x" | "grand strategy" => &[("turn-based-strategy", 0.65), ("management", 0.45)],
        "rts" | "real-time strategy" => &[("real-time-strategy", 1.0)],
        "real time tactics" | "real-time tactics" => &[("real-time-tactics", 1.0)],
        "real-time with pause" => &[("real-time-tactics", 0.75), ("real-time-strategy", 0.35)],
        "tower defense" => &[("tower-defense", 1.0)],
        "city builder" | "base building" | "management" => &[("management", 0.8)],
        "resource management" => &[("survival-resource-management", 0.8), ("management", 0.35)],
        "shoot 'em up" | "shoot em up" | "shmup" => &[("shmup", 1.0)],
        "bullet hell" => &[("bullet-hell", 1.0), ("shmup", 0.8)],
        "twin stick shooter" => &[("twin-stick-shooter", 1.0)],
        "rail shooter" => &[("rail-shooter", 1.0)],
        "shooter" | "arcade" => &[("score-chasing", 0.25), ("arcade-difficulty", 0.25)],
        "run and gun" | "run 'n gun" => &[("run-and-gun", 1.0)],
        "score attack" | "score chase" => &[("score-chasing", 1.0)],
        "time attack" => &[("time-attack", 1.0), ("score-chasing", 0.5)],
        "replay value" => &[("score-chasing", 0.2)],
        "exploration" => &[("exploration", 1.0)],
        "metroidvania" => &[("nonlinear-exploration", 1.0), ("exploration", 0.8)],
        "open world" | "open world survival craft" => &[("exploration", 0.4)],
        "platformer" | "2d platformer" | "3d platformer" => &[("precision-platforming", 0.3)],
        "precision platformer" => &[("precision-platforming", 1.0)],
        "fast-paced" => &[("momentum-platforming", 0.2), ("arcade-difficulty", 0.15)],
        "puzzle" | "puzzle platformer" | "logic" => &[("puzzle", 1.0)],
        "action rpg" => &[("action-rpg", 1.0)],
        "jrpg" | "party-based rpg" => &[("turn-based-rpg", 0.8), ("party-rpg", 0.65)],
        "rpg" | "crpg" => &[("turn-based-rpg", 0.3), ("action-rpg", 0.2)],
        "monster collector" | "creature collector" => &[("monster-collection", 1.0)],
        "fps" | "first-person shooter" | "boomer shooter" => &[("fps", 1.0)],
        "first-person" => &[("fps", 0.2)],
        "immersive sim" => &[("immersive-sim", 1.0), ("systemic-interaction", 0.85)],
        "systemic" | "sandbox" => &[("systemic-interaction", 0.35)],
        "stealth" => &[("stealth", 1.0)],
        "beat 'em up" | "beat em up" | "brawler" => &[("beat-em-up", 1.0)],
        "hack and slash" => &[("beat-em-up", 0.4)],
        "fighting" => &[("fighting", 1.0)],
        "survival horror" => &[
            ("survival-horror", 1.0),
            ("survival-resource-management", 0.65),
        ],
        "psychological horror" => &[("psychological-horror", 1.0)],
        "horror" => &[("action-horror", 0.25)],
        "survival" | "crafting" | "inventory management" => {
            &[("survival-resource-management", 0.65)]
        }
        "farming" => &[("farming", 1.0)],
        "life sim" => &[("life-simulation", 1.0)],
        "local co-op" | "shared/split screen co-op" => &[("local-co-op", 1.0)],
        "online co-op" => &[("online-co-op", 1.0)],
        "co-op campaign" => &[("co-op-campaign", 1.0)],
        "co-op" => &[("co-op-campaign", 0.45), ("local-co-op", 0.2)],
        "racing" | "driving" => &[("racing", 1.0)],
        "vehicular combat" => &[("vehicle-combat", 1.0)],
        "rhythm" | "music" => &[("rhythm", 0.8)],
        "choices matter" | "choose your own adventure" | "multiple endings" => {
            &[("narrative-choice", 0.8)]
        }
        "party game" | "minigames" => &[("party-game", 0.8)],
        "sports" => &[("sports", 1.0)],
        "god game" => &[("god-game", 1.0)],
        _ => &[],
    }
}

pub fn normalize(mut vector: Vector) -> Vector {
    vector.retain(|_, value| *value > 0.0 && value.is_finite());
    let norm = vector.values().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 0.0 {
        for value in vector.values_mut() {
            *value /= norm;
        }
    }
    vector
}

pub fn work_features(work: &Work) -> Vector {
    normalize(
        work.mechanics
            .iter()
            .map(|mechanic| (mechanic.clone(), 1.0))
            .collect(),
    )
}

pub fn anchor_features(anchor: &TasteAnchor) -> Vector {
    let mut vector = Vector::new();
    for tag in &anchor.preference_tags {
        for (mechanic, weight) in tag_mechanics(tag) {
            vector
                .entry((*mechanic).into())
                .and_modify(|old| *old = old.max(*weight))
                .or_insert(*weight);
        }
    }
    normalize(vector)
}

pub fn cosine(left: &Vector, right: &Vector) -> f64 {
    if left.is_empty() || right.is_empty() {
        return 0.0;
    }
    let (small, large) = if left.len() <= right.len() {
        (left, right)
    } else {
        (right, left)
    };
    small
        .iter()
        .filter_map(|(key, value)| large.get(key).map(|other| value * other))
        .sum::<f64>()
        .clamp(-1.0, 1.0)
}

pub fn add_scaled(target: &mut Vector, source: &Vector, scale: f64) {
    for (key, value) in source {
        *target.entry(key.clone()).or_insert(0.0) += value * scale;
    }
}

pub fn shared(left: &Vector, right: &Vector) -> Vec<String> {
    left.keys()
        .filter(|key| right.contains_key(*key))
        .cloned()
        .collect()
}
