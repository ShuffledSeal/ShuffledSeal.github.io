pub const ROGUELITE_ALGORITHM_VERSION: &str = "roguelite-hybrid-v2";
pub const GENERAL_ALGORITHM_VERSION: &str = "general-v2";

pub mod general;
pub mod graph;
pub mod hybrid;
pub mod import;
pub mod model;
pub mod recommender;
pub mod semantic;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod legacy_v5;

#[cfg(not(target_arch = "wasm32"))]
pub mod evaluation;
#[cfg(not(target_arch = "wasm32"))]
pub mod library;

#[cfg(target_arch = "wasm32")]
mod wasm;
