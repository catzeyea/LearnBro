//! Kennzahlen für die Startseite der Oberfläche (#71) und Lernserie (#78).

use rusqlite::params;

use super::Db;
use crate::error::Result;

const DAY: i64 = 86_400;

/// Zahlen zu einem Fach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectOverview {
    pub id: String,
    pub name: String,
    /// Importierte, lesbare Materialien (ohne übersprungene und fehlerhafte).
    pub items: i64,
    /// Aktuelle Textstücke aus diesen Materialien.
    pub chunks: i64,
    /// Karten, die man lernen kann (nicht veraltet, nicht gemeldet).
    pub cards: i64,
    /// Davon jetzt fällig (neue Karten zählen mit).
    pub due: i64,
    pub sheets: i64,
}

/// Lernstand über alle Fächer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyStreak {
    /// Heute beantwortete Karten.
    pub today: i64,
    /// Aufeinanderfolgende Lerntage bis heute. Hat man heute noch nicht gelernt,
    /// zählt die Serie bis gestern weiter.
    pub streak_days: i64,
}

impl Db {
    /// Kennzahlen je Fach, sortiert nach Name.
    pub fn subject_overviews(&self, now: i64) -> Result<Vec<SubjectOverview>> {
        let mut st = self.conn.prepare(
            "SELECT s.id, s.name,
                (SELECT COUNT(*) FROM items i WHERE i.subject_id = s.id AND i.status = 'parsed'),
                (SELECT COUNT(*) FROM chunks c JOIN items i ON i.id = c.item_id
                   WHERE i.subject_id = s.id AND c.superseded = 0),
                (SELECT COUNT(*) FROM cards c
                   WHERE c.subject_id = s.id AND c.stale = 0 AND c.status = 'ok'),
                (SELECT COUNT(*) FROM cards c LEFT JOIN review_states r ON r.card_id = c.id
                   WHERE c.subject_id = s.id AND c.stale = 0 AND c.status = 'ok'
                     AND COALESCE(r.due, 0) <= ?1),
                (SELECT COUNT(*) FROM study_sheets h WHERE h.subject_id = s.id AND h.stale = 0)
             FROM subjects s ORDER BY s.name COLLATE NOCASE",
        )?;
        let rows = st
            .query_map(params![now], |r| {
                Ok(SubjectOverview {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    items: r.get(2)?,
                    chunks: r.get(3)?,
                    cards: r.get(4)?,
                    due: r.get(5)?,
                    sheets: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Heute gelernte Karten und Lernserie. `tz_offset_secs` ist der Abstand
    /// der Ortszeit zu UTC (Ost positiv), damit Tage zur Uhr des Nutzers passen.
    pub fn study_streak(&self, now: i64, tz_offset_secs: i64) -> Result<StudyStreak> {
        let today = (now + tz_offset_secs).div_euclid(DAY);
        let mut st = self.conn.prepare(
            "SELECT DISTINCT (ts + ?1) / 86400 FROM review_logs WHERE ts + ?1 >= 0 ORDER BY 1 DESC",
        )?;
        let days = st
            .query_map(params![tz_offset_secs], |r| r.get::<_, i64>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let today_count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM review_logs WHERE (ts + ?1) / 86400 = ?2 AND ts + ?1 >= 0",
            params![tz_offset_secs, today],
            |r| r.get(0),
        )?;
        let days: Vec<i64> = days.into_iter().filter(|&d| d <= today).collect();
        let mut streak = 0;
        let mut expect = if days.first() == Some(&today) {
            today
        } else {
            today - 1
        };
        for d in days {
            if d != expect {
                break;
            }
            streak += 1;
            expect -= 1;
        }
        Ok(StudyStreak {
            today: today_count,
            streak_days: streak,
        })
    }
}
