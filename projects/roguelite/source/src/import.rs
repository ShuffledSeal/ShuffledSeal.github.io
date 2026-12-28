use crate::model::Game;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

const ROGUELITE_GROUPS: [&str; 3] = ["core", "hybrid", "classic"];

#[derive(Debug)]
pub struct CsvReplacement {
    pub games: Vec<Game>,
    pub entries: usize,
    pub matched: usize,
    pub added: usize,
}

#[derive(Debug, Deserialize)]
struct CsvRow {
    game: String,
    id: String,
    hours: Option<f64>,
    wilsonscore: Option<u8>,
    userscore: Option<u8>,
    userscore_count: Option<u64>,
    release_date: Option<String>,
}

#[derive(Deserialize)]
struct CuratedId {
    id: String,
}

/// Replace a catalogue with the games in a Steam CSV.
///
/// Roguelite catalogues are projected onto their curated entries. General
/// catalogues additionally accept unknown games, except for curated roguelites,
/// which belong only to the roguelite recommendation page.
pub fn replace_from_csv(games: &[Game], csv_text: &str) -> Result<CsvReplacement, String> {
    if csv_text.trim().is_empty() {
        return Err("Steam CSV is empty; expected a header and at least one game row".to_owned());
    }

    let rows = parse_rows(csv_text)?;
    let general_mode = games.iter().all(|game| game.group == "general");
    let existing: HashMap<&str, &Game> = games
        .iter()
        .filter(|game| {
            if general_mode {
                game.group == "general"
            } else {
                ROGUELITE_GROUPS.contains(&game.group.as_str())
            }
        })
        .map(|game| (game.id.as_str(), game))
        .collect();
    let roguelite_ids = if general_mode {
        curated_roguelite_ids()?
    } else {
        HashSet::new()
    };

    let mut output = Vec::new();
    let mut matched = 0;
    let mut added = 0;
    for row in &rows {
        if general_mode && roguelite_ids.contains(&row.id) {
            continue;
        }

        if let Some(game) = existing.get(row.id.as_str()) {
            let mut game = (*game).clone();
            update_from_row(&mut game, row);
            output.push(game);
            matched += 1;
        } else if general_mode {
            let mut game = Game {
                id: row.id.clone(),
                name: row.game.clone(),
                mins: 0,
                group: "general".to_owned(),
                why: String::new(),
                tags: Vec::new(),
                score: None,
                positive: None,
                reviews: None,
                release: None,
                general: None,
            };
            update_from_row(&mut game, row);
            output.push(game);
            added += 1;
        }
    }

    Ok(CsvReplacement {
        games: output,
        entries: rows.len(),
        matched,
        added,
    })
}

