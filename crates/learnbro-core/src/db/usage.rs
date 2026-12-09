//! KI-Verbrauch in der DB (#48). Nur Zähler, keine Inhalte.

use rusqlite::params;

use super::{now, Db};
use crate::error::Result;
use crate::llm::usage::UsageEntry;

/// Summe je Anbieter und Modell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRow {
    pub provider: String,
    pub model: String,
    pub cloud: bool,
    pub calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl Db {
    /// Speichert einen Aufruf.
    pub fn record_usage(&self, e: &UsageEntry) -> Result<()> {
        self.record_usage_at(e, now())
    }

    pub(crate) fn record_usage_at(&self, e: &UsageEntry, ts: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO ai_usage (ts, provider, model, purpose, input_tokens, output_tokens, cloud)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                ts,
                e.provider,
                e.model,
                e.purpose,
                e.usage.input_tokens as i64,
                e.usage.output_tokens as i64,
                e.cloud as i64
            ],
        )?;
        Ok(())
    }

    /// Verbrauch je Anbieter/Modell seit `since` (Unix-Sekunden), `None` = alles.
    pub fn usage_summary(&self, since: Option<i64>) -> Result<Vec<UsageRow>> {
        let mut stmt = self.conn.prepare(
            "SELECT provider, model, cloud, COUNT(*), SUM(input_tokens), SUM(output_tokens)
             FROM ai_usage WHERE ts >= ?1
             GROUP BY provider, model, cloud ORDER BY provider, model",
        )?;
        let rows = stmt.query_map([since.unwrap_or(0)], |r| {
            Ok(UsageRow {
                provider: r.get(0)?,
                model: r.get(1)?,
                cloud: r.get::<_, i64>(2)? == 1,
                calls: r.get::<_, i64>(3)? as u64,
                input_tokens: r.get::<_, i64>(4)? as u64,
                output_tokens: r.get::<_, i64>(5)? as u64,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
impl Db {
    pub(crate) fn conn_for_test(&self) -> &rusqlite::Connection {
        &self.conn
    }
}
