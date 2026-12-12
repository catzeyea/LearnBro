//! Gespeicherte Prüfungsergebnisse (#132) und ihr Einfluss auf die Schwachstellen.

use rusqlite::params;

use super::{now, Db, ItemReviews};
use crate::error::{Error, Result};
use crate::ids;

/// Antwort auf eine Aufgabe in einem Versuch.
#[derive(Debug, Clone, PartialEq)]
pub struct AnswerRecord {
    pub question_id: String,
    pub answer: String,
    pub points: f64,
    pub max_points: f64,
}

/// Kopfzeile eines gespeicherten Versuchs.
#[derive(Debug, Clone, PartialEq)]
pub struct AttemptSummary {
    pub id: String,
    pub exam_id: String,
    pub exam_title: String,
    pub finished_at: i64,
    pub duration_secs: i64,
    pub timed_out: bool,
    pub got: f64,
    pub total: f64,
    pub grade: i64,
}

impl Db {
    /// Speichert einen Durchlauf samt Antworten in einer Transaktion.
    /// Punkte werden auf `0..=max_points` begrenzt. Gibt die Versuchs-ID zurück.
    pub fn save_attempt(
        &mut self,
        exam_id: &str,
        subject_id: &str,
        duration_secs: i64,
        timed_out: bool,
        grade: i64,
        answers: &[AnswerRecord],
    ) -> Result<String> {
        if answers.is_empty() {
            return Err(Error::InvalidInput("Keine Antworten zu speichern".into()));
        }
        let id = ids::new_id("att");
        let got: f64 = answers
            .iter()
            .map(|a| a.points.clamp(0.0, a.max_points))
            .sum();
        let total: f64 = answers.iter().map(|a| a.max_points).sum();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO exam_attempts (id, exam_id, subject_id, finished_at, duration_secs, timed_out, got, total, grade)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, exam_id, subject_id, now(), duration_secs.max(0), timed_out as i64, got, total, grade],
        )?;
        for a in answers {
            tx.execute(
                "INSERT INTO exam_attempt_answers (attempt_id, question_id, answer, points, max_points)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, a.question_id, a.answer, a.points.clamp(0.0, a.max_points), a.max_points],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Verlauf eines Fachs, neueste zuerst.
    pub fn list_attempts(&self, subject_id: &str) -> Result<Vec<AttemptSummary>> {
        let mut st = self.conn.prepare(
            "SELECT a.id, a.exam_id, e.title, a.finished_at, a.duration_secs, a.timed_out, a.got, a.total, a.grade
             FROM exam_attempts a JOIN exams e ON e.id = a.exam_id
             WHERE a.subject_id = ?1 ORDER BY a.finished_at DESC, a.rowid DESC",
        )?;
        let rows = st.query_map([subject_id], |r| {
            Ok(AttemptSummary {
                id: r.get(0)?,
                exam_id: r.get(1)?,
                exam_title: r.get(2)?,
                finished_at: r.get(3)?,
                duration_secs: r.get(4)?,
                timed_out: r.get::<_, i64>(5)? == 1,
                got: r.get(6)?,
                total: r.get(7)?,
                grade: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Antworten aus Prüfungen je Material-Eintrag: (Eintrag, Antworten, davon unter 50 % der Punkte).
    pub(crate) fn exam_stats_by_item(&self, subject_id: &str) -> Result<Vec<ItemReviews>> {
        let mut st = self.conn.prepare(
            "SELECT i.id, i.title, i.section, COUNT(DISTINCT aa.attempt_id || aa.question_id),
                    COALESCE(SUM(aa.points * 2 < aa.max_points), 0)
             FROM exam_attempt_answers aa
             JOIN exam_attempts a ON a.id = aa.attempt_id
             JOIN questions q ON q.id = aa.question_id AND q.stale = 0
             JOIN question_sources qs ON qs.question_id = q.id
             JOIN chunks ch ON ch.id = qs.chunk_id
             JOIN items i ON i.id = ch.item_id
             WHERE a.subject_id = ?1 AND aa.max_points > 0
             GROUP BY i.id",
        )?;
        let rows = st.query_map([subject_id], |r| {
            Ok(ItemReviews {
                item_id: r.get(0)?,
                title: r.get(1)?,
                section: r.get(2)?,
                cards: 0,
                reviews: r.get(3)?,
                failures: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
