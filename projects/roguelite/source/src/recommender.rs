use crate::model::{Filters, Game, Preferences, Profile, RankedGame, Recommendation, TierSnapshot};
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

const BULLET_GAMES: &[&str] = &[
    "1966900", "1942280", "1794680", "2218750", "1944570", "2321470", "2088570", "790060",
    "1245540", "858210", "242680", "311690", "3405340", "915310", "250900",
];
const SHOOTER_GAMES: &[&str] = &[
    "1217060", "311690", "632360", "242680", "692890", "528230", "858210", "2088570", "1304680",
    "788100", "960090", "1494810", "1169740", "252610", "1484720",
];
const QUICK_GAMES: &[&str] = &[
    "1966900", "1285670", "224820", "242680", "858210", "915310", "1404850", "1972440", "1142080",
    "2084000", "1557740", "1073320", "998740", "2348090",
];

// Distinctive mechanics stop broad tags such as "action" and "builds"
// from making loosely related games appear to be close matches.
const HORDE_SURVIVORS: &[&str] = &[
    "1966900", "1942280", "1794680", "2218750", "1944570", "2321470", "3405340", "915310",
    "1093790", "1492070", "308600",
];
const TWIN_STICK: &[&str] = &[
    "250900", "311690", "2088570", "1304680", "242680", "1608640", "1484720", "585710", "757320",
    "1016790", "528230", "382490", "1245540",
];
const FIRST_PERSON: &[&str] = &[
    "1217060", "692890", "1051690", "1285670", "1494810", "371970", "252630", "1695480", "857980",
];
const POKER_SCORING: &[&str] = &["2379780", "1815570", "1434540", "2400510"];
const COMBO_SCORING: &[&str] = &["2379780", "1404850", "3191030", "2348090"];
const DICE_BUILDING: &[&str] = &["1755830", "1996430", "861540"];
const POSITIONAL_CARDS: &[&str] = &["1265820", "2084000", "2097570", "1142080"];
const AUTO_BATTLER: &[&str] = &["1234940", "1260590", "1359120", "1714040", "915310"];
const PINBALL_PHYSICS: &[&str] = &["2062430", "848030", "915230", "3191030"];
const IMMERSIVE_RUNS: &[&str] = &["268130", "512900", "857980", "881100", "1245430"];
const DUNGEON_LOOT: &[&str] = &[
    "250900", "2088570", "1304680", "656350", "788100", "1175460", "1484720", "585710", "753420",
    "452060",
];

