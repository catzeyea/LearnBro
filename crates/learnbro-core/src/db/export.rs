//! Abfragen für den Export des Lernpakets (#29).

use super::Db;
use crate::error::Result;

impl Db {
    /// IDs der Aufgaben eines Fachs, ohne abgelehnte, in Erstellungsreihenfolge.
    pub fn list_question_ids(&self, subject_id: &str) -> Result<Vec<String>> {
        let mut st = self.conn.prepare(
            "SELECT id FROM questions WHERE subject_id = ?1 AND status != 'rejected'
             ORDER BY created_at, rowid",
        )?;
        let rows = st.query_map([subject_id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// IDs der Karten eines Fachs in Erstellungsreihenfolge (ohne als fehlerhaft gemeldete).
    pub fn list_card_ids(&self, subject_id: &str) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT id FROM cards WHERE subject_id = ?1 AND status = 'ok' ORDER BY created_at, rowid")?;
        let rows = st.query_map([subject_id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ist die Aufgabe veraltet (Material hat sich geändert)?
    pub fn question_is_stale(&self, id: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT stale FROM questions WHERE id = ?1", [id], |r| {
                r.get::<_, i64>(0)
            })?
            == 1)
    }
}
