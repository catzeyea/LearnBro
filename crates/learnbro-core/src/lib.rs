//! LearnBro-Kernbibliothek.
//!
//! Enthält die gesamte Logik (Import, Wissensbasis, Generierung) und kennt
//! keine Oberfläche. CLI und App binden diese Bibliothek ein.

pub mod ai_setup;
pub mod ai_usage;
pub mod ampel;
pub mod assessment;
pub mod assistant;
pub mod cards;
pub mod crosscheck;
pub mod db;
pub mod error;
pub mod examgen;
pub mod exercise;
pub mod hardware;
pub mod ids;
pub mod import;
pub mod llm;
pub mod model;
pub mod moodle;
pub mod opinion;
pub mod package;
pub mod parse;
pub mod paths;
pub mod plan;
pub mod probe;
pub mod rag;
pub mod redact;
pub mod scheduler;
pub mod secret;
pub mod settings;
pub mod sheet;
pub mod study;
pub mod studyplan;
pub mod teams;
pub mod transport;
pub mod weakness;

pub use db::Db;
pub use error::{Error, Result};
pub use secret::Secret;

/// Version der Bibliothek (aus Cargo.toml).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
