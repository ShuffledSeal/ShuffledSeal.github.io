use crate::model::{Game, Library};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const CATALOGUE_JSON: &str = include_str!("../data/catalogue.json");

#[derive(Debug, Deserialize)]
struct CsvRow {
    #[allow(dead_code)]
    game: String,
    id: String,
    hours: Option<f64>,
    wilsonscore: Option<u8>,
    userscore: Option<u8>,
    userscore_count: Option<u64>,
    release_date: Option<String>,
}

pub fn load(data_dir: &Path, csv_path: Option<&Path>) -> Result<Library> {
    match csv_path {
        Some(path) => {
            let bytes = fs::read(path)
                .with_context(|| format!("Could not read Steam CSV at {}", path.display()))?;
            from_bytes(&bytes, "command-line CSV")
        }
        None => {
            let saved = data_dir.join("steam-library.csv");
            if saved.exists() {
                let bytes = fs::read(&saved)
                    .with_context(|| format!("Could not read {}", saved.display()))?;
                from_bytes(&bytes, "updated CSV")
            } else {
                embedded()
            }
        }
    }
}

/// Load the public bundled snapshot without reading or embedding a private CSV.
/// A saved `data/steam-library.csv` still takes precedence in `load`.
pub fn embedded() -> Result<Library> {
    let games: Vec<Game> = serde_json::from_str(CATALOGUE_JSON)
        .context("The embedded roguelite catalogue is invalid")?;
    let entries = games.len();
    Ok(Library {
        games,
        entries,
        label: "Bundled public demo · no saved Steam CSV".to_owned(),
    })
}

pub fn from_bytes(bytes: &[u8], source: &str) -> Result<Library> {
    let mut games: Vec<Game> = serde_json::from_str(CATALOGUE_JSON)
        .context("The embedded roguelite catalogue is invalid")?;
    let mut reader = csv::Reader::from_reader(bytes);
    let mut rows = HashMap::new();
    for result in reader.deserialize() {
        let row: CsvRow = result.context("Could not parse a row in the Steam CSV")?;
        rows.insert(row.id.clone(), row);
    }

    for game in &mut games {
        if let Some(row) = rows.get(&game.id) {
            game.mins = (row.hours.unwrap_or(0.0).max(0.0) * 60.0).round() as u32;
            game.score = row.wilsonscore;
            game.positive = row.userscore;
            game.reviews = row.userscore_count;
            game.release = row.release_date.clone();
        }
    }

    let entries = rows.len();
    Ok(Library {
        games,
        entries,
        label: format!("{entries}-game Steam library · {source}"),
    })
}

/// Reconstruct a CSV from the already-public bundled JSON snapshots for tests.
/// This deliberately avoids depending on a developer's private Steam export.
#[cfg(test)]
pub(crate) fn fixture_csv() -> Vec<u8> {
    let catalogue: Vec<Game> = serde_json::from_str(CATALOGUE_JSON).unwrap();
    let general: Vec<Game> =
        serde_json::from_str(include_str!("../data/general-library.json")).unwrap();
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record([
            "game",
            "id",
            "hours",
            "last_played",
            "metascore",
            "userscore",
            "wilsonscore",
            "sdbrating",
            "userscore_count",
            "release_date",
        ])
        .unwrap();
    for game in catalogue.iter().chain(&general) {
        let optional = |value: Option<u64>| value.map_or(String::new(), |v| v.to_string());
        writer
            .write_record([
                game.name.clone(),
                game.id.clone(),
                (f64::from(game.mins) / 60.0).to_string(),
                String::new(),
                String::new(),
                optional(game.positive.map(u64::from)),
                optional(game.score.map(u64::from)),
                String::new(),
                optional(game.reviews),
                game.release.clone().unwrap_or_default(),
            ])
            .unwrap();
    }
    writer.into_inner().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_public_fixture_and_quoted_titles() {
        let library = from_bytes(&fixture_csv(), "test").unwrap();
        assert_eq!(library.entries, 888);
        let sts2 = library
            .games
            .iter()
            .find(|game| game.id == "2868840")
            .unwrap();
        assert_eq!(sts2.mins, 30);
        let megabonk = library
            .games
            .iter()
            .find(|game| game.id == "3405340")
            .unwrap();
        assert_eq!(megabonk.mins, 138);
        assert_eq!(library.games.len(), 170);
    }

    #[test]
    fn accepts_csv_escaping_and_empty_playtime() {
        let input = b"game,id,hours,last_played,metascore,userscore,wilsonscore,sdbrating,userscore_count,release_date\n\"Cook, Serve, Delicious! 3?!\",1000030,,,79,93,92,88,1770,2020-10-14\n";
        let library = from_bytes(input, "test").unwrap();
        assert_eq!(library.entries, 1);
        assert!(library.games.iter().any(|game| game.id == "250900"));
    }
}
