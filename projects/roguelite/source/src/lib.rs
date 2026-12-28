pub const ROGUELITE_ALGORITHM_VERSION: &str = "roguelite-tier-v1";
pub const GENERAL_ALGORITHM_VERSION: &str = "general-v2";

pub mod general;
pub mod import;
pub mod model;
pub mod recommender;

#[cfg(not(target_arch = "wasm32"))]
pub mod evaluation;
#[cfg(not(target_arch = "wasm32"))]
pub mod library;

#[cfg(target_arch = "wasm32")]
mod wasm;
