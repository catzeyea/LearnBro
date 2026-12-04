//! Moodle-Verbindungsdaten im Datenordner (`moodle.json`).
//!
//! Enthält nur Basis-URL und Benutzername, **nie** Token oder Passwort.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Dateiname im Datenordner.
pub const CONFIG_FILE: &str = "moodle.json";

/// Gespeicherte Verbindung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoodleConfig {
    pub base_url: String,
    pub username: String,
}

/// Pfad der Konfigurationsdatei.
pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE)
}

impl MoodleConfig {
    /// Lädt die Konfiguration, `None` wenn noch kein Login erfolgt ist.
    pub fn load(data_dir: &Path) -> Result<Option<Self>> {
        let p = config_path(data_dir);
        if !p.exists() {
            return Ok(None);
        }
        let s = std::fs::read_to_string(&p)?;
        serde_json::from_str(&s)
            .map(Some)
            .map_err(|e| Error::InvalidInput(format!("{} ist ungültig: {e}", p.display())))
    }

    /// Speichert die Konfiguration.
    pub fn save(&self, data_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let s =
            serde_json::to_string_pretty(self).map_err(|e| Error::InvalidInput(e.to_string()))?;
        std::fs::write(config_path(data_dir), s)?;
        Ok(())
    }
}