pub fn traits(game: &Game) -> BTreeSet<&'static str> {
    let tags = game.tags.join(" ").to_lowercase();
    let text = format!("{} {}", game.name, game.why).to_lowercase();
    let mut result = BTreeSet::new();

    if tags.contains("action roguelike") || text.contains("real-time") {
        result.insert("action");
    }
    if tags.contains("deckbuilder")
        || contains_any(
            &text,
            &[
                "build a deck",
                "assemble a deck",
                "card drafts",
                "card rewards",
                "draft cards",
                "card synergies",
                "deck of",
                "poker",
                "blackjack",
                "slot machine",
                "pool of dice",
                "customise dice",
                "inspiration cards",
            ],
        )
    {
        result.insert("deckbuilder");
    }
    if contains_any(
        &text,
        &[
            "turn-based",
            "tactical",
            "grid",
            "chess",
            "auto-battl",
            "party",
            "squad",
            "tabletop",
            "draft units",
            "enemy turns",
            "queue of attacks",
        ],
    ) {
        result.insert("tactical");
    }
    if contains_any(&text, &["platform", "jumps", "aerial attacks", "2d stages"]) {
        result.insert("platformer");
    }
    if SHOOTER_GAMES.contains(&game.id.as_str())
        || contains_any(
            &text,
            &[
                "guns",
                "gunfights",
                "shooting",
                "shooter",
                "first-person",
                "blast through",
                "arsenal",
            ],
        )
    {
        result.insert("shooter");
    }
    if BULLET_GAMES.contains(&game.id.as_str())
        || contains_any(
            &text,
            &[
                "bullet-hell",
                "bullet patterns",
                "enemy hordes",
                "timed hordes",
            ],
        )
    {
        result.insert("bullet");
    }
    if contains_any(
        &text,
        &[
            "build",
            "synerg",
            "combine",
            "stack",
            "draft",
            "upgrade",
            "relic",
            "items",
            "perks",
            "weapons",
            "gear",
            "abilities",
            "boons",
        ],
    ) {
        result.insert("builds");
    }
    if contains_any(
        &text,
        &[
            "dungeon",
            "cave",
            "rooms",
            "floors",
            "explore",
            "descent",
            "expedition",
            "castle",
            "mansion",
            "changing map",
            "branching route",
        ],
    ) {
        result.insert("exploration");
    }
    if contains_any(
        &text,
        &[
            "surviv",
            "permadeath",
            "permanent death",
            "limited lives",
            "ration supplies",
            "manage supplies",
        ],
    ) {
        result.insert("survival");
    }
    if contains_any(&text, &["co-op", "multiplayer", "team wipe"]) {
        result.insert("coop");
    }
    if QUICK_GAMES.contains(&game.id.as_str())
        || contains_any(
            &text,
            &["short dungeon", "short timer", "frantic floor", "one night"],
        )
    {
        result.insert("quick");
    }
    if contains_any(
        &text,
        &[
            "settlement",
            "kingdom",
            "raise an army",
            "fleet",
            "colony",
            "city",
            "shop",
            "restaurant",
            "farming",
            "kitchen",
            "command a",
        ],
    ) {
        result.insert("strategy");
    }
    if contains_any(
        &text,
        &[
            "story",
            "campaign",
            "relationships",
            "narrative",
            "decisions",
            "quest",
        ],
    ) {
        result.insert("story");
    }

    let memberships: &[(&[&str], &'static str)] = &[
        (HORDE_SURVIVORS, "horde_survivor"),
        (TWIN_STICK, "twin_stick"),
        (FIRST_PERSON, "first_person"),
        (POKER_SCORING, "poker_scoring"),
        (COMBO_SCORING, "combo_scoring"),
        (DICE_BUILDING, "dice_building"),
        (POSITIONAL_CARDS, "positional_cards"),
        (AUTO_BATTLER, "auto_battler"),
        (PINBALL_PHYSICS, "pinball_physics"),
        (IMMERSIVE_RUNS, "immersive_runs"),
        (DUNGEON_LOOT, "dungeon_loot"),
    ];
    for (members, name) in memberships {
        if members.contains(&game.id.as_str()) {
            result.insert(name);
        }
    }
    result
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}

fn feature_weight(feature: &str) -> f64 {
    match feature {
        "builds" => 0.16,
        "action" => 0.22,
        "exploration" => 0.25,
        "survival" => 0.40,
        "story" => 0.35,
        "quick" => 0.45,
        "shooter" => 0.65,
        "bullet" => 0.75,
        "coop" => 0.75,
        "strategy" => 0.65,
        "platformer" => 0.85,
        "tactical" => 0.85,
        "deckbuilder" => 1.15,
        "horde_survivor" | "twin_stick" | "first_person" => 2.15,
        "poker_scoring" | "combo_scoring" | "dice_building" | "positional_cards" => 2.35,
        "auto_battler" | "pinball_physics" | "immersive_runs" | "dungeon_loot" => 2.10,
        _ => 0.30,
    }
}

fn similarity(candidate: &BTreeSet<&str>, anchor: &BTreeSet<&str>) -> f64 {
    if candidate.is_empty() || anchor.is_empty() {
        return 0.0;
    }
    let numerator: f64 = candidate
        .intersection(anchor)
        .map(|feature| feature_weight(feature).powi(2))
        .sum();
    let candidate_norm: f64 = candidate
        .iter()
        .map(|feature| feature_weight(feature).powi(2))
        .sum::<f64>()
        .sqrt();
    let anchor_norm: f64 = anchor
        .iter()
        .map(|feature| feature_weight(feature).powi(2))
        .sum::<f64>()
        .sqrt();
    let mut score = numerator / (candidate_norm * anchor_norm).max(0.001);
    let has_distinctive_overlap = candidate
        .intersection(anchor)
        .any(|feature| feature_weight(feature) >= 1.5);
    let has_deck_overlap = candidate.contains("deckbuilder") && anchor.contains("deckbuilder");
    if !has_distinctive_overlap {
        score = score.min(if has_deck_overlap { 0.52 } else { 0.24 });
    }
    score.clamp(0.0, 1.0)
}

