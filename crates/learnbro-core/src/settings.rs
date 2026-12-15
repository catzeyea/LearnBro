//! Einstellungen der Oberfläche (#78), z.B. das Tagesziel. Liegen als
//! `app.json` im Datenordner. Geheimnisse gehören hier nie hinein.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

const FILE: &str = "app.json";
/// Obergrenze fürs Tagesziel (Schutz vor Tippfehlern).
pub const MAX_DAILY_GOAL: u32 = 500;
/// Vorgabe: 20 Karten am Tag.
pub const DEFAULT_DAILY_GOAL: u32 = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Wie viele Karten am Tag gelernt werden sollen (0 = kein Ziel).
    pub daily_goal: u32,
    /// Lernserie (Streak) auf der Startseite zeigen. Wer keinen Druck will, schaltet sie ab.
    pub show_streak: bool,
    /// Das Tagesziel um den heutigen Teil des Lernplans der nächsten Arbeit erhöhen (#139).
    pub goal_from_plan: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            daily_goal: DEFAULT_DAILY_GOAL,
            show_streak: true,
            goal_from_plan: true,
        }
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

impl AppSettings {
    /// Lädt `app.json`, sonst Standardwerte. Eine kaputte Datei ist ein Fehler
    /// mit Pfad, damit sie niemand still überschreibt.
    pub fn load(data_dir: &Path) -> Result<Self> {
        let p = path(data_dir);
        if !p.exists() {
            return Ok(Self::default());
        }
        let s = std::fs::read_to_string(&p)?;
        serde_json::from_str(&s)
            .map_err(|e| Error::InvalidInput(format!("{} ist ungültig: {e}", p.display())))
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let s =
            serde_json::to_string_pretty(self).map_err(|e| Error::InvalidInput(e.to_string()))?;
        std::fs::write(path(data_dir), s)?;
        Ok(())
    }
}

/// Setzt das Tagesziel (0 bis [`MAX_DAILY_GOAL`]).
pub fn set_daily_goal(data_dir: &Path, goal: u32) -> Result<AppSettings> {
    if goal > MAX_DAILY_GOAL {
        return Err(Error::InvalidInput(format!(
            "Das Tagesziel darf höchstens {MAX_DAILY_GOAL} Karten sein."
        )));
    }
    let mut s = AppSettings::load(data_dir)?;
    s.daily_goal = goal;
    s.save(data_dir)?;
    Ok(s)
}

/// Lernserie ein- oder ausblenden.
pub fn set_show_streak(data_dir: &Path, show: bool) -> Result<AppSettings> {
    let mut s = AppSettings::load(data_dir)?;
    s.show_streak = show;
    s.save(data_dir)?;
    Ok(s)
}

/// Schaltet ein, ob der Lernplan das Tagesziel erhöht.
pub fn set_goal_from_plan(data_dir: &Path, on: bool) -> Result<AppSettings> {
    let mut s = AppSettings::load(data_dir)?;
    s.goal_from_plan = on;
    s.save(data_dir)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("lb_set_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn defaults_roundtrip_and_validation() {
        let dir = temp_dir();
        assert_eq!(AppSettings::load(&dir).unwrap().daily_goal, 20);
        assert_eq!(set_daily_goal(&dir, 35).unwrap().daily_goal, 35);
        assert_eq!(AppSettings::load(&dir).unwrap().daily_goal, 35);
        assert_eq!(set_daily_goal(&dir, 0).unwrap().daily_goal, 0);
        assert!(set_daily_goal(&dir, 501).is_err());
        assert_eq!(AppSettings::load(&dir).unwrap().daily_goal, 0, "bleibt");
        std::fs::write(path(&dir), "kaputt").unwrap();
        assert!(AppSettings::load(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_fields_and_missing_fields_are_tolerated() {
        let dir = temp_dir();
        std::fs::write(path(&dir), r#"{"spaeter_neu": 1}"#).unwrap();
        assert_eq!(AppSettings::load(&dir).unwrap(), AppSettings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
