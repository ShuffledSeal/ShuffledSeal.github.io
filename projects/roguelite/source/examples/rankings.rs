use roguelite_next_run::model::{Filters, Preferences, TierSnapshot};
use roguelite_next_run::{general, library, recommender};
use std::path::Path;

fn main() {
    let library = library::load(Path::new("data"), None).unwrap();
    let tiers_json = std::fs::read("data/tiers.json")
        .unwrap_or_else(|_| include_bytes!("../data/demo-tiers.json").to_vec());
    let tiers: TierSnapshot = serde_json::from_slice(&tiers_json).unwrap();
    let results = recommender::recommend(
        &library.games,
        &Preferences::default(),
        &Filters::default(),
        &tiers,
    );
    for result in results.iter().take(12) {
        println!(
            "{} | {} | {}",
            result.score, result.game.name, result.reason
        );
    }
    for result in results
        .iter()
        .filter(|entry| entry.traits.contains(&"deckbuilder"))
        .take(8)
    {
        println!(
            "DECK: {} | {} | {}",
            result.score, result.game.name, result.reason
        );
    }
    let contrast = recommender::contrast(
        &library.games,
        &Preferences::default(),
        &Filters::default(),
        &tiers,
    )
    .unwrap();
    println!("CONTRAST: {} | {}", contrast.game.name, contrast.reason);
    let general_games: Vec<_> =
        serde_json::from_str(include_str!("../data/general-library.json")).unwrap();
    let general = general::recommend(&general_games, &Preferences::default(), &Filters::default());
    for result in general.iter().take(25) {
        println!(
            "GENERAL: P{} | {:.3} | {} | {}",
            result.score, result.raw_score, result.game.name, result.reason
        );
    }
    for (id, name) in [
        ("1158160", "Coral Island"),
        ("211820", "Starbound"),
        ("1621690", "Core Keeper"),
        ("1658150", "Moonstone Island"),
    ] {
        let rank = general
            .iter()
            .position(|entry| entry.game.id == id)
            .unwrap();
        let entry = &general[rank];
        println!(
            "CHECK: {} | rank {} | P{} | raw {:.3} | {}",
            name,
            rank + 1,
            entry.score,
            entry.raw_score,
            entry.reason
        );
    }
    for mood in ["deckbuilding", "co-op", "short", "puzzle"] {
        let filters = Filters {
            mood: mood.to_owned(),
            ..Filters::default()
        };
        let results = general::recommend(&general_games, &Preferences::default(), &filters);
        println!("MOOD {mood}: {} eligible", results.len());
        for result in results.iter().take(5) {
            println!("  P{} | {}", result.score, result.game.name);
        }
    }
}
