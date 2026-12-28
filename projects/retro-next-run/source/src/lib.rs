//! Offline, deterministic Retro Next Run core shared by native and WASM.
//! Personal files enter only through explicit runtime imports; public artifacts
//! should embed only the generic catalogue and synthetic demo.

pub mod device_import;
pub mod engine;
pub mod error;
pub mod evaluation;
pub mod features;
pub mod import;
pub mod model;
pub mod recommend;
pub mod scanner;
pub mod ui;
pub mod validate;

#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(target_arch = "wasm32")]
pub use wasm::WasmEngine;

pub use engine::{CatalogueMetadata, Engine, EngineCall};
pub use error::{CoreError, Result};
pub use model::*;
pub use recommend::{
    blend_alpha, left_bonus, Recommendation, RecommendationResponse, ScoreComponents, ScoreMode,
    ALGORITHM_VERSION,
};
