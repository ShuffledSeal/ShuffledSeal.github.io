use crate::model::{Filters, Game, Preferences, TierSnapshot};
use crate::{general, import, recommender};
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

/// Run the same tier-driven engine used by the native Axum application.
/// All input stays in the browser; no library or tier data is uploaded.
#[wasm_bindgen]
pub fn recommend_json(
    games_json: &str,
    tiers_json: &str,
    preferences_json: &str,
    filters_json: &str,
) -> Result<String, JsValue> {
    let games: Vec<Game> = serde_json::from_str(games_json).map_err(js_error)?;
    let tiers: TierSnapshot = serde_json::from_str(tiers_json).map_err(js_error)?;
    let preferences: Preferences = serde_json::from_str(preferences_json).map_err(js_error)?;
    let parsed_filters: Filters = serde_json::from_str(filters_json).map_err(js_error)?;
    let filters = parsed_filters.sanitised();
    let recommendations = recommender::recommend(&games, &preferences, &filters.base(), &tiers);
    let visible = recommender::filter_library(recommendations.clone(), &preferences, &filters);
    let profile = recommender::profile(&games, &tiers);
    let contrast = recommender::contrast(&games, &preferences, &filters, &tiers);
    let ranked_games = tiers
        .tiers
        .iter()
        .map(|tier| tier.games.len())
        .sum::<usize>();
    serde_json::to_string(&json!({
        "recommendations": recommendations,
        "visible": visible,
        "profile": profile,
        "neighbourhoods": recommender::neighbourhoods(&games, &tiers),
        "contrast": contrast,
        "ranked_games": ranked_games,
        "engine": "Rust WebAssembly · hybrid v2",
    }))
    .map_err(js_error)
}

/// General Steam recommendations using rarity-weighted genres and community tags.
#[wasm_bindgen]
pub fn general_recommend_json(
    games_json: &str,
    preferences_json: &str,
    filters_json: &str,
) -> Result<String, JsValue> {
    let games: Vec<Game> = serde_json::from_str(games_json).map_err(js_error)?;
    let preferences: Preferences = serde_json::from_str(preferences_json).map_err(js_error)?;
    let parsed: Filters = serde_json::from_str(filters_json).map_err(js_error)?;
    let filters = parsed.sanitised();
    let (recommendations, visible, profile) =
        general::recommend_bundle(&games, &preferences, &filters);
    serde_json::to_string(&json!({
        "recommendations": &recommendations,
        "visible": &visible,
        "profile": profile,
        "ranked_games": 0,
        "engine": "Rust WebAssembly · general library",
    }))
    .map_err(js_error)
}

/// Read a JSON backup exported from the standalone tier list. Extra board
/// settings are intentionally ignored; only version and tier placements matter.
#[wasm_bindgen]
pub fn normalise_tiers_json(input: &str) -> Result<String, JsValue> {
    let value: Value = serde_json::from_str(input).map_err(js_error)?;
    let snapshot: TierSnapshot = serde_json::from_value(value).map_err(js_error)?;
    serde_json::to_string(&snapshot).map_err(js_error)
}

/// Replace the current catalogue with the uploaded Steam library, also in Rust.
#[wasm_bindgen]
pub fn apply_csv_json(games_json: &str, csv_text: &str) -> Result<String, JsValue> {
    let games: Vec<Game> = serde_json::from_str(games_json).map_err(js_error)?;
    let replacement = import::replace_from_csv(&games, csv_text).map_err(js_error)?;
    let output = replacement.games.len();
    serde_json::to_string(&json!({
        "games": replacement.games,
        "entries": replacement.entries,
        "matched": replacement.matched,
        "added": replacement.added,
        "output": output,
    }))
    .map_err(js_error)
}

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
