//! Living System core: telemetry collection, normalization, correlation,
//! historical storage, baseline comparison and the UI view model.
//!
//! Milestone 1 implements the network and process regions using native Windows
//! APIs. The remaining regions are deliberately reported as not collected.

pub mod baseline;
pub mod collect;
pub mod engine;
pub mod enrich;
pub mod model;
pub mod net;
pub mod settings;
pub mod store;
pub mod win;

pub use engine::{Engine, ViewState};

use std::path::PathBuf;

/// `%LOCALAPPDATA%\LivingSystem` on Windows, with a local fallback for tests.
pub fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let path = PathBuf::from(local).join("LivingSystem");
        if std::fs::create_dir_all(&path).is_ok() {
            return path;
        }
    }
    let fallback = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("living-system-data");
    let _ = std::fs::create_dir_all(&fallback);
    fallback
}

pub fn database_path() -> PathBuf {
    data_dir().join("living.db")
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
