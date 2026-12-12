//! Abfragen für die Schwachstellen-Analyse (#27).

use rusqlite::params;

use super::Db;
use crate::error::Result;

/// Wie oft Karten aus einem Material-Eintrag beantwortet und verfehlt wurden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReviews {
    pub item_id: String,
    pub title: String,
    pub section: Option<String>,
    /// Karten, die aus diesem Eintrag stammen (Quelle zählt).
    pub cards: i64,
    /// ReviewLog-Einträge dieser Karten.
    pub reviews: i64,
    /// Davon „nicht gewusst“ (Qualität < 3).
    pub failures: i64,
}

impl Db {
    /// ReviewLog-Zahlen je Material-Eintrag eines Fachs. Veraltete Karten
    /// zählen nicht. Eine Karte mit mehreren Quellen
    /// zählt für jeden dieser Einträge.
    pub fn review_stats_by_item(&self, subject_id: &str) -> Result<Vec<ItemReviews>> {
        let mut st = self.conn.prepare(
            "SELECT i.id, i.title, i.section,
                    COUNT(DISTINCT c.id),
                    COUNT(l.id),
                    COALESCE(SUM(l.rating < 3), 0)
             FROM cards c
             JOIN card_sources cs ON cs.card_id = c.id
             JOIN chunks ch ON ch.id = cs.chunk_id
             JOIN items i ON i.id = ch.item_id
             JOIN review_logs l ON l.card_id = c.id
             WHERE c.subject_id = ?1 AND c.stale = 0
             GROUP BY i.id
             ORDER BY i.title",
        )?;
        let rows = st.query_map(params![subject_id], |r| {
            Ok(ItemReviews {
                item_id: r.get(0)?,
                title: r.get(1)?,
                section: r.get(2)?,
                cards: r.get(3)?,
                reviews: r.get(4)?,
                failures: r.get(5)?,
            })
        })?;
        let mut out: Vec<ItemReviews> = rows.collect::<rusqlite::Result<_>>()?;
        // Prüfungsantworten zählen wie Karten-Bewertungen (#132): unter 50 % der Punkte = verfehlt.
        for e in self.exam_stats_by_item(subject_id)? {
            if let Some(row) = out.iter_mut().find(|r| r.item_id == e.item_id) {
                row.reviews += e.reviews;
                row.failures += e.failures;
            } else {
                out.push(e);
            }
        }
        out.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(out)
    }
}

#[cfg(test)]
impl Db {
    /// Nur für Tests: schreibt einen ReviewLog-Eintrag direkt.
    pub(crate) fn record_review_for_test(&self, card_id: &str, quality: i64) {
        self.conn
            .execute(
                "INSERT INTO review_logs (card_id, ts, rating) VALUES (?1, 0, ?2)",
                params![card_id, quality],
            )
            .unwrap();
    }
}
