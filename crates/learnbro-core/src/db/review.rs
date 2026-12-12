//! Wiederholungsplan und ReviewLog (#26).

use rusqlite::{params, OptionalExtension};

use super::Db;
use crate::error::{Error, Result};
use crate::scheduler::{Rating, ReviewState, Scheduler};

impl Db {
    /// Planungszustand einer Karte, falls vorhanden.
    pub fn get_review_state(&self, card_id: &str) -> Result<Option<(String, ReviewState)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT algo, due, last_review, algo_state FROM review_states WHERE card_id = ?1",
                [card_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        ReviewState {
                            due: r.get(1)?,
                            last_review: r.get(2)?,
                            algo_state: r.get(3)?,
                        },
                    ))
                },
            )
            .optional()?)
    }

    /// Wertet eine Antwort aus: berechnet den neuen Zustand, speichert ihn und
    /// schreibt einen ReviewLog-Eintrag (beides in einer Transaktion).
    /// Hat die Karte noch keinen Zustand, startet sie als neue Karte.
    /// `answer_text` ist die eigene Antwort, falls eingegeben.
    pub fn review_card(
        &mut self,
        scheduler: &dyn Scheduler,
        card_id: &str,
        rating: Rating,
        answer_text: Option<&str>,
        now: i64,
    ) -> Result<ReviewState> {
        let exists: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cards WHERE id = ?1)",
            [card_id],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(Error::NotFound(format!("Karte {card_id}")));
        }
        let prev = match self.get_review_state(card_id)? {
            Some((algo, st)) if algo == scheduler.id() => st,
            // Anderer Algorithmus gespeichert: neu beginnen statt falsch lesen.
            _ => scheduler.new_state(now),
        };
        let next = scheduler.review(&prev, rating, now)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO review_states (card_id, due, algo, algo_state, last_review)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(card_id) DO UPDATE SET due = ?2, algo = ?3, algo_state = ?4, last_review = ?5",
            params![card_id, next.due, scheduler.id(), next.algo_state, next.last_review],
        )?;
        tx.execute(
            "INSERT INTO review_logs (card_id, ts, rating, answer_text) VALUES (?1, ?2, ?3, ?4)",
            params![card_id, now, rating.quality(), answer_text],
        )?;
        tx.commit()?;
        Ok(next)
    }

    /// Nimmt die letzte Bewertung einer Karte zurück (#133): löscht den jüngsten
    /// ReviewLog-Eintrag und stellt den Planungszustand `prev` wieder her
    /// (`None` = Karte war neu, der Zustand wird entfernt). Eine Transaktion.
    pub fn undo_review(
        &mut self,
        card_id: &str,
        prev: Option<(String, ReviewState)>,
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        let removed = tx.execute(
            "DELETE FROM review_logs WHERE id = (SELECT MAX(id) FROM review_logs WHERE card_id = ?1)",
            [card_id],
        )?;
        if removed == 0 {
            return Err(Error::NotFound(format!("Bewertung für Karte {card_id}")));
        }
        match prev {
            Some((algo, st)) => {
                tx.execute(
                    "INSERT INTO review_states (card_id, due, algo, algo_state, last_review)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(card_id) DO UPDATE SET due = ?2, algo = ?3, algo_state = ?4, last_review = ?5",
                    params![card_id, st.due, algo, st.algo_state, st.last_review],
                )?;
            }
            None => {
                tx.execute("DELETE FROM review_states WHERE card_id = ?1", [card_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Fällige Karten eines Fachs (neue Karten ohne Zustand zählen als fällig),
    /// älteste Fälligkeit zuerst. Veraltete (`stale`) und als fehlerhaft gemeldete Karten sind ausgenommen.
    pub fn due_card_ids(&self, subject_id: &str, now: i64, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id FROM cards c LEFT JOIN review_states s ON s.card_id = c.id
             WHERE c.subject_id = ?1 AND c.stale = 0 AND c.status = 'ok' AND COALESCE(s.due, 0) <= ?2
             ORDER BY COALESCE(s.due, 0), c.created_at
             LIMIT ?3",
        )?;
        let ids = stmt
            .query_map(params![subject_id, now, limit as i64], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(ids)
    }

    /// Anzahl ReviewLog-Einträge einer Karte.
    pub fn review_log_count(&self, card_id: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM review_logs WHERE card_id = ?1",
            [card_id],
            |r| r.get(0),
        )?)
    }
}