// Editorial relationships capture the close connections that Steam tags miss.
// They are symmetric so newly ranked games can also become useful anchors.
const CURATED_RELATIONSHIPS: &[(&str, &str, f64, &str)] = &[
    (
        "646570",
        "2868840",
        0.99,
        "A direct sequel with the same deckbuilding climb",
    ),
    (
        "646570",
        "1865780",
        0.98,
        "A substantial fan expansion built around a reversed Spire run",
    ),
    (
        "646570",
        "2179850",
        0.94,
        "Crew-based card drafting and tightly routed encounters",
    ),
    (
        "646570",
        "1811990",
        0.93,
        "Companion drafting, card charms and a branching climb",
    ),
    (
        "646570",
        "1135810",
        0.93,
        "Small-deck customisation and branching card battles",
    ),
    (
        "646570",
        "1076200",
        0.92,
        "Two-hero deck synergies and route planning",
    ),
    (
        "646570",
        "1755830",
        0.89,
        "Deckbuilder-style routing with dice instead of cards",
    ),
    (
        "646570",
        "2097570",
        0.88,
        "Deckbuilding combined with positional grid tactics",
    ),
    (
        "646570",
        "601840",
        0.88,
        "Interlocking combat decks and a choice-heavy campaign",
    ),
    (
        "646570",
        "1996430",
        0.87,
        "Monster and dice synergies in turn-based battles",
    ),
    (
        "646570",
        "1265820",
        0.86,
        "Card-driven combat where positioning matters",
    ),
    (
        "646570",
        "1970580",
        0.84,
        "Inventory arrangement adds a spatial layer to run builds",
    ),
    (
        "646570",
        "998740",
        0.84,
        "Compact card encounters and equipment-driven builds",
    ),
    (
        "2379780",
        "1404850",
        0.96,
        "Rerolls and absurd symbol synergies chasing escalating payments",
    ),
    (
        "2379780",
        "2400510",
        0.93,
        "Rule-bending card combos built around score targets",
    ),
    (
        "2379780",
        "3191030",
        0.91,
        "Pegboard physics combined with combo engineering and score chasing",
    ),
    (
        "2379780",
        "2348090",
        0.90,
        "Automated card synergies balanced against an escalating debt",
    ),
    (
        "2379780",
        "1815570",
        0.88,
        "Poker-hand construction translated into combat encounters",
    ),
    (
        "2379780",
        "1434540",
        0.87,
        "Poker hands drive abilities and character builds",
    ),
    (
        "2379780",
        "2868840",
        0.78,
        "Different presentation, but similarly strong run-defining synergies",
    ),
    (
        "1102190",
        "1811990",
        0.94,
        "Companion-based card combat with highly interlocking builds",
    ),
    (
        "1102190",
        "2179850",
        0.93,
        "Crew abilities and cards create tightly coordinated combat turns",
    ),
    (
        "1102190",
        "1260590",
        0.91,
        "Cards direct an auto-battling party through a changing route",
    ),
    (
        "1102190",
        "1135810",
        0.91,
        "Layered card upgrades and deliberate encounter routing",
    ),
    (
        "1102190",
        "1755830",
        0.90,
        "Party-building and draft synergies using dice",
    ),
    (
        "1102190",
        "1076200",
        0.89,
        "Two characters combine cards into a coordinated run build",
    ),
    (
        "1102190",
        "2097570",
        0.89,
        "Card drafts and unit positioning across a sequence of battles",
    ),
    (
        "1102190",
        "1996430",
        0.88,
        "Monster recruitment and controllable turn-based combat",
    ),
    (
        "1102190",
        "2870340",
        0.87,
        "Tamed enemies become part of a growing combat deck",
    ),
    (
        "1102190",
        "1359120",
        0.81,
        "Party recruitment, positioning and auto-battling encounters",
    ),
    (
        "1217060",
        "692890",
        0.98,
        "Fast first-person shooting with classes, weapons and run builds",
    ),
    (
        "1217060",
        "1051690",
        0.93,
        "First-person gunplay with random weapon modifiers",
    ),
    (
        "1217060",
        "1285670",
        0.85,
        "Relentless first-person movement and compact upgrade choices",
    ),
    (
        "1217060",
        "528230",
        0.85,
        "Gun-specific handling and class builds, viewed from above",
    ),
    (
        "1217060",
        "1494810",
        0.83,
        "First-person dungeon combat with weapon and spell builds",
    ),
    (
        "1217060",
        "857980",
        0.82,
        "First-person looting with build decisions and run consequences",
    ),
    (
        "1217060",
        "242680",
        0.80,
        "Dense gunplay and mutations rather than hero abilities",
    ),
    (
        "1217060",
        "371970",
        0.76,
        "First-person dungeon crawling with loot and permadeath",
    ),
    (
        "2062430",
        "848030",
        0.95,
        "Bouncing ball combat with equipment-driven run builds",
    ),
    (
        "2062430",
        "915230",
        0.94,
        "Pinball shots and random power-ups against enemy waves",
    ),
    (
        "2062430",
        "3191030",
        0.91,
        "Physics-based pegboard combos and escalating targets",
    ),
    (
        "2062430",
        "858210",
        0.75,
        "Arcade projectile patterns with highly specialised builds",
    ),
    (
        "1944570",
        "3405340",
        0.93,
        "Horde survival with stacking weapons and ridiculous power growth",
    ),
    (
        "1944570",
        "915310",
        0.92,
        "Recruiting and combining an army with class synergies",
    ),
    (
        "1944570",
        "2321470",
        0.90,
        "Mining objectives layered into horde-survivor builds",
    ),
    (
        "1944570",
        "1093790",
        0.88,
        "Class builds and item drops against escalating waves",
    ),
    (
        "1944570",
        "858210",
        0.84,
        "Arena survival with specialised weapon combinations",
    ),
    (
        "1944570",
        "790060",
        0.77,
        "Dense bullet patterns and stacking gifts, focused on bosses",
    ),
    (
        "250900",
        "2088570",
        0.98,
        "Room-by-room bullet-hell combat with dense item and trait synergies",
    ),
    (
        "250900",
        "1304680",
        0.95,
        "Unusual weapons, connected rooms and aggressive boss hunts",
    ),
    (
        "250900",
        "788100",
        0.94,
        "Stacking item synergies across shifting dungeon floors",
    ),
    (
        "250900",
        "1175460",
        0.93,
        "Bullet-hell rooms where health itself becomes a build resource",
    ),
    (
        "250900",
        "242680",
        0.92,
        "Fast top-down gunplay with run-defining mutations",
    ),
    (
        "250900",
        "656350",
        0.91,
        "Relic combinations and dungeon loot with persistent upgrades",
    ),
    (
        "250900",
        "1484720",
        0.90,
        "Rearranged rooms, weapons and escalating dungeon danger",
    ),
    (
        "250900",
        "585710",
        0.89,
        "Twin-stick room clearing with risky artefact choices",
    ),
    (
        "250900",
        "790060",
        0.88,
        "Bullet-hell boss encounters with stacking build choices",
    ),
    (
        "250900",
        "1245540",
        0.87,
        "Dense projectile dodging and item-stacking builds",
    ),
    (
        "250900",
        "753420",
        0.82,
        "Dungeon loot and persistent town upgrades",
    ),
    (
        "250900",
        "452060",
        0.82,
        "Room-by-room dungeon combat and equipment-driven runs",
    ),
    (
        "250900",
        "881100",
        0.77,
        "Dungeon experimentation, but with deeper physics and wand building",
    ),
    (
        "632360",
        "692890",
        0.89,
        "Fast 3D combat with stacking items and class builds",
    ),
    (
        "632360",
        "3405340",
        0.86,
        "Third-person horde combat with escalating item combinations",
    ),
    (
        "632360",
        "858210",
        0.83,
        "Build-defining item stacks in an arcade survival format",
    ),
    (
        "632360",
        "1796470",
        0.80,
        "Fast 3D traversal with linked run upgrades",
    ),
    (
        "632360",
        "1304680",
        0.74,
        "Aggressive combat and item combinations in a more compact format",
    ),
    (
        "268130",
        "857980",
        0.91,
        "Systemic infiltration, improvisation and resourceful space salvage",
    ),
    (
        "268130",
        "881100",
        0.82,
        "Emergent problem-solving through interacting game systems",
    ),
    (
        "268130",
        "1608640",
        0.80,
        "Top-down action where positioning and improvised tools matter",
    ),
    (
        "268130",
        "1245430",
        0.78,
        "Strange immersive exploration with improvised equipment",
    ),
];

