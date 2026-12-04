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

mod repo;
mod vec;

pub use repo::{NewChunk, NewItem};

use std::path::Path;

use rusqlite::Connection;

use crate::error::{Error, Result};

/// Alle Migrationen in Reihenfolge. Index + 1 = Schema-Version.
const MIGRATIONS: &[&str] = &[include_str!("migrations/0001_init.sql")];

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
        for (idx, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            let version = idx as i64 + 1;
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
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
mod tests;