fn parse_rows(csv_text: &str) -> Result<Vec<CsvRow>, String> {
    let mut reader = csv::Reader::from_reader(csv_text.as_bytes());
    let headers = reader
        .headers()
        .map_err(|error| format!("Could not read Steam CSV headers: {error}"))?
        .clone();
    for required in ["game", "id"] {
        if !headers.iter().any(|header| header == required) {
            return Err(format!(
                "Steam CSV is missing the required `{required}` column"
            ));
        }
    }

    let mut rows = Vec::new();
    for (index, result) in reader.deserialize::<CsvRow>().enumerate() {
        let mut row = result
            .map_err(|error| format!("Could not parse Steam CSV row {}: {error}", index + 1))?;
        row.id = row.id.trim().to_owned();
        if row.id.is_empty() {
            return Err(format!("Steam CSV row {} has an empty `id`", index + 1));
        }
        if row.game.trim().is_empty() {
            return Err(format!(
                "Steam CSV row {} has an empty `game` name",
                index + 1
            ));
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err("Steam CSV contains no game rows".to_owned());
    }
    Ok(rows)
}

fn curated_roguelite_ids() -> Result<HashSet<String>, String> {
    let catalogue: Vec<CuratedId> = serde_json::from_str(include_str!("../data/catalogue.json"))
        .map_err(|error| format!("Embedded roguelite catalogue is invalid: {error}"))?;
    Ok(catalogue.into_iter().map(|game| game.id).collect())
}

fn update_from_row(game: &mut Game, row: &CsvRow) {
    game.mins = (row.hours.unwrap_or(0.0).max(0.0) * 60.0).round() as u32;
    game.score = row.wilsonscore;
    game.positive = row.userscore;
    game.reviews = row.userscore_count;
    game.release = row.release_date.clone();
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "game,id,hours,last_played,metascore,userscore,wilsonscore,sdbrating,userscore_count,release_date\n";

    fn catalogue() -> Vec<Game> {
        serde_json::from_str(include_str!("../data/catalogue.json")).unwrap()
    }

    fn general_catalogue() -> Vec<Game> {
        serde_json::from_str(include_str!("../data/general-library.json")).unwrap()
    }

    #[test]
    fn one_row_replaces_the_roguelite_library() {
        let csv =
            format!("{HEADER}\"20 Minutes Till Dawn\",1966900,12.5,,,91,91,89,12972,2023-06-08\n");
        let result = replace_from_csv(&catalogue(), &csv).unwrap();

        assert_eq!(result.entries, 1);
        assert_eq!(result.matched, 1);
        assert_eq!(result.added, 0);
        assert_eq!(result.games.len(), 1);
        let game = &result.games[0];
        assert_eq!(game.id, "1966900");
        assert_eq!(game.mins, 750);
        assert_eq!(game.score, Some(91));
        assert_eq!(game.positive, Some(91));
        assert_eq!(game.reviews, Some(12972));
        assert_eq!(game.release.as_deref(), Some("2023-06-08"));
        assert_eq!(game.group, "core");
        assert!(!game.why.is_empty());
    }

    #[test]
    fn full_fixture_replaces_both_catalogues() {
        let csv = String::from_utf8(crate::library::fixture_csv()).unwrap();
        let roguelites = replace_from_csv(&catalogue(), &csv).unwrap();
        assert_eq!(roguelites.entries, 888);
        assert_eq!(roguelites.games.len(), 170);
        assert_eq!(roguelites.matched, 170);
        assert_eq!(roguelites.added, 0);

        let general = replace_from_csv(&general_catalogue(), &csv).unwrap();
        assert_eq!(general.entries, 888);
        assert_eq!(general.games.len(), 718);
        assert_eq!(general.matched, 718);
        assert_eq!(general.added, 0);
        assert!(general.games.iter().all(|game| game.group == "general"));
        assert!(general.games.iter().all(|game| {
            game.general.as_ref().is_some_and(|metadata| {
                !metadata.genres.is_empty()
                    || !metadata.tag_votes.is_empty()
                    || metadata.median_mins.is_some()
            })
        }));
    }

    #[test]
    fn general_mode_adds_unknown_games_and_unescapes_names() {
        let csv = format!(
            "{HEADER}\"100% Orange Juice\",282800,2,,,94,94,91,8776,2013-09-10\n\"A \"\"Quoted\"\", Game\",999999999,1.5,,,88,87,80,42,2026-01-02\n"
        );
        let result = replace_from_csv(&general_catalogue(), &csv).unwrap();

        assert_eq!(result.entries, 2);
        assert_eq!(result.matched, 1);
        assert_eq!(result.added, 1);
        assert_eq!(result.games.len(), 2);
        assert_eq!(result.games[0].name, "100% Orange Juice");
        assert!(!result.games[0].tags.is_empty());
        assert!(result.games[0].general.is_some());
        let added = &result.games[1];
        assert_eq!(added.id, "999999999");
        assert_eq!(added.name, "A \"Quoted\", Game");
        assert_eq!(added.mins, 90);
        assert_eq!(added.group, "general");
        assert!(added.tags.is_empty());
        assert!(added.why.is_empty());
        assert!(added.general.is_none());
        assert_eq!(added.score, Some(87));
        assert_eq!(added.positive, Some(88));
        assert_eq!(added.reviews, Some(42));
        assert_eq!(added.release.as_deref(), Some("2026-01-02"));
    }

    #[test]
    fn general_mode_excludes_known_roguelites() {
        let csv =
            format!("{HEADER}20 Minutes Till Dawn,1966900,12.5,,,91,91,89,12972,2023-06-08\n");
        let result = replace_from_csv(&general_catalogue(), &csv).unwrap();

        assert_eq!(result.entries, 1);
        assert_eq!(result.matched, 0);
        assert_eq!(result.added, 0);
        assert!(result.games.is_empty());
    }

    #[test]
    fn empty_and_malformed_csv_return_clear_errors() {
        let empty = replace_from_csv(&catalogue(), "").unwrap_err();
        assert!(empty.contains("empty"));

        let header_only = replace_from_csv(&catalogue(), HEADER).unwrap_err();
        assert!(header_only.contains("no game rows"));

        let missing_id = replace_from_csv(&catalogue(), "game,hours\nTest,1\n").unwrap_err();
        assert!(missing_id.contains("required `id` column"));

        let malformed = replace_from_csv(&catalogue(), "game,id,hours\n\"Unterminated,1966900,1\n")
            .unwrap_err();
        assert!(malformed.contains("Could not parse Steam CSV"));
    }
}
