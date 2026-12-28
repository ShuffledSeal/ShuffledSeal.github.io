use crate::engine::Engine;
use crate::model::{RecommendationRequest, StateAction};
use crate::CoreError;
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn js_error(error: CoreError) -> JsValue {
    JsValue::from_str(&error.message)
}

fn parse_json<T: DeserializeOwned>(json: &str) -> std::result::Result<T, JsValue> {
    serde_json::from_str(json)
        .map_err(CoreError::from)
        .map_err(js_error)
}

fn to_json<T: Serialize>(value: &T) -> std::result::Result<String, JsValue> {
    serde_json::to_string(value)
        .map_err(CoreError::from)
        .map_err(js_error)
}

/// Long-lived browser engine. The catalogue is parsed and feature-prepared by
/// the constructor; JS only transports files, persistence and DOM updates.
#[wasm_bindgen(js_name = Engine)]
pub struct WasmEngine {
    core: Engine,
}

#[wasm_bindgen(js_class = Engine)]
impl WasmEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(catalogue_json: &str) -> std::result::Result<WasmEngine, JsValue> {
        Engine::from_catalogue_json(catalogue_json)
            .map(|core| Self { core })
            .map_err(js_error)
    }

    pub fn dispatch(&mut self, call_json: &str) -> std::result::Result<String, JsValue> {
        self.core.dispatch_json(call_json).map_err(js_error)
    }

    pub fn recommend(&self, request_json: &str) -> std::result::Result<String, JsValue> {
        let request: RecommendationRequest = serde_json::from_str(request_json)
            .map_err(CoreError::from)
            .map_err(js_error)?;
        serde_json::to_string(&self.core.recommend(&request).map_err(js_error)?)
            .map_err(CoreError::from)
            .map_err(js_error)
    }

    pub fn state_action(&mut self, action_json: &str) -> std::result::Result<String, JsValue> {
        let action: StateAction = serde_json::from_str(action_json)
            .map_err(CoreError::from)
            .map_err(js_error)?;
        self.core.apply_state_action(action).map_err(js_error)?;
        self.core.export_state_json().map_err(js_error)
    }

    pub fn replace_state(&mut self, state_json: &str) -> std::result::Result<(), JsValue> {
        self.core.replace_state_json(state_json).map_err(js_error)
    }

    pub fn export_state(&self) -> std::result::Result<String, JsValue> {
        self.core.export_state_json().map_err(js_error)
    }

    pub fn preview_steam(
        &self,
        hours_csv: &str,
        rich_csv: &str,
    ) -> std::result::Result<String, JsValue> {
        serde_json::to_string(
            &self
                .core
                .preview_steam_csv(hours_csv, rich_csv)
                .map_err(js_error)?,
        )
        .map_err(CoreError::from)
        .map_err(js_error)
    }

    pub fn commit_steam(
        &mut self,
        hours_csv: &str,
        rich_csv: &str,
    ) -> std::result::Result<String, JsValue> {
        serde_json::to_string(
            &self
                .core
                .commit_steam_csv(hours_csv, rich_csv)
                .map_err(js_error)?,
        )
        .map_err(CoreError::from)
        .map_err(js_error)
    }

    pub fn preview_device(&self, resolution_json: &str) -> std::result::Result<String, JsValue> {
        serde_json::to_string(
            &self
                .core
                .preview_device_json(resolution_json)
                .map_err(js_error)?,
        )
        .map_err(CoreError::from)
        .map_err(js_error)
    }

    pub fn commit_device(&mut self, resolution_json: &str) -> std::result::Result<String, JsValue> {
        serde_json::to_string(
            &self
                .core
                .commit_device_json(resolution_json)
                .map_err(js_error)?,
        )
        .map_err(CoreError::from)
        .map_err(js_error)
    }

    pub fn remove_device(&mut self) -> std::result::Result<String, JsValue> {
        self.core.remove_device();
        serde_json::to_string(&self.core.metadata())
            .map_err(CoreError::from)
            .map_err(js_error)
    }

    pub fn load_preference_baseline(
        &mut self,
        baseline_json: &str,
    ) -> std::result::Result<(), JsValue> {
        self.core
            .load_preference_baseline_json(baseline_json)
            .map_err(js_error)
    }

    pub fn load_demo(&mut self, demo_json: &str) -> std::result::Result<(), JsValue> {
        self.core.load_demo_json(demo_json).map_err(js_error)
    }

    pub fn evaluate(&self) -> std::result::Result<String, JsValue> {
        to_json(&crate::evaluation::evaluate().map_err(js_error)?)
    }

    pub fn health(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.health())
    }

    pub fn reload_catalogue(
        &mut self,
        catalogue_json: &str,
        demo_json: &str,
    ) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .reload_catalogue(catalogue_json, demo_json)
                .map_err(js_error)?,
        )
    }

    pub fn get_platforms(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.get_platforms())
    }

    pub fn get_work(&self, work_id: &str) -> std::result::Result<String, JsValue> {
        to_json(&self.core.get_work(work_id).map_err(js_error)?)
    }

    pub fn get_taste_profile(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.get_taste_profile())
    }

    pub fn get_library(&self, request_json: &str) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .get_library(&parse_json(request_json)?)
                .map_err(js_error)?,
        )
    }

    pub fn set_work_state(
        &mut self,
        work_id: &str,
        state_json: &str,
    ) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .set_work_state(work_id, parse_json(state_json)?)
                .map_err(js_error)?,
        )
    }

    pub fn set_owned_elsewhere(
        &mut self,
        work_id: &str,
        value: bool,
    ) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .set_owned_elsewhere(work_id, value)
                .map_err(js_error)?,
        )
    }

    pub fn get_recommendations(&self, request_json: &str) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .get_recommendations(&parse_json(request_json)?)
                .map_err(js_error)?,
        )
    }

    pub fn get_tier_board(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.get_tier_board())
    }

    pub fn get_tier_pool(&self, request_json: &str) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .get_tier_pool(&parse_json(request_json)?)
                .map_err(js_error)?,
        )
    }

    pub fn tier_action(&mut self, action_json: &str) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .tier_action(parse_json(action_json)?)
                .map_err(js_error)?,
        )
    }

    pub fn export_tiers(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.export_tiers().map_err(js_error)?)
    }

    pub fn preview_tier_import(&mut self, json: &str) -> std::result::Result<String, JsValue> {
        to_json(&self.core.preview_tier_import(json))
    }

    pub fn commit_tier_import(&mut self, preview_id: &str) -> std::result::Result<String, JsValue> {
        to_json(&self.core.commit_tier_import(preview_id).map_err(js_error)?)
    }

    pub fn preview_steam_import(
        &mut self,
        wide_csv: &str,
        hours_csv: &str,
    ) -> std::result::Result<String, JsValue> {
        to_json(&self.core.preview_steam_import(wide_csv, hours_csv))
    }

    pub fn preview_steam_import_named(
        &mut self,
        wide_csv: &str,
        hours_csv: &str,
        wide_filename: Option<String>,
        hours_filename: Option<String>,
    ) -> std::result::Result<String, JsValue> {
        to_json(&self.core.preview_steam_import_named(
            wide_csv,
            hours_csv,
            wide_filename.as_deref(),
            hours_filename.as_deref(),
        ))
    }

    pub fn preview_device_import(
        &mut self,
        scanner_json: &str,
    ) -> std::result::Result<String, JsValue> {
        to_json(&self.core.preview_device_import(scanner_json))
    }

    pub fn preview_device_import_bytes(
        &mut self,
        input: &[u8],
        filename: Option<String>,
    ) -> std::result::Result<String, JsValue> {
        to_json(
            &self
                .core
                .preview_device_import_bytes(input, filename.as_deref()),
        )
    }

    pub fn commit_import(&mut self, preview_id: &str) -> std::result::Result<String, JsValue> {
        to_json(&self.core.commit_import(preview_id).map_err(js_error)?)
    }

    pub fn get_import_history(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.get_import_history())
    }

    pub fn export_local_data(&self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.export_local_data().map_err(js_error)?)
    }

    pub fn restore_local_data(&mut self, json: &str) -> std::result::Result<(), JsValue> {
        self.core.restore_local_data(json).map_err(js_error)
    }

    pub fn restore_unaffected_local_data(
        &mut self,
        json: &str,
    ) -> std::result::Result<(), JsValue> {
        self.core
            .restore_unaffected_local_data(json)
            .map_err(js_error)
    }

    pub fn reset_recommendations(&mut self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.reset_recommendations())
    }

    pub fn delete_all_local_data(&mut self) -> std::result::Result<String, JsValue> {
        to_json(&self.core.delete_all_local_data())
    }

    pub fn set_storage_available(
        &mut self,
        available: bool,
    ) -> std::result::Result<String, JsValue> {
        self.core.set_storage_available(available);
        self.health()
    }

    pub fn storage_keys(&self) -> std::result::Result<String, JsValue> {
        to_json(&Engine::storage_relative_keys())
    }
}