fn curated_relationship(anchor: &str, candidate: &str) -> Option<(f64, &'static str)> {
    CURATED_RELATIONSHIPS
        .iter()
        .find(|(left, right, _, _)| {
            (*left == anchor && *right == candidate) || (*right == anchor && *left == candidate)
        })
        .map(|(_, _, strength, description)| (*strength, *description))
}

fn mechanical_similarity(anchor: &Game, candidate: &Game) -> f64 {
    let computed = similarity(&traits(candidate), &traits(anchor));
    match curated_relationship(&anchor.id, &candidate.id) {
        Some((strength, _)) => (strength * 0.86 + computed * 0.14).min(1.0),
        None => computed,
    }
}

#[derive(Debug)]
struct Match {
    anchor: RankedGame,
    similarity: f64,
}

fn tier_weight(tier_name: &str, position: usize) -> f64 {
    match tier_name.trim().to_uppercase().as_str() {
        "S+" | "S" => 14.0,
        "A" | "A+" | "A-" => 10.0,
        "B" | "B+" | "B-" => 6.5,
        "C" | "C+" | "C-" => 3.5,
        "D" | "D+" | "D-" => -2.0,
        "F" => -10.0,
        // Custom tier names still work: position supplies a decreasing weight.
        _ => 10.0 - (position as f64 * 2.0),
    }
}

