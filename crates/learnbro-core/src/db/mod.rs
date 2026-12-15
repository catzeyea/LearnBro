//! Lokale SQLite-Datenbank.
//!
//! Bibliothek: rusqlite mit gebündeltem SQLite (https://docs.rs/rusqlite).
//! Gründe: synchron und einfach (keine Async-Laufzeit nötig), und über das
//! gebündelte SQLite lässt sich sqlite-vec statisch einbinden (siehe [`vec`]).
//!
//! Migrationen: SQL-Dateien unter `db/migrations/`, Stand in
//! `PRAGMA user_version` (https://www.sqlite.org/pragma.html#pragma_user_version).
//! Nur vorwärts. Neue Migration = neue Datei hinten an [`MIGRATIONS`] anhängen,
//! alte Dateien nie ändern.

mod assessments;
mod attempts;
mod export;
mod flags;
mod opinion;
mod overview;
mod repo;
mod review;
mod stats;
mod topic_hits;
mod usage;
mod vec;
mod vectors;
mod weakness;

pub use attempts::{AnswerRecord, AttemptSummary};
pub use flags::{FlagKind, FlagRow, FlagStat};
pub use opinion::Feedback;
pub use overview::{suggest_next, NextAction, StudyStreak, SubjectOverview, Suggestion};
pub use repo::{NewChunk, NewItem};
pub use stats::{DayStat, LearningStats};
pub use topic_hits::StoredHit;
pub use usage::UsageRow;
pub use vectors::{EmbeddingSpace, Hit};
pub use weakness::ItemReviews;

use std::path::Path;

use rusqlite::Connection;

use crate::error::{Error, Result};

/// Alle Migrationen in Reihenfolge. Index + 1 = Schema-Version.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/0001_init.sql"),
    include_str!("migrations/0002_links_superseded.sql"),
    include_str!("migrations/0003_cloud_ai.sql"),
    include_str!("migrations/0004_embeddings.sql"),
    include_str!("migrations/0005_question_details.sql"),
    include_str!("migrations/0006_ai_usage.sql"),
    include_str!("migrations/0007_flags.sql"),
    include_str!("migrations/0008_exam_attempts.sql"),
    include_str!("migrations/0009_assessments.sql"),
    include_str!("migrations/0010_study_time.sql"),
    include_str!("migrations/0011_teams_source.sql"),
    include_str!("migrations/0012_assessment_progress.sql"),
    include_str!("migrations/0013_topic_hits.sql"),
    include_str!("migrations/0014_assessment_items.sql"),
    include_str!("migrations/0015_card_model.sql"),
    include_str!("migrations/0016_assessment_exams.sql"),
    include_str!("migrations/0017_opinion_feedback.sql"),
];

/// Aktuelle Schema-Version, die dieser Code erwartet.
pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

/// Verbindung zur LearnBro-Datenbank.
pub struct Db {
    conn: Connection,
}

impl Db {
    /// Öffnet (oder erstellt) die Datenbank-Datei und migriert sie auf den
    /// aktuellen Stand. Legt fehlende Elternordner an.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        vec::register();
        Self::init(Connection::open(path)?)
    }

    /// Datenbank im Speicher, für Tests.
    pub fn open_in_memory() -> Result<Self> {
        vec::register();
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Aktuelle Schema-Version der geöffneten Datenbank.
    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// Version von sqlite-vec (zeigt, dass die Erweiterung geladen ist).
    pub fn vec_version(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT vec_version()", [], |r| r.get(0))?)
    }

    fn migrate(&mut self) -> Result<()> {
        let current = self.schema_version()?;
        if current > SCHEMA_VERSION {
            return Err(Error::InvalidInput(format!(
                "Datenbank hat Schema-Version {current}, dieses Programm kennt nur bis {SCHEMA_VERSION}. Bitte LearnBro aktualisieren."
            )));
        }
        if current == SCHEMA_VERSION {
            return Ok(());
        }
        // Migrationen dürfen Tabellen neu anlegen (DROP + RENAME). Dafür
        // Fremdschlüssel aus und vor jedem Commit prüfen, wie in
        // https://www.sqlite.org/lang_altertable.html#otheralter beschrieben.
        // Das PRAGMA wirkt nur außerhalb einer Transaktion.
        self.conn.pragma_update(None, "foreign_keys", "OFF")?;
        let result = self.apply_migrations(current);
        self.conn.pragma_update(None, "foreign_keys", "ON")?;
        result
    }

    fn apply_migrations(&mut self, current: i64) -> Result<()> {
        for (idx, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let version = idx as i64 + 1;
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            let broken: i64 =
                tx.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
                    r.get(0)
                })?;
            if broken > 0 {
                return Err(Error::InvalidInput(format!(
                    "Migration {version} verletzt {broken} Fremdschlüssel, abgebrochen"
                )));
            }
            tx.pragma_update(None, "user_version", version)?;
            tx.commit()?;
            tracing::info!(version, "Datenbank-Migration angewendet");
        }
        Ok(())
    }
}

/// Aktuelle Zeit in Unix-Sekunden.
pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod flag_tests;
#[cfg(test)]
mod overview_tests;
#[cfg(test)]
mod tests;
