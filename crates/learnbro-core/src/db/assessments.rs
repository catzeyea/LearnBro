//! Datenbankzugriff für Arbeiten (#127), siehe [`crate::assessment`].

use rusqlite::{params, OptionalExtension};

use super::Db;
use crate::assessment::{clean, Assessment, AssessmentInput};
use crate::error::{Error, Result};
use crate::ids;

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
        done_topics: serde_json::from_str(&r.get::<_, String>(10)?).unwrap_or_default(),
        grade: r.get(11)?,
        result_notes: r.get(12)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}

const COLS: &str =
    "id, subject_id, title, kind, due_date, status, topics, notes, created_at, updated_at, done_topics, grade, result_notes";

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
                    status = COALESCE(?7, status), updated_at = ?8 WHERE id = ?1",
            params![
                id,
                title,
                input.kind,
                due,
                serde_json::to_string(&topics).unwrap_or_else(|_| "[]".into()),
                input.notes,
                input.status,
                super::now()
            ],
        )?;
        if n == 0 {
            return Err(Error::NotFound("Arbeit".into()));
        }
        self.assessment_get(id)?
            .ok_or_else(|| Error::NotFound("Arbeit".into()))
    }

    /// Hakt ein Thema ab oder wieder auf. Das Thema muss zur Arbeit gehören.
    pub fn assessment_set_topic_done(&mut self, id: &str, topic: &str, done: bool) -> Result<()> {
        let a = self
            .assessment_get(id)?
            .ok_or_else(|| Error::NotFound("Arbeit".into()))?;
        let topic = topic.trim();
        let Some(canonical) = a.topics.iter().find(|t| t.eq_ignore_ascii_case(topic)) else {
            return Err(Error::InvalidInput(format!(
                "„{topic}“ gehört nicht zu dieser Arbeit"
            )));
        };
        let mut list: Vec<String> = a
            .done_topics
            .into_iter()
            .filter(|t| !t.eq_ignore_ascii_case(canonical))
            .collect();
        if done {
            list.push(canonical.clone());
        }
        self.conn.execute(
            "UPDATE assessments SET done_topics = ?2, updated_at = ?3 WHERE id = ?1",
            params![
                id,
                serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()),
                super::now()
            ],
        )?;
        Ok(())
    }

    /// Trägt Note/Ergebnis und Notizen nach der Arbeit ein; der Status wird „geschrieben“.
    pub fn assessment_set_result(
        &mut self,
        id: &str,
        grade: Option<&str>,
        notes: &str,
    ) -> Result<()> {
        let grade = grade.map(str::trim).filter(|g| !g.is_empty());
        let n = self.conn.execute(
            "UPDATE assessments SET grade = ?2, result_notes = ?3, status = 'geschrieben', updated_at = ?4 WHERE id = ?1",
            params![id, grade, notes.trim(), super::now()],
        )?;
        if n == 0 {
            return Err(Error::NotFound("Arbeit".into()));
        }
        Ok(())
    }

    /// Ordnet ein Material (z. B. Foto-Mitschrift) einer Arbeit zu.
    pub fn assessment_add_item(&mut self, assessment_id: &str, item_id: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO assessment_items (assessment_id, item_id) VALUES (?1, ?2)",
            params![assessment_id, item_id],
        )?;
        Ok(())
    }

    /// Material-Einträge einer Arbeit (Titel, ID), in der Reihenfolge der Anlage.
    pub fn assessment_items(&self, assessment_id: &str) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare(
            "SELECT i.id, i.title FROM assessment_items a JOIN items i ON i.id = a.item_id
             WHERE a.assessment_id = ?1 ORDER BY i.created_at, i.id",
        )?;
        let rows = st.query_map([assessment_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Ordnet eine Probearbeit (Übungsblatt) einer Arbeit zu und setzt ihren Titel.
    pub fn assessment_add_exam(
        &mut self,
        assessment_id: &str,
        exam_id: &str,
        title: &str,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE exams SET title = ?2 WHERE id = ?1",
            params![exam_id, title],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO assessment_exams (assessment_id, exam_id) VALUES (?1, ?2)",
            params![assessment_id, exam_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Probearbeiten einer Arbeit (ID, Titel, Zeitlimit in Minuten), älteste zuerst.
    pub fn assessment_exams(
        &self,
        assessment_id: &str,
    ) -> Result<Vec<(String, String, Option<i64>)>> {
        let mut st = self.conn.prepare(
            "SELECT e.id, e.title, e.time_limit_minutes FROM assessment_exams a
             JOIN exams e ON e.id = a.exam_id WHERE a.assessment_id = ?1
             ORDER BY e.created_at, e.id",
        )?;
        let rows = st.query_map([assessment_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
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
