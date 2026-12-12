//! Schwachstellen-Analyse (#27): aus dem ReviewLog erkennen, welche Themen
//! (hier: Material-Einträge, aus denen die Karten stammen) schwach sind.
//!
//! Regel (Annahme, einstellbar): Ein Eintrag gilt als schwach, wenn es dazu
//! mindestens [`MIN_REVIEWS`] Antworten gibt und davon mindestens
//! [`WEAK_RATE`] verfehlt wurden (Qualität < 3). Wenige Daten ergeben keine
//! Aussage, damit ein einzelner Fehlversuch nichts auslöst. Sortiert wird nach
//! Fehlerquote, dann nach Zahl der Fehler.
//!
//! Gespeicherte Prüfungsergebnisse (#132) fließen ein: Eine Antwort mit weniger
//! als der Hälfte der Punkte zählt wie eine verfehlte Karte, zugeordnet über die
//! Quellen der Aufgabe.

use crate::db::{Db, ItemReviews};
use crate::error::Result;

/// Mindestzahl Antworten für eine Aussage.
pub const MIN_REVIEWS: i64 = 5;
/// Ab dieser Fehlerquote gilt ein Eintrag als schwach.
pub const WEAK_RATE: f64 = 0.4;

/// Auswertung eines Eintrags.
#[derive(Debug, Clone, PartialEq)]
pub struct Topic {
    pub stats: ItemReviews,
    /// Anteil verfehlter Antworten (0–1).
    pub failure_rate: f64,
    pub weak: bool,
}

/// Ergebnis für ein Fach.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Schwache Einträge, schlechteste zuerst.
    pub weak: Vec<Topic>,
    /// Einträge mit genug Daten, die in Ordnung sind (beste zuerst).
    pub fine: Vec<Topic>,
    /// Einträge mit zu wenig Antworten für eine Aussage.
    pub too_few: Vec<ItemReviews>,
}

/// Bewertet die Zahlen. Rein rechnerisch, ohne Datenbank.
pub fn analyze(stats: Vec<ItemReviews>, min_reviews: i64, weak_rate: f64) -> Analysis {
    let mut weak = Vec::new();
    let mut fine = Vec::new();
    let mut too_few = Vec::new();
    for s in stats {
        if s.reviews < min_reviews {
            too_few.push(s);
            continue;
        }
        let failure_rate = s.failures as f64 / s.reviews as f64;
        let t = Topic {
            weak: failure_rate >= weak_rate,
            failure_rate,
            stats: s,
        };
        if t.weak {
            weak.push(t);
        } else {
            fine.push(t);
        }
    }
    let by_rate = |a: &Topic, b: &Topic| {
        b.failure_rate
            .total_cmp(&a.failure_rate)
            .then(b.stats.failures.cmp(&a.stats.failures))
            .then(a.stats.title.cmp(&b.stats.title))
    };
    weak.sort_by(by_rate);
    fine.sort_by(|a, b| by_rate(b, a));
    Analysis {
        weak,
        fine,
        too_few,
    }
}

/// Analyse eines Fachs mit den Standardwerten.
pub fn analyze_subject(db: &Db, subject_id: &str) -> Result<Analysis> {
    Ok(analyze(
        db.review_stats_by_item(subject_id)?,
        MIN_REVIEWS,
        WEAK_RATE,
    ))
}

#[cfg(test)]
mod tests;