fn ranked_games(games: &[Game], snapshot: &TierSnapshot) -> Vec<RankedGame> {
    let mut ranked = Vec::new();
    for (position, tier) in snapshot.tiers.iter().enumerate() {
        let base_weight = tier_weight(&tier.name, position);
        for (game_position, id) in tier.games.iter().enumerate() {
            if let Some(game) = games.iter().find(|game| &game.id == id) {
                // Within a tier, the leftmost game is the strongest signal.
                // The bonus is deliberately gentle: 8%, 4%, 0%, -4% …, capped at 70%.
                let order_weight = (1.08 - game_position as f64 * 0.04).max(0.70);
                ranked.push(RankedGame {
                    game: game.clone(),
                    tier: tier.name.clone(),
                    weight: base_weight * order_weight,
                });
            }
        }
    }
    ranked.sort_by(|a, b| {
        b.weight
            .partial_cmp(&a.weight)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.game.name.cmp(&b.game.name))
    });
    ranked
}

fn candidate_tier_bonus(candidate: &Game, ranked: &[RankedGame]) -> f64 {
    ranked
        .iter()
        .find(|entry| entry.game.id == candidate.id)
        .map_or(0.0, |entry| {
            if entry.weight < 0.0 {
                entry.weight * 2.0
            } else {
                (entry.weight / 4.0).min(3.0)
            }
        })
}

fn primary_trait(game: &Game) -> &'static str {
    let features = traits(game);
    for feature in [
        "deckbuilder",
        "bullet",
        "platformer",
        "shooter",
        "tactical",
        "action",
    ] {
        if features.contains(feature) {
            return feature;
        }
    }
    "builds"
}

