#![allow(dead_code)]

use retro_next_core::evaluation::{synthetic_catalogue, synthetic_device};
use retro_next_core::{
    AnchorSource, AvailabilityScope, DeviceEntry, DeviceResolution, Engine, RecommendationRequest,
    Result, TasteAnchor, UserState,
};

pub fn engine_with_device() -> Engine {
    let mut engine = Engine::from_catalogue(synthetic_catalogue()).unwrap();
    engine
        .commit_device(synthetic_device(engine.catalogue()))
        .unwrap();
    engine
}

pub fn request() -> RecommendationRequest {
    RecommendationRequest {
        limit: 10,
        availability: vec![AvailabilityScope::OnDevice],
        include_contrast: false,
        ..RecommendationRequest::default()
    }
}

pub fn anchor(id: u64, minutes: Option<u64>, tags: &[&str]) -> TasteAnchor {
    TasteAnchor {
        id: format!("steam:{id}"),
        source: AnchorSource::Steam,
        label: format!("Synthetic {id}"),
        playtime_minutes: minutes,
        preference_tags: tags.iter().map(|tag| (*tag).into()).collect(),
        enabled: true,
        global_median_minutes: None,
    }
}

pub fn replace_anchors(engine: &mut Engine, anchors: Vec<TasteAnchor>) {
    let state = UserState {
        taste_anchors: anchors,
        ..UserState::default()
    };
    engine
        .replace_state_json(&serde_json::to_string(&state).unwrap())
        .unwrap();
}

pub fn entry_for(device: &DeviceResolution, work_id: &str, suffix: &str) -> DeviceEntry {
    let mut entry = device
        .entries
        .iter()
        .find(|entry| entry.catalogue_work_id.as_deref() == Some(work_id))
        .unwrap()
        .clone();
    entry.device_entry_id = format!("{}-{suffix}", entry.device_entry_id);
    entry
}

pub fn empty_device(catalogue_revision: &str) -> DeviceResolution {
    DeviceResolution {
        schema_version: "1.0".into(),
        catalogue_revision: catalogue_revision.into(),
        private: true,
        distribution: "Synthetic test only".into(),
        source_device_sha256: None,
        limitations: vec!["Synthetic filenames only".into()],
        summary: serde_json::json!({"synthetic": true}),
        entries: vec![],
        present_work_ids: Default::default(),
        unresolved_entry_ids: vec![],
    }
}

pub fn ids(response: &retro_next_core::RecommendationResponse) -> Vec<&str> {
    response
        .main
        .iter()
        .map(|recommendation| recommendation.work.id.as_str())
        .collect()
}

pub fn json_result<T: serde::Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string(value)?)
}
