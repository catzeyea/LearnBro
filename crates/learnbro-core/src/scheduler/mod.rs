//! Wiederholungsplaner (#26): Trait [`Scheduler`] und SM-2.
//!
//! Der Algorithmus steckt hinter dem Trait, damit FSRS (#28) später ohne
//! Änderung am Rest dazukommen kann. Der algorithmusabhängige Zustand wird als
//! JSON in `review_states.algo_state` gespeichert, der Name des Verfahrens in
//! `review_states.algo`.

mod fsrs;
mod sm2;

pub use fsrs::Fsrs;
pub use sm2::Sm2;

use crate::error::Result;

/// Sekunden pro Tag.
pub const DAY: i64 = 86_400;

/// Bewertung einer Antwort. Die Zahl ist die SM-2-Qualität 0–5
/// (https://super-memory.com/english/ol/sm2.htm), sie landet im ReviewLog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    /// Nicht gewusst (Qualität 1).
    Again,
    /// Gewusst, aber mit Mühe (Qualität 3).
    Hard,
    /// Gewusst (Qualität 4).
    Good,
    /// Mühelos gewusst (Qualität 5).
    Easy,
}

impl Rating {
    /// SM-2-Qualität 0–5.
    pub fn quality(self) -> u8 {
        match self {
            Rating::Again => 1,
            Rating::Hard => 3,
            Rating::Good => 4,
            Rating::Easy => 5,
        }
    }

    /// Aus der Qualität 0–5 (ReviewLog); 0–2 zählt als `Again`.
    pub fn from_quality(q: u8) -> Option<Self> {
        match q {
            0..=2 => Some(Rating::Again),
            3 => Some(Rating::Hard),
            4 => Some(Rating::Good),
            5 => Some(Rating::Easy),
            _ => None,
        }
    }
}

/// Planungszustand einer Karte (Zeilen in `review_states`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewState {
    /// Fälligkeit (Unix-Sekunden).
    pub due: i64,
    /// Letzte Wiederholung (Unix-Sekunden), `None` bei neuen Karten.
    pub last_review: Option<i64>,
    /// Algorithmusabhängiger Zustand als JSON.
    pub algo_state: String,
}

/// Austauschbarer Wiederholungsalgorithmus.
pub trait Scheduler {
    /// Kennung für `review_states.algo`, z.B. `sm2`.
    fn id(&self) -> &'static str;
    /// Zustand einer neuen Karte; sofort fällig.
    fn new_state(&self, now: i64) -> ReviewState;
    /// Neuer Zustand nach einer Antwort.
    fn review(&self, prev: &ReviewState, rating: Rating, now: i64) -> Result<ReviewState>;
}

#[cfg(test)]
mod tests;
