//! Rückmeldungen zur Zweiten Meinung (#137), siehe [`crate::opinion`].

use rusqlite::params;

use super::Db;
use crate::error::{Error, Result};
use crate::ids;

/// Eine gespeicherte Rückmeldung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    pub purpose: String,
    pub model_a: String,
    pub model_b: String,
    /// `a`, `b` oder `same`
    pub better: String,
}

impl Db {
    /// Speichert, welche Antwort besser war (`a`, `b`, `same`).
    pub fn opinion_feedback_add(
        &mut self,
        subject_id: &str,
        purpose: &str,
        model_a: &str,
        model_b: &str,
        better: &str,
    ) -> Result<()> {
        if !matches!(better, "a" | "b" | "same") {
            return Err(Error::InvalidInput(format!("unbekannte Wahl „{better}“")));
        }
        self.conn.execute(
            "INSERT INTO opinion_feedback (id, subject_id, purpose, model_a, model_b, better, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![ids::new_id("opn"), subject_id, purpose, model_a, model_b, better, super::now()],
        )?;
        Ok(())
    }

    /// Alle Rückmeldungen (für die Auswertung).
    pub fn opinion_feedback_list(&self) -> Result<Vec<Feedback>> {
        let mut st = self.conn.prepare(
            "SELECT purpose, model_a, model_b, better FROM opinion_feedback ORDER BY created_at, id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Feedback {
                purpose: r.get(0)?,
                model_a: r.get(1)?,
                model_b: r.get(2)?,
                better: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