fn reason(candidate: &Game, matches: &[Match]) -> (String, Vec<String>) {
    let direct = matches
        .iter()
        .filter_map(|entry| {
            curated_relationship(&entry.anchor.game.id, &candidate.id).map(|(strength, text)| {
                (strength * (0.75 + entry.anchor.weight / 20.0), entry, text)
            })
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
    if let Some((_, best, description)) = direct {
        return (
            format!(
                "{}. Chosen because you placed {} in {} tier.",
                description, best.anchor.game.name, best.anchor.tier
            ),
            vec![best.anchor.game.id.clone()],
        );
    }

    let primary = primary_trait(candidate);
    let mut relevant: Vec<_> = matches
        .iter()
        .filter(|entry| traits(&entry.anchor.game).contains(primary))
        .collect();
    if relevant.is_empty() {
        relevant = matches.iter().collect();
    }
    relevant.sort_by(|a, b| {
        (b.similarity * b.anchor.weight)
            .partial_cmp(&(a.similarity * a.anchor.weight))
            .unwrap_or(Ordering::Equal)
    });

    let chosen: Vec<_> = relevant.into_iter().take(2).collect();
    let ids = chosen
        .iter()
        .map(|entry| entry.anchor.game.id.clone())
        .collect();
    let trait_text = match primary {
        "deckbuilder" => "Deckbuilding and run-based synergies",
        "bullet" => "Dodging, hordes and build crafting",
        "platformer" => "Action platforming and fresh builds",
        "shooter" => "Fast combat and weapon synergies",
        "tactical" => "Tactical decisions and changing runs",
        "action" => "Action combat and run-based builds",
        _ => "Build variety and repeatable runs",
    };
    let explanation = match chosen.as_slice() {
        [] => format!("{trait_text}; waiting for more ranked games to refine the match."),
        [one] => format!(
            "{trait_text} match your {}-tier {}.",
            one.anchor.tier, one.anchor.game.name
        ),
        [one, two] => format!(
            "{trait_text} match your {}-tier {} and {}-tier {}.",
            one.anchor.tier, one.anchor.game.name, two.anchor.tier, two.anchor.game.name
        ),
        _ => unreachable!(),
    };
    (explanation, ids)
}

pub fn recommend(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
) -> Vec<Recommendation> {
    let ranked = ranked_games(games, snapshot);
    let anchors: Vec<_> = ranked
        .iter()
        .filter(|entry| entry.weight > 0.0)
        .cloned()
        .collect();
    let negative_anchors: Vec<_> = ranked.iter().filter(|entry| entry.weight < 0.0).collect();
    let mut recommendations = Vec::new();

    for game in games {
        if game.hours() >= filters.cap
            || preferences.dismissed.contains(&game.id)
            || preferences.completed.contains(&game.id)
            || game.id == "606140"
            || negative_anchors
                .iter()
                .any(|entry| entry.tier.eq_ignore_ascii_case("F") && entry.game.id == game.id)
        {
            continue;
        }
        let features = traits(game);
        if filters.mood != "all" && !features.contains(filters.mood.as_str()) {
            continue;
        }

        let mut matches: Vec<_> = anchors
            .iter()
            .map(|anchor| Match {
                similarity: mechanical_similarity(&anchor.game, game),
                anchor: anchor.clone(),
            })
            .filter(|entry| entry.similarity >= 0.30)
            .collect();
        matches.sort_by(|a, b| {
            (b.similarity * b.anchor.weight)
                .partial_cmp(&(a.similarity * a.anchor.weight))
                .unwrap_or(Ordering::Equal)
        });

        let top: Vec<_> = matches.iter().take(4).collect();
        let total_weight: f64 = top.iter().map(|entry| entry.anchor.weight.powf(1.6)).sum();
        let affinity = if total_weight > 0.0 {
            let weighted = top
                .iter()
                .map(|entry| entry.similarity.powi(2) * entry.anchor.weight.powf(1.6))
                .sum::<f64>()
                / total_weight;
            let strongest = top[0].similarity;
            weighted * 0.55 + strongest * 0.45
        } else {
            0.0
        };
        let negative_penalty = negative_anchors
            .iter()
            .map(|entry| mechanical_similarity(&entry.game, game) * entry.weight.abs() * 1.4)
            .fold(0.0, f64::max);
        let quality = ((f64::from(game.score.unwrap_or(72)) - 65.0) / 32.0).clamp(0.0, 1.0);
        let discovery = if game.mins == 0 { 3.0 } else { 1.5 };
        let mood_bonus = if filters.mood == "all" { 0.0 } else { 2.0 };
        // Playtime is now only a tiny tie-breaker. The tier list drives the score.
        let familiarity_tiebreak = (game.hours() + 1.0).ln().min(2.0);
        let raw_score = (affinity * 76.0
            + quality * 15.0
            + discovery
            + mood_bonus
            + familiarity_tiebreak
            + candidate_tier_bonus(game, &ranked)
            - negative_penalty)
            .clamp(1.0, 99.0);
        let (reason, anchor_ids) = reason(game, &matches);
        recommendations.push(Recommendation {
            game: game.clone(),
            score: raw_score.round() as u8,
            reason,
            traits: features.into_iter().collect(),
            anchor_ids,
            raw_score,
        });
    }

    recommendations.sort_by(|a, b| {
        b.raw_score
            .partial_cmp(&a.raw_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| b.game.score.cmp(&a.game.score))
            .then_with(|| a.game.name.cmp(&b.game.name))
    });
    recommendations
}

pub fn contrast(
    games: &[Game],
    preferences: &Preferences,
    filters: &Filters,
    snapshot: &TierSnapshot,
) -> Option<Recommendation> {
    let ranked = ranked_games(games, snapshot);
    let anchors: Vec<_> = ranked.iter().filter(|entry| entry.weight > 0.0).collect();
    let profile = profile(games, snapshot);
    let dominant = profile
        .leanings
        .iter()
        .take(2)
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(" / ");
    let mut choices = Vec::new();

    for game in games {
        if game.hours() >= filters.cap
            || preferences.dismissed.contains(&game.id)
            || preferences.completed.contains(&game.id)
            || game.id == "606140"
            || ranked.iter().any(|entry| entry.game.id == game.id)
        {
            continue;
        }
        let features = traits(game);
        let closest = anchors
            .iter()
            .map(|anchor| mechanical_similarity(&anchor.game, game))
            .fold(0.0, f64::max);
        let quality = ((f64::from(game.score.unwrap_or(70)) - 65.0) / 32.0).clamp(0.0, 1.0);
        let novelty = features
            .iter()
            .filter(|feature| {
                anchors
                    .iter()
                    .all(|anchor| !traits(&anchor.game).contains(*feature))
            })
            .map(|feature| feature_weight(feature))
            .sum::<f64>()
            .min(12.0);
        let raw_score = ((1.0 - closest) * 60.0
            + quality * 24.0
            + novelty
            + if game.mins == 0 { 3.0 } else { 0.0 })
        .clamp(1.0, 99.0);
        choices.push(Recommendation {
            game: game.clone(),
            score: raw_score.round() as u8,
            reason: format!(
                "{} Minimal overlap with your {}-leaning tier list makes it a deliberate palate cleanser.",
                game.why, dominant
            ),
            traits: features.into_iter().collect(),
            anchor_ids: Vec::new(),
            raw_score,
        });
    }
    choices.sort_by(|a, b| {
        b.raw_score
            .partial_cmp(&a.raw_score)
            .unwrap_or(Ordering::Equal)
    });
    choices.into_iter().next()
}

pub fn filter_library(
    mut recommendations: Vec<Recommendation>,
    preferences: &Preferences,
    filters: &Filters,
) -> Vec<Recommendation> {
    let query = normalise(&filters.q);
    recommendations.retain(|recommendation| {
        let game = &recommendation.game;
        let matches_search =
            query.is_empty() || normalise(&format!("{} {}", game.name, game.why)).contains(&query);
        let matches_play = match filters.play.as_str() {
            "unplayed" => game.mins == 0,
            "started" => game.mins > 0,
            "queue" => preferences.shortlist.contains(&game.id),
            _ => true,
        };
        matches_search && matches_play
    });

    match filters.sort.as_str() {
        "rating" => recommendations.sort_by(|a, b| {
            b.game
                .score
                .cmp(&a.game.score)
                .then_with(|| a.game.name.cmp(&b.game.name))
        }),
        "least" => recommendations.sort_by(|a, b| {
            a.game
                .mins
                .cmp(&b.game.mins)
                .then_with(|| b.raw_score.partial_cmp(&a.raw_score).unwrap())
        }),
        "name" => recommendations.sort_by(|a, b| a.game.name.cmp(&b.game.name)),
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
    let anchors: Vec<_> = ranked_games(games, snapshot)
        .into_iter()
        .filter(|entry| entry.weight > 0.0)
        .collect();
    let mut totals: HashMap<&'static str, f64> = HashMap::new();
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
    let mut leanings: Vec<_> = totals
        .into_iter()
        .map(|(name, value)| {
            (
                trait_label(name).to_owned(),
                (value / maximum * 100.0) as u8,
            )
        })
        .collect();
    leanings.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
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

pub fn trait_label(trait_name: &str) -> &'static str {
    match trait_name {
        "deckbuilder" => "Deckbuilding",
        "action" => "Action",
        "tactical" => "Tactical",
        "platformer" => "Platforming",
        "shooter" => "Shooter",
        "bullet" => "Dodge & survive",
        "builds" => "Build crafting",
        "exploration" => "Exploration",
        "survival" => "High stakes",
        "coop" => "Co-op",
        "quick" => "Quick runs",
        "strategy" => "Strategy",
        "story" => "Story",
        _ => "Roguelite",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;

    fn fixture() -> Vec<Game> {
        library::from_bytes(&library::fixture_csv(), "test")
            .unwrap()
            .games
    }

    fn tiers() -> TierSnapshot {
        serde_json::from_str(include_str!("../data/demo-tiers.json")).unwrap()
    }

    #[test]
    fn every_recommendation_is_strictly_under_ten_hours() {
        let games = fixture();
        let results = recommend(
            &games,
            &Preferences::default(),
            &Filters::default(),
            &tiers(),
        );
        assert!(!results.is_empty());
        assert!(results.iter().all(|result| result.game.hours() < 10.0));
        assert!(results.iter().any(|result| result.game.mins == 0));
        assert!(results.iter().any(|result| result.game.id == "3405340"));
    }

    #[test]
    fn mood_is_a_real_filter() {
        let games = fixture();
        let filters = Filters {
            mood: "deckbuilder".to_owned(),
            ..Filters::default()
        };
        let results = recommend(&games, &Preferences::default(), &filters, &tiers());
        assert!(results.len() > 10);
        assert!(
            results
                .iter()
                .all(|result| result.traits.contains(&"deckbuilder"))
        );
    }

    #[test]
    fn dismissed_games_do_not_return() {
        let games = fixture();
        let mut preferences = Preferences::default();
        preferences.dismissed.insert("2179850".to_owned());
        let results = recommend(&games, &preferences, &Filters::default(), &tiers());
        assert!(results.iter().all(|result| result.game.id != "2179850"));
    }

    #[test]
    fn completed_games_do_not_return() {
        let games = fixture();
        let snapshot = tiers();
        let baseline = recommend(
            &games,
            &Preferences::default(),
            &Filters::default(),
            &snapshot,
        );
        assert!(baseline.iter().any(|result| result.game.id == "2088570"));

        let mut preferences = Preferences::default();
        preferences.completed.insert("2088570".to_owned());
        let results = recommend(&games, &preferences, &Filters::default(), &snapshot);
        assert!(results.iter().all(|result| result.game.id != "2088570"));
        assert!(results.iter().any(|result| result.game.id == "692890"));
    }

    #[test]
    fn s_tier_games_lead_the_profile_not_playtime() {
        let profile = profile(&fixture(), &tiers());
        assert_eq!(profile.anchors[0].game.name, "Balatro");
        assert_eq!(profile.anchors[0].tier, "S");
        assert!(
            profile
                .anchors
                .iter()
                .any(|entry| entry.game.name == "Slay the Spire")
        );
    }

    #[test]
    fn explanations_cite_actual_tier_rankings() {
        let results = recommend(
            &fixture(),
            &Preferences::default(),
            &Filters::default(),
            &tiers(),
        );
        assert!(!results[0].anchor_ids.is_empty());
        assert!(results[0].reason.contains("tier"));
    }

    #[test]
    fn f_tier_games_are_negative_signals_not_just_hidden() {
        let games = fixture();
        let baseline = recommend(
            &games,
            &Preferences::default(),
            &Filters::default(),
            &tiers(),
        );
        let before = baseline
            .iter()
            .find(|result| result.game.id == "1051690")
            .unwrap()
            .raw_score;

        let mut snapshot = tiers();
        snapshot.tiers[5].games.push("692890".to_owned());
        let results = recommend(
            &games,
            &Preferences::default(),
            &Filters::default(),
            &snapshot,
        );
        assert!(results.iter().all(|result| result.game.id != "692890"));
        let after = results
            .iter()
            .find(|result| result.game.id == "1051690")
            .unwrap()
            .raw_score;
        assert!(after < before);
    }

    #[test]
    fn leftmost_games_have_a_gentle_order_bonus() {
        let ranked = ranked_games(&fixture(), &tiers());
        let a_tier: Vec<_> = ranked.iter().filter(|entry| entry.tier == "A").collect();
        assert_eq!(a_tier[0].game.name, "Monster Train");
        assert!(a_tier[0].weight > a_tier[1].weight);
        assert!(a_tier[1].weight > a_tier[2].weight);
        assert!((a_tier[0].weight / 10.0 - 1.08).abs() < 0.001);
    }

    #[test]
    fn close_mechanics_beat_broad_genre_overlap() {
        let games = fixture();
        let find = |id: &str| games.iter().find(|game| game.id == id).unwrap();
        let isaac = find("250900");
        assert!(mechanical_similarity(isaac, find("2088570")) > 0.90);
        assert!(
            mechanical_similarity(isaac, find("2088570"))
                > mechanical_similarity(isaac, find("1265820")) + 0.55
        );
        assert!(!traits(find("1265820")).contains("action"));
    }

    #[test]
    fn contrast_is_unranked_uncompleted_and_explained() {
        let games = fixture();
        let snapshot = tiers();
        let pick = contrast(
            &games,
            &Preferences::default(),
            &Filters::default(),
            &snapshot,
        )
        .unwrap();
        assert!(pick.game.hours() < 10.0);
        assert!(pick.reason.contains("palate cleanser"));
        assert!(
            ranked_games(&games, &snapshot)
                .iter()
                .all(|entry| entry.game.id != pick.game.id)
        );

        let mut preferences = Preferences::default();
        preferences.completed.insert(pick.game.id.clone());
        let next = contrast(&games, &preferences, &Filters::default(), &snapshot).unwrap();
        assert_ne!(next.game.id, pick.game.id);
    }
}
