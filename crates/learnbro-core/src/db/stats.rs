//! Lernstatistik (#144): Karten und Lernzeit je Tag, Serie, fällige Karten. Alles lokal.

use rusqlite::params;

use super::Db;
use crate::error::{Error, Result};

const DAY: i64 = 86_400;
/// Eine einzelne Sitzung zählt höchstens so viel Lernzeit (Schutz vor liegengelassenen Fenstern).
pub const MAX_SESSION_SECS: i64 = 4 * 3600;

/// Ein Tag der Statistik. `day` = Tage seit 1970 in Ortszeit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayStat {
    pub day: i64,
    /// Beantwortete Karten (ReviewLog-Einträge).
    pub cards: i64,
    /// Lernzeit in Sekunden.
    pub secs: i64,
}

/// Auswertung für die Oberfläche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningStats {
    /// Die letzten 30 Tage, älteste zuerst, der letzte Eintrag ist heute.
    pub days: Vec<DayStat>,
    pub streak_days: i64,
    /// Jetzt fällige Karten (alle Fächer).
    pub due_now: i64,
    /// Karten, die mindestens einmal beantwortet wurden.
    pub learned_cards: i64,
    /// Lernbare Karten insgesamt.
    pub total_cards: i64,
}

impl LearningStats {
    /// Die letzten 7 Tage.
    pub fn week(&self) -> &[DayStat] {
        &self.days[self.days.len().saturating_sub(7)..]
    }
}

impl Db {
    /// Speichert eine Lernsitzung. Die Dauer wird auf [`MAX_SESSION_SECS`] begrenzt.
    /// Sitzungen ohne Karte werden nicht gespeichert (Ok ohne Eintrag).
    pub fn record_study_session(
        &mut self,
        subject_id: Option<&str>,
        started_at: i64,
        duration_secs: i64,
        cards: i64,
    ) -> Result<()> {
        if duration_secs < 0 || cards < 0 {
            return Err(Error::InvalidInput(
                "Lernzeit und Kartenzahl dürfen nicht negativ sein".into(),
            ));
        }
        if cards == 0 {
            return Ok(());
        }
        self.conn.execute(
            "INSERT INTO study_sessions (subject_id, started_at, duration_secs, cards) VALUES (?1, ?2, ?3, ?4)",
            params![subject_id, started_at, duration_secs.min(MAX_SESSION_SECS), cards],
        )?;
        Ok(())
    }

    /// Statistik der letzten 30 Tage. `tz_offset_secs`: Abstand der Ortszeit zu UTC (Ost positiv).
    pub fn learning_stats(&self, now: i64, tz_offset_secs: i64) -> Result<LearningStats> {
        let today = (now + tz_offset_secs).div_euclid(DAY);
        let from = today - 29;
        let mut days: Vec<DayStat> = (from..=today)
            .map(|day| DayStat {
                day,
                cards: 0,
                secs: 0,
            })
            .collect();
        let mut st = self.conn.prepare(
            "SELECT (ts + ?1) / 86400, COUNT(*) FROM review_logs WHERE ts + ?1 >= ?2 * 86400 GROUP BY 1",
        )?;
        for r in st.query_map(params![tz_offset_secs, from], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (d, n) = r?;
            if let Some(x) = days.iter_mut().find(|x| x.day == d) {
                x.cards = n;
            }
        }
        let mut st = self.conn.prepare(
            "SELECT (started_at + ?1) / 86400, SUM(duration_secs) FROM study_sessions WHERE started_at + ?1 >= ?2 * 86400 GROUP BY 1",
        )?;
        for r in st.query_map(params![tz_offset_secs, from], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (d, s) = r?;
            if let Some(x) = days.iter_mut().find(|x| x.day == d) {
                x.secs = s;
            }
        }
        let streak = self.study_streak(now, tz_offset_secs)?.streak_days;
        let due_now: i64 = self.subject_overviews(now)?.iter().map(|s| s.due).sum();
        let learned_cards: i64 = self.conn.query_row(
            "SELECT COUNT(DISTINCT l.card_id) FROM review_logs l JOIN cards c ON c.id = l.card_id WHERE c.stale = 0 AND c.status = 'ok'",
            [],
            |r| r.get(0),
        )?;
        let total_cards: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM cards WHERE stale = 0 AND status = 'ok'",
            [],
            |r| r.get(0),
        )?;
        Ok(LearningStats {
            days,
            streak_days: streak,
            due_now,
            learned_cards,
            total_cards,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Card;

    /// SYNTHETISCHE Daten.
    fn setup() -> (Db, String) {
        let mut db = Db::open_in_memory().unwrap();
        db.upsert_source(&crate::model::Source {
            id: "src_t".into(),
            source_type: crate::model::SourceType::Upload,
            base_url: None,
            name: "T".into(),
        })
        .unwrap();
        let s = db.create_subject("Fach").unwrap();
        let item = db
            .upsert_item(&crate::db::NewItem {
                subject_id: s.id.clone(),
                source_id: "src_t".into(),
                remote_id: "1".into(),
                kind: crate::model::ItemKind::File,
                title: "S.pdf".into(),
                section: None,
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        let (chunks, _) = db
            .replace_chunks(
                &item.id,
                &[crate::db::NewChunk {
                    text: "T".into(),
                    page_from: None,
                    page_to: None,
                }],
            )
            .unwrap();
        let card = Card {
            id: "card_1".into(),
            subject_id: s.id.clone(),
            front: "F".into(),
            back: "B".into(),
            source_chunk_ids: vec![chunks[0].id.clone()],
            generator_model: None,
        };
        db.insert_card(&card).unwrap();
        (db, card.id)
    }

    #[test]
    fn stats_count_cards_time_and_streak_per_local_day() {
        let (mut db, card) = setup();
        let now = 10 * DAY + 12 * 3600; // Tag 10, mittags UTC
                                        // Heute zwei Antworten, gestern eine (UTC).
        for ts in [now - 100, now - 50, now - DAY] {
            db.conn
                .execute(
                    "INSERT INTO review_logs (card_id, ts, rating) VALUES (?1, ?2, 3)",
                    params![card, ts],
                )
                .unwrap();
        }
        db.record_study_session(None, now - 600, 300, 2).unwrap();
        db.record_study_session(None, now - 300, 99_999, 1).unwrap(); // wird gekappt
        db.record_study_session(None, now, 60, 0).unwrap(); // ohne Karte: nichts
        assert!(db.record_study_session(None, now, -1, 1).is_err());
        let s = db.learning_stats(now, 0).unwrap();
        assert_eq!(s.days.len(), 30);
        let today = s.days.last().unwrap();
        assert_eq!(
            (today.day, today.cards, today.secs),
            (10, 2, 300 + MAX_SESSION_SECS)
        );
        assert_eq!(s.days[28].cards, 1);
        assert_eq!(s.streak_days, 2);
        assert_eq!(s.week().len(), 7);
        assert_eq!((s.learned_cards, s.total_cards), (1, 1));
        // Ortszeit: +14 h verschiebt alles auf den Folgetag (heute = Tag 11, gestern = Tag 10).
        let s = db.learning_stats(now, 14 * 3600).unwrap();
        assert_eq!(s.days.last().unwrap().day, 11);
        assert_eq!(s.days.last().unwrap().cards, 2);
        assert_eq!(s.days[28].cards, 1);
    }
}
