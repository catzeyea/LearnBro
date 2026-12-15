//! Gespeicherte Ergebnisse der KI-Themensuche (#129), siehe [`crate::studyplan`].
//! Abgeleitet: Neu erzeugen ersetzt die Einträge der betroffenen Themen.

use rusqlite::params;

use super::Db;
use crate::error::{Error, Result};
use crate::ids;
use crate::studyplan::{Gap, Priority, Recommendation};

/// Eine gespeicherte Empfehlung.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredHit {
    pub id: String,
    pub topic: String,
    pub priority: Priority,
    pub reason: String,
    pub done: bool,
    /// Anzeigename der KI, die es erzeugt hat (`unbekannt` bei alten Einträgen).
    pub model: String,
    pub chunk_ids: Vec<String>,
}

impl Db {
    /// Ersetzt Empfehlungen und Lücken der genannten Themen einer Arbeit.
    /// Jede Empfehlung braucht mindestens eine Quelle (Grounding-Regel).
    pub fn topic_hits_replace(
        &mut self,
        assessment_id: &str,
        topics: &[String],
        recs: &[Recommendation],
        gaps: &[Gap],
        model: &str,
    ) -> Result<()> {
        if let Some(r) = recs.iter().find(|r| r.chunk_ids.is_empty()) {
            return Err(Error::InvalidInput(format!(
                "Empfehlung zu „{}“ ohne Quelle wird nicht gespeichert",
                r.topic
            )));
        }
        let now = super::now();
        let tx = self.conn.transaction()?;
        for t in topics {
            tx.execute(
                "DELETE FROM topic_hits WHERE assessment_id = ?1 AND topic = ?2 COLLATE NOCASE",
                params![assessment_id, t],
            )?;
            tx.execute(
                "DELETE FROM topic_gaps WHERE assessment_id = ?1 AND topic = ?2 COLLATE NOCASE",
                params![assessment_id, t],
            )?;
        }
        for r in recs {
            let id = ids::new_id("hit");
            tx.execute(
                "INSERT INTO topic_hits (id, assessment_id, topic, priority, reason, model, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, assessment_id, r.topic, r.priority.as_str(), r.reason, model, now],
            )?;
            for c in &r.chunk_ids {
                tx.execute(
                    "INSERT OR IGNORE INTO topic_hit_sources (hit_id, chunk_id) VALUES (?1, ?2)",
                    params![id, c],
                )?;
            }
        }
        for g in gaps {
            tx.execute(
                "INSERT OR REPLACE INTO topic_gaps (assessment_id, topic, hint) VALUES (?1, ?2, ?3)",
                params![assessment_id, g.topic, g.hint],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Empfehlungen einer Arbeit: wichtigste zuerst, dann nach Thema.
    pub fn topic_hits_list(&self, assessment_id: &str) -> Result<Vec<StoredHit>> {
        let mut st = self.conn.prepare(
            "SELECT id, topic, priority, reason, done, model FROM topic_hits
             WHERE assessment_id = ?1
             ORDER BY CASE priority WHEN 'must' THEN 0 WHEN 'should' THEN 1 ELSE 2 END, topic, created_at, id",
        )?;
        let rows = st.query_map([assessment_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, topic, priority, reason, done, model) = row?;
            let mut cs = self.conn.prepare(
                "SELECT s.chunk_id FROM topic_hit_sources s JOIN chunks c ON c.id = s.chunk_id
                 WHERE s.hit_id = ?1 ORDER BY c.item_id, c.ordinal",
            )?;
            let chunk_ids = cs
                .query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            out.push(StoredHit {
                id,
                topic,
                priority: Priority::parse(&priority).unwrap_or(Priority::Could),
                reason,
                done: done != 0,
                model,
                chunk_ids,
            });
        }
        Ok(out)
    }

    /// Themen ohne passendes Material.
    pub fn topic_gaps_list(&self, assessment_id: &str) -> Result<Vec<Gap>> {
        let mut st = self.conn.prepare(
            "SELECT topic, hint FROM topic_gaps WHERE assessment_id = ?1 ORDER BY topic",
        )?;
        let rows = st.query_map([assessment_id], |r| {
            Ok(Gap {
                topic: r.get(0)?,
                hint: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Empfehlung abhaken oder wieder öffnen.
    pub fn topic_hit_set_done(&mut self, hit_id: &str, done: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE topic_hits SET done = ?2 WHERE id = ?1",
            params![hit_id, done as i64],
        )?;
        if n == 0 {
            return Err(Error::NotFound("Empfehlung".into()));
        }
        Ok(())
    }
}

impl Db {
    /// Zahlen je Thema einer Arbeit für die Ampel (#141): Lernstellen, Karten auf diesen Stellen,
    /// Antworten (Karten-ReviewLog und Prüfungsantworten) und davon verfehlte.
    /// Themen ohne Lernstellen kommen nicht vor. Veraltete und gemeldete Inhalte zählen nicht.
    pub fn topic_activity(&self, assessment_id: &str) -> Result<Vec<crate::ampel::Activity>> {
        use std::collections::BTreeMap;
        let mut map: BTreeMap<String, crate::ampel::Activity> = BTreeMap::new();
        let mut st = self.conn.prepare(
            "SELECT h.topic, COUNT(DISTINCT s.chunk_id) FROM topic_hits h
             JOIN topic_hit_sources s ON s.hit_id = h.id
             WHERE h.assessment_id = ?1 GROUP BY h.topic",
        )?;
        for r in st.query_map([assessment_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (topic, spots) = r?;
            map.insert(
                topic.to_lowercase(),
                crate::ampel::Activity {
                    topic,
                    spots,
                    ..Default::default()
                },
            );
        }
        let mut st = self.conn.prepare(
            "WITH tc AS (
                SELECT DISTINCT h.topic AS topic, cs.card_id AS card_id
                FROM topic_hits h
                JOIN topic_hit_sources s ON s.hit_id = h.id
                JOIN card_sources cs ON cs.chunk_id = s.chunk_id
                JOIN cards c ON c.id = cs.card_id AND c.stale = 0 AND c.status = 'ok'
                WHERE h.assessment_id = ?1)
             SELECT tc.topic, COUNT(DISTINCT tc.card_id), COUNT(l.id), COALESCE(SUM(l.rating < 3), 0)
             FROM tc LEFT JOIN review_logs l ON l.card_id = tc.card_id GROUP BY tc.topic",
        )?;
        for r in st.query_map([assessment_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (topic, cards, answers, failures) = r?;
            if let Some(a) = map.get_mut(&topic.to_lowercase()) {
                a.cards = cards;
                a.answers += answers;
                a.failures += failures;
            }
        }
        let mut st = self.conn.prepare(
            "WITH tq AS (
                SELECT DISTINCT h.topic AS topic, qs.question_id AS question_id
                FROM topic_hits h
                JOIN topic_hit_sources s ON s.hit_id = h.id
                JOIN question_sources qs ON qs.chunk_id = s.chunk_id
                JOIN questions q ON q.id = qs.question_id AND q.stale = 0
                WHERE h.assessment_id = ?1)
             SELECT tq.topic, COUNT(aa.question_id), COALESCE(SUM(aa.points * 2 < aa.max_points), 0)
             FROM tq JOIN exam_attempt_answers aa ON aa.question_id = tq.question_id
             WHERE aa.max_points > 0 GROUP BY tq.topic",
        )?;
        for r in st.query_map([assessment_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (topic, answers, failures) = r?;
            if let Some(a) = map.get_mut(&topic.to_lowercase()) {
                a.answers += answers;
                a.failures += failures;
            }
        }
        Ok(map.into_values().collect())
    }
}
