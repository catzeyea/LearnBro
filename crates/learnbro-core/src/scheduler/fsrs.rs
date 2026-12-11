//! FSRS (Free Spaced Repetition Scheduler), Variante 4.5 mit den
//! Standardgewichten: https://github.com/open-spaced-repetition/fsrs4anki
//!
//! - Stabilität `S`: Tage, nach denen die Abrufwahrscheinlichkeit auf 90 % fällt.
//! - Schwierigkeit `D`: 1 (leicht) bis 10 (schwer).
//! - Abrufwahrscheinlichkeit `R = (1 + FACTOR·t/S)^DECAY`.
//!
//! Die Gewichte sind noch nicht auf ReviewLog-Daten optimiert; das Training
//! braucht genug Wiederholungen und ist nicht Teil dieses Moduls.

use serde::{Deserialize, Serialize};

use super::{Rating, ReviewState, Scheduler, DAY};
use crate::error::{Error, Result};

const W: [f64; 17] = [
    0.4872, 1.4003, 3.7145, 13.8206, 5.1618, 1.2298, 0.8975, 0.031, 1.6474, 0.1367, 1.0461, 2.1072,
    0.0793, 0.3246, 1.587, 0.2272, 2.8755,
];
const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0;
/// Angestrebte Abrufwahrscheinlichkeit zum Fälligkeitszeitpunkt.
const REQUEST_RETENTION: f64 = 0.9;
const MAX_INTERVAL_DAYS: f64 = 36_500.0;

/// Zustand von FSRS (JSON in `algo_state`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FsrsState {
    /// Stabilität in Tagen; 0 bei neuen Karten.
    pub stability: f64,
    /// Schwierigkeit 1–10.
    pub difficulty: f64,
}

/// FSRS-Planer.
#[derive(Debug, Default, Clone, Copy)]
pub struct Fsrs;

fn grade(r: Rating) -> f64 {
    match r {
        Rating::Again => 1.0,
        Rating::Hard => 2.0,
        Rating::Good => 3.0,
        Rating::Easy => 4.0,
    }
}

fn clamp_d(d: f64) -> f64 {
    d.clamp(1.0, 10.0)
}

impl Fsrs {
    /// Abrufwahrscheinlichkeit nach `t` Tagen bei Stabilität `s`.
    pub fn retrievability(t_days: f64, s: f64) -> f64 {
        (1.0 + FACTOR * t_days / s).powf(DECAY)
    }

    /// Intervall in Tagen (mind. 1) für die gewünschte Abrufwahrscheinlichkeit.
    pub fn interval_days(s: f64) -> u32 {
        let i = s / FACTOR * (REQUEST_RETENTION.powf(1.0 / DECAY) - 1.0);
        i.round().clamp(1.0, MAX_INTERVAL_DAYS) as u32
    }

    /// Reine Rechenfunktion: nächster Zustand nach `elapsed_days` seit der
    /// letzten Wiederholung.
    pub fn next(prev: &FsrsState, rating: Rating, elapsed_days: f64) -> FsrsState {
        let g = grade(rating);
        if prev.stability <= 0.0 {
            return FsrsState {
                stability: W[(g as usize) - 1],
                difficulty: clamp_d(W[4] - (g - 3.0) * W[5]),
            };
        }
        let (s, d) = (prev.stability, prev.difficulty);
        let r = Self::retrievability(elapsed_days.max(0.0), s);
        // Schwierigkeit mit Rückkehr zum Mittelwert (Anfangsschwierigkeit für "Good").
        let d_new = clamp_d(W[7] * W[4] + (1.0 - W[7]) * (d - W[6] * (g - 3.0)));
        let stability = if rating == Rating::Again {
            W[11] * d.powf(-W[12]) * ((s + 1.0).powf(W[13]) - 1.0) * ((1.0 - r) * W[14]).exp()
        } else {
            let hard = if rating == Rating::Hard { W[15] } else { 1.0 };
            let easy = if rating == Rating::Easy { W[16] } else { 1.0 };
            s * (1.0
                + W[8].exp()
                    * (11.0 - d)
                    * s.powf(-W[9])
                    * (((1.0 - r) * W[10]).exp() - 1.0)
                    * hard
                    * easy)
        };
        FsrsState {
            stability: stability.max(0.01),
            difficulty: d_new,
        }
    }
}

impl Scheduler for Fsrs {
    fn id(&self) -> &'static str {
        "fsrs"
    }

    fn new_state(&self, now: i64) -> ReviewState {
        let s = FsrsState {
            stability: 0.0,
            difficulty: 0.0,
        };
        ReviewState {
            due: now,
            last_review: None,
            algo_state: serde_json::to_string(&s).expect("FsrsState serialisiert"),
        }
    }

    fn review(&self, prev: &ReviewState, rating: Rating, now: i64) -> Result<ReviewState> {
        let p: FsrsState = serde_json::from_str(&prev.algo_state)
            .map_err(|e| Error::InvalidInput(format!("FSRS-Zustand unlesbar: {e}")))?;
        let elapsed = prev
            .last_review
            .map_or(0.0, |l| (now - l).max(0) as f64 / DAY as f64);
        let n = Self::next(&p, rating, elapsed);
        Ok(ReviewState {
            due: now + i64::from(Self::interval_days(n.stability)) * DAY,
            last_review: Some(now),
            algo_state: serde_json::to_string(&n).expect("FsrsState serialisiert"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neue_karte_good_nutzt_startstabilitaet() {
        let f = Fsrs;
        let s = f.new_state(0);
        let n = f.review(&s, Rating::Good, 0).unwrap();
        assert_eq!(n.due, 4 * DAY);
        assert_eq!(n.last_review, Some(0));
    }

    #[test]
    fn again_verkuerzt_stabilitaet() {
        let p = FsrsState {
            stability: 20.0,
            difficulty: 5.0,
        };
        let n = Fsrs::next(&p, Rating::Again, 20.0);
        assert!(n.stability < p.stability);
    }

    #[test]
    fn good_verlaengert_stabilitaet() {
        let p = FsrsState {
            stability: 5.0,
            difficulty: 5.0,
        };
        let n = Fsrs::next(&p, Rating::Good, 5.0);
        assert!(n.stability > p.stability);
    }
}
