#![warn(clippy::all, rust_2018_idioms)]

mod app;
pub use app::SamsaraApp;
#[cfg(not(target_arch = "wasm32"))]
pub use app::{bake_presets, set_target};
#[cfg(target_arch = "wasm32")]
pub use app::worker_entry;
