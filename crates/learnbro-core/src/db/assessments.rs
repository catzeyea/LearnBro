//! Datenbankzugriff für Arbeiten (#127), siehe [`crate::assessment`].

use rusqlite::{params, OptionalExtension};

use super::Db;
use crate::assessment::{clean, Assessment, AssessmentInput};
use crate::error::{Error, Result};
use crate::ids;
use crate::parse::chunk::headings;

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Assessment> {
    let topics: String = r.get(6)?;
    Ok(Assessment {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        title: r.get(2)?,
        kind: r.get(3)?,
        due_date: r.get(4)?,
        notes: r.get(7)?,
        topics: serde_json::from_str(&topics).unwrap_or_default(),
        status: r.get(5)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

const COLS: &str =
    "id, subject_id, title, kind, due_date, status, topics, notes, created_at, updated_at";

impl Db {
    /// Legt eine Arbeit an.
    pub fn assessment_create(&mut self, input: &AssessmentInput) -> Result<Assessment> {
        let (title, topics) = clean(input)?;
        let id = ids::new_id("asm");
        let now = super::now();
        let due = input.due_date.clone().filter(|d| !d.is_empty());
        self.conn.execute(
            "INSERT INTO assessments (id, subject_id, title, kind, due_date, topics, notes, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
            params![id, input.subject_id, title, input.kind, due, serde_json::to_string(&topics).unwrap_or_else(|_| "[]".into()), input.notes, input.status.as_deref().unwrap_or("entwurf"), now],
        )?;
        self.assessment_get(&id)?
            .ok_or_else(|| Error::NotFound("Arbeit".into()))
    }

    /// Ändert eine Arbeit (alle Felder aus der Eingabe, `status` nur wenn gesetzt).
    pub fn assessment_update(&mut self, id: &str, input: &AssessmentInput) -> Result<Assessment> {
        let (title, topics) = clean(input)?;
        let due = input.due_date.clone().filter(|d| !d.is_empty());
        let n = self.conn.execute(
            "UPDATE assessments SET title = ?2, kind = ?3, due_date = ?4, topics = ?5, notes = ?6,
                    status = COALESCE(?7, status), updated_at = ?8, subject_id = ?9 WHERE id = ?1",
            params![
                id,
                title,
                input.kind,
                due,
                serde_json::to_string(&topics).unwrap_or_else(|_| "[]".into()),
                input.notes,
                input.status,
                super::now(),
                input.subject_id
            ],
        )?;
        if n == 0 {
            return Err(Error::NotFound("Arbeit".into()));
        }
        self.assessment_get(id)?
            .ok_or_else(|| Error::NotFound("Arbeit".into()))
    }

    /// Löscht eine Arbeit.
    pub fn assessment_delete(&mut self, id: &str) -> Result<()> {
        if self
            .conn
            .execute("DELETE FROM assessments WHERE id = ?1", [id])?
            == 0
        {
            return Err(Error::NotFound("Arbeit".into()));
        }
        Ok(())
    }

    /// Eine Arbeit.
    pub fn assessment_get(&self, id: &str) -> Result<Option<Assessment>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {COLS} FROM assessments WHERE id = ?1"),
                [id],
                row,
            )
            .optional()?)
    }

    /// Themenvorschläge aus dem Material eines Fachs (#128): erst die Abschnitte
    /// (z. B. aus Moodle), dann die Überschriften im Text. Ohne Doppelte, höchstens `limit`.
    pub fn topic_suggestions(&self, subject_id: &str, limit: usize) -> Result<Vec<String>> {
        let items = self.list_items(subject_id)?;
        let mut found: Vec<String> = items.iter().filter_map(|i| i.section.clone()).collect();
        for item in &items {
            for chunk in self.list_chunks(&item.id)? {
                found.extend(headings(&chunk.text));
            }
        }
        let mut seen = std::collections::HashSet::new();
        Ok(found
            .into_iter()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty() && seen.insert(t.to_lowercase()))
            .take(limit)
            .collect())
    }

    /// Alle Arbeiten (optional eines Fachs), nach Datum aufsteigend, ohne Datum zuletzt.
    pub fn assessment_list(&self, subject_id: Option<&str>) -> Result<Vec<Assessment>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT {COLS} FROM assessments WHERE (?1 IS NULL OR subject_id = ?1)
             ORDER BY due_date IS NULL, due_date, created_at"
        ))?;
        let rows = st.query_map([subject_id], row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
