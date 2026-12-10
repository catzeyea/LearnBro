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

/// Eine Zeile der Material-Übersicht („Was hat LearnBro gelesen?“).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialRow {
    pub id: String,
    pub title: String,
    pub section: Option<String>,
    /// `file`, `assignment`, `link`, `text` oder `exam`.
    pub kind: String,
    /// `parsed`, `skipped`, `error` oder `new`.
    pub status: String,
    /// Grund bei `skipped` oder `error`.
    pub reason: Option<String>,
    /// Aktuelle Textstücke.
    pub chunks: i64,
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

/// Was als Nächstes sinnvoll ist; die Oberfläche macht daraus einen großen Knopf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextAction {
    /// Noch kein Fach oder kein Material: Material importieren.
    Import,
    /// Material da, aber keine Karten: Karten erzeugen.
    MakeCards,
    /// Karten sind fällig: lernen.
    Study,
    /// Alles erledigt für heute.
    Done,
}

/// Empfehlung für die Startseite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub action: NextAction,
    /// Betroffenes Fach (nicht bei `Import` ohne Fach und `Done`).
    pub subject: Option<SubjectOverview>,
    /// Anzahl, bei `Study` die fälligen Karten insgesamt.
    pub count: i64,
}

/// Wählt den nächsten Schritt: lernen vor Karten erzeugen vor importieren.
pub fn suggest_next(subjects: &[SubjectOverview]) -> Suggestion {
    let total_due: i64 = subjects.iter().map(|s| s.due).sum();
    if let Some(s) = subjects.iter().filter(|s| s.due > 0).max_by_key(|s| s.due) {
        return Suggestion {
            action: NextAction::Study,
            subject: Some(s.clone()),
            count: total_due,
        };
    }
    if let Some(s) = subjects.iter().find(|s| s.chunks > 0 && s.cards == 0) {
        return Suggestion {
            action: NextAction::MakeCards,
            subject: Some(s.clone()),
            count: s.chunks,
        };
    }
    if subjects.iter().all(|s| s.chunks == 0) {
        return Suggestion {
            action: NextAction::Import,
            subject: subjects.first().cloned(),
            count: 0,
        };
    }
    Suggestion {
        action: NextAction::Done,
        subject: None,
        count: 0,
    }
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

    /// Alle Materialien eines Fachs mit Status und Anzahl Textstücke.
    pub fn material_rows(&self, subject_id: &str) -> Result<Vec<MaterialRow>> {
        let mut st = self.conn.prepare(
            "SELECT i.id, i.title, i.section, i.kind, i.status, i.skip_reason,
                    (SELECT COUNT(*) FROM chunks c WHERE c.item_id = i.id AND c.superseded = 0)
             FROM items i WHERE i.subject_id = ?1
             ORDER BY COALESCE(i.section, ''), i.title COLLATE NOCASE",
        )?;
        let rows = st
            .query_map(params![subject_id], |r| {
                Ok(MaterialRow {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    section: r.get(2)?,
                    kind: r.get(3)?,
                    status: r.get(4)?,
                    reason: r.get(5)?,
                    chunks: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Anfang des gelesenen Texts eines Materials (höchstens `max_chars` Zeichen),
    /// damit man die Textqualität prüfen kann. Leer, wenn nichts gelesen wurde.
    pub fn material_preview(&self, item_id: &str, max_chars: usize) -> Result<String> {
        let mut st = self.conn.prepare(
            "SELECT text FROM chunks WHERE item_id = ?1 AND superseded = 0 ORDER BY ordinal",
        )?;
        let texts = st
            .query_map(params![item_id], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut out = String::new();
        for t in texts {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(&t);
            if out.chars().count() >= max_chars {
                break;
            }
        }
        if out.chars().count() > max_chars {
            out = out.chars().take(max_chars).collect::<String>() + " …";
        }
        Ok(out)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn so(name: &str, chunks: i64, cards: i64, due: i64) -> SubjectOverview {
        SubjectOverview {
            id: name.into(),
            name: name.into(),
            items: 1,
            chunks,
            cards,
            due,
            sheets: 0,
        }
    }

    #[test]
    fn suggestion_prefers_study_then_cards_then_import() {
        assert_eq!(suggest_next(&[]).action, NextAction::Import);
        assert_eq!(suggest_next(&[so("A", 0, 0, 0)]).action, NextAction::Import);
        let s = suggest_next(&[so("A", 5, 0, 0), so("B", 5, 4, 2), so("C", 5, 4, 7)]);
        assert_eq!(s.action, NextAction::Study);
        assert_eq!(s.subject.unwrap().name, "C");
        assert_eq!(s.count, 9);
        let s = suggest_next(&[so("A", 5, 4, 0), so("B", 5, 0, 0)]);
        assert_eq!(s.action, NextAction::MakeCards);
        assert_eq!(s.subject.unwrap().name, "B");
        assert_eq!(suggest_next(&[so("A", 5, 4, 0)]).action, NextAction::Done);
    }
}
