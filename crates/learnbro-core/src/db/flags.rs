//! „Fehlerhaft“-Meldungen und Statistik je Modell (#24).
//!
//! Eine Meldung setzt den Status des Ziels auf `flagged` (Aufgaben:
//! `questions.status`, Karten und Lernzettel-Abschnitte: `status`) und
//! schreibt Grund und Zeitpunkt in `flags`. Gemeldete Inhalte werden nicht
//! mehr abgefragt. Abgeleitetes bleibt neu erzeugbar, nichts wird gelöscht.

use rusqlite::{params, OptionalExtension};

use super::{now, Db};
use crate::error::{Error, Result};

/// Was gemeldet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagKind {
    Question,
    Card,
    /// Abschnitt eines Lernzettels.
    Section,
}

impl FlagKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Card => "card",
            Self::Section => "section",
        }
    }

    /// (Tabelle, Statuswert für „ok“ ist immer `ok`)
    fn table(self) -> &'static str {
        match self {
            Self::Question => "questions",
            Self::Card => "cards",
            Self::Section => "study_sheet_sections",
        }
    }
}

/// Eine Meldung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagRow {
    pub kind: String,
    pub target_id: String,
    pub reason: String,
    pub created_at: i64,
    /// Kurzer Ausschnitt des gemeldeten Inhalts.
    pub preview: String,
}

/// Fehlerquote je Modell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagStat {
    pub model: String,
    /// `question`, `card` oder `section`.
    pub kind: String,
    pub flagged: i64,
    pub total: i64,
}

impl Db {
    /// Meldet Inhalt als fehlerhaft. Gibt `true` zurück, wenn er vorher in
    /// Ordnung war (bei Doppelmeldung nur der Grund wird ergänzt).
    pub fn flag(&mut self, kind: FlagKind, target_id: &str, reason: &str) -> Result<bool> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(Error::InvalidInput("Grund fehlt".into()));
        }
        let table = kind.table();
        let tx = self.conn.transaction()?;
        let status: Option<String> = tx
            .query_row(
                &format!("SELECT status FROM {table} WHERE id = ?1"),
                [target_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(status) = status else {
            return Err(Error::NotFound(format!("{} {target_id}", kind.as_str())));
        };
        tx.execute(
            &format!("UPDATE {table} SET status = 'flagged' WHERE id = ?1"),
            [target_id],
        )?;
        tx.execute(
            "INSERT INTO flags (kind, target_id, reason, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![kind.as_str(), target_id, reason, now()],
        )?;
        tx.commit()?;
        Ok(status == "ok")
    }

    /// Nimmt eine Meldung zurück (Status wieder `ok`).
    pub fn unflag(&mut self, kind: FlagKind, target_id: &str) -> Result<()> {
        let table = kind.table();
        let tx = self.conn.transaction()?;
        let n = tx.execute(
            &format!("UPDATE {table} SET status = 'ok' WHERE id = ?1"),
            [target_id],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("{} {target_id}", kind.as_str())));
        }
        tx.execute(
            "UPDATE flags SET cleared_at = ?3 WHERE kind = ?1 AND target_id = ?2 AND cleared_at IS NULL",
            params![kind.as_str(), target_id, now()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// ID des n-ten Abschnitts (ab 1) eines Lernzettels.
    pub fn section_id(&self, sheet_id: &str, nr: usize) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM study_sheet_sections WHERE sheet_id = ?1 AND position = ?2",
                params![sheet_id, nr as i64 - 1],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Offene Meldungen eines Fachs, neueste zuerst.
    pub fn list_flags(&self, subject_id: &str) -> Result<Vec<FlagRow>> {
        let mut st = self.conn.prepare(
            "SELECT f.kind, f.target_id, f.reason, f.created_at,
                    CASE f.kind
                      WHEN 'question' THEN (SELECT prompt FROM questions WHERE id = f.target_id AND subject_id = ?1)
                      WHEN 'card' THEN (SELECT front FROM cards WHERE id = f.target_id AND subject_id = ?1)
                      ELSE (SELECT s.heading FROM study_sheet_sections s JOIN study_sheets h ON h.id = s.sheet_id
                            WHERE s.id = f.target_id AND h.subject_id = ?1)
                    END
             FROM flags f
             WHERE f.cleared_at IS NULL
             ORDER BY f.created_at DESC, f.id DESC",
        )?;
        let rows = st.query_map([subject_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (kind, target_id, reason, created_at, text) = row?;
            // Meldungen anderer Fächer haben keinen Text für dieses Fach.
            if let Some(text) = text {
                let preview: String = text.chars().take(80).collect();
                out.push(FlagRow {
                    kind,
                    target_id,
                    reason,
                    created_at,
                    preview,
                });
            }
        }
        Ok(out)
    }

    /// Wie viele Inhalte je Modell als fehlerhaft gemeldet sind. Karten
    /// laufen unter „unbekannt“, wenn sie vor dem Modellfeld (#142) erzeugt wurden; Abschnitte
    /// zählen für das Modell ihres Lernzettels. Aufgaben mit `flagged` durch
    /// die Rechenprüfung zählen mit.
    pub fn flag_stats(&self) -> Result<Vec<FlagStat>> {
        let mut st = self.conn.prepare(
            "SELECT COALESCE(generator_model, 'unbekannt'), 'question',
                    SUM(status = 'flagged'), COUNT(*) FROM questions
             WHERE origin = 'generated' GROUP BY 1
             UNION ALL
             SELECT COALESCE(h.generator_model, 'unbekannt'), 'section',
                    SUM(s.status = 'flagged'), COUNT(*)
             FROM study_sheet_sections s JOIN study_sheets h ON h.id = s.sheet_id GROUP BY 1
             UNION ALL
             SELECT COALESCE(generator_model, 'unbekannt'), 'card', SUM(status = 'flagged'), COUNT(*) FROM cards
             GROUP BY 1
             ORDER BY 3 DESC, 1",
        )?;
        let rows = st.query_map([], |r| {
            Ok(FlagStat {
                model: r.get(0)?,
                kind: r.get(1)?,
                flagged: r.get(2)?,
                total: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
