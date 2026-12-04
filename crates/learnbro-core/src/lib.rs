//! LearnBro-Kernbibliothek.
//!
//! Enthält die gesamte Logik (Import, Wissensbasis, Generierung) und kennt
//! keine Oberfläche. CLI und App binden diese Bibliothek ein.

pub mod error;
pub mod secret;

pub use error::{Error, Result};
pub use secret::Secret;

/// Version der Bibliothek (aus Cargo.toml).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
