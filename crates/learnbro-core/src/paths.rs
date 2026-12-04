//! Datenordner.
//!
//! Reihenfolge:
//! 1. ausdrücklich übergebener Pfad (CLI `--data-dir`)
//! 2. Umgebungsvariable `LEARNBRO_DATA_DIR`
//! 3. Betriebssystem-Standard über `directories`
//!    (https://docs.rs/directories), unter Linux nach XDG
//!    (`$XDG_DATA_HOME/learnbro`, meist `~/.local/share/learnbro`).

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Name der Umgebungsvariable für den Datenordner.
pub const DATA_DIR_ENV: &str = "LEARNBRO_DATA_DIR";
/// Dateiname der Datenbank im Datenordner.
pub const DB_FILE: &str = "learnbro.db";

/// Bestimmt den Datenordner (legt ihn nicht an).
pub fn data_dir(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    if let Some(p) = std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(p));
    }
    directories::ProjectDirs::from("", "", "learnbro")
        .map(|d| d.data_dir().to_path_buf())
        .ok_or_else(|| Error::InvalidInput("kein Home-Verzeichnis gefunden".into()))
}

/// Unterordner für heruntergeladene Dateien.
pub const FILES_DIR: &str = "files";

/// Ordner für heruntergeladene Dateien im Datenordner.
pub fn files_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(FILES_DIR)
}

/// Pfad der Datenbank im Datenordner.
pub fn db_path(data_dir: &Path) -> PathBuf {
    data_dir.join(DB_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_path_wins() {
        let p = data_dir(Some(Path::new("/tmp/lb"))).unwrap();
        assert_eq!(p, PathBuf::from("/tmp/lb"));
        assert_eq!(db_path(&p), PathBuf::from("/tmp/lb/learnbro.db"));
    }
}
