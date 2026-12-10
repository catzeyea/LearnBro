//! SM-2 nach Piotr Wozniak: https://super-memory.com/english/ol/sm2.htm
//!
//! - Qualität < 3: Wiederholungszähler auf 0, Intervall 1 Tag.
//! - sonst: 1. Wiederholung 1 Tag, 2. Wiederholung 6 Tage, danach
//!   `Intervall * EF` (gerundet).
//! - EF' = EF + (0,1 − (5−q)·(0,08 + (5−q)·0,02)), nie unter 1,3. Bei q < 3
//!   bleibt EF unverändert (so steht es im Original).

use serde::{Deserialize, Serialize};

use super::{Rating, ReviewState, Scheduler, DAY};
use crate::error::{Error, Result};

const MIN_EF: f64 = 1.3;
const START_EF: f64 = 2.5;

/// Zustand von SM-2 (JSON in `algo_state`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sm2State {
    /// Erfolgreiche Wiederholungen in Folge.
    pub repetitions: u32,
    /// Aktuelles Intervall in Tagen.
    pub interval_days: u32,
    /// Easiness-Faktor.
    pub ef: f64,
}

/// SM-2-Planer.
#[derive(Debug, Default, Clone, Copy)]
pub struct Sm2;

impl Sm2 {
    /// Reine Rechenfunktion: nächster SM-2-Zustand.
    pub fn next(prev: &Sm2State, rating: Rating) -> Sm2State {
        let q = f64::from(rating.quality());
        if rating.quality() < 3 {
            return Sm2State {
                repetitions: 0,
                interval_days: 1,
                ef: prev.ef,
            };
        }
        let interval_days = match prev.repetitions {
            0 => 1,
            1 => 6,
            _ => (f64::from(prev.interval_days) * prev.ef).round() as u32,
        };
        let ef = (prev.ef + (0.1 - (5.0 - q) * (0.08 + (5.0 - q) * 0.02))).max(MIN_EF);
        Sm2State {
            repetitions: prev.repetitions + 1,
            interval_days,
            ef,
        }
    }
}

impl Scheduler for Sm2 {
    fn id(&self) -> &'static str {
        "sm2"
    }

    fn new_state(&self, now: i64) -> ReviewState {
        let s = Sm2State {
            repetitions: 0,
            interval_days: 0,
            ef: START_EF,
        };
        ReviewState {
            due: now,
            last_review: None,
            algo_state: serde_json::to_string(&s).expect("Sm2State serialisiert"),
        }
    }

    fn review(&self, prev: &ReviewState, rating: Rating, now: i64) -> Result<ReviewState> {
        let p: Sm2State = serde_json::from_str(&prev.algo_state)
            .map_err(|e| Error::InvalidInput(format!("SM-2-Zustand unlesbar: {e}")))?;
        let n = Self::next(&p, rating);
        Ok(ReviewState {
            due: now + i64::from(n.interval_days) * DAY,
            last_review: Some(now),
            algo_state: serde_json::to_string(&n).expect("Sm2State serialisiert"),
        })
    }
}
