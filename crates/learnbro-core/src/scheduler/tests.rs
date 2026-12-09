//! Tests des Planers (synthetische Werte, Rechnung von Hand nach SM-2).

use super::sm2::Sm2State;
use super::*;

fn state(s: &ReviewState) -> Sm2State {
    serde_json::from_str(&s.algo_state).unwrap()
}

#[test]
fn intervals_follow_sm2() {
    let sm2 = Sm2;
    let mut s = sm2.new_state(1000);
    assert_eq!(s.due, 1000);
    let mut days = Vec::new();
    for _ in 0..4 {
        s = sm2.review(&s, Rating::Good, 1000).unwrap();
        days.push(state(&s).interval_days);
    }
    // q=4 lässt EF bei 2,5: 1, 6, 15 (6*2,5), 38 (15*2,5=37,5 → 38)
    assert_eq!(days, vec![1, 6, 15, 38]);
    assert_eq!(s.due, 1000 + 38 * DAY);
    assert_eq!(s.last_review, Some(1000));
}

#[test]
fn easy_raises_and_hard_lowers_ef() {
    let sm2 = Sm2;
    let s = sm2.new_state(0);
    let easy = state(&sm2.review(&s, Rating::Easy, 0).unwrap());
    let hard = state(&sm2.review(&s, Rating::Hard, 0).unwrap());
    assert!((easy.ef - 2.6).abs() < 1e-9);
    assert!((hard.ef - 2.36).abs() < 1e-9);
}

#[test]
fn ef_never_below_minimum() {
    let sm2 = Sm2;
    let mut s = sm2.new_state(0);
    for _ in 0..30 {
        s = sm2.review(&s, Rating::Hard, 0).unwrap();
    }
    assert!((state(&s).ef - 1.3).abs() < 1e-9);
}

#[test]
fn again_resets_repetitions() {
    let sm2 = Sm2;
    let mut s = sm2.new_state(0);
    for _ in 0..3 {
        s = sm2.review(&s, Rating::Good, 0).unwrap();
    }
    let after = sm2.review(&s, Rating::Again, 500).unwrap();
    let st = state(&after);
    assert_eq!((st.repetitions, st.interval_days), (0, 1));
    assert_eq!(after.due, 500 + DAY);
}

#[test]
fn broken_state_is_an_error() {
    let bad = ReviewState {
        due: 0,
        last_review: None,
        algo_state: "kaputt".into(),
    };
    assert!(Sm2.review(&bad, Rating::Good, 0).is_err());
}

#[test]
fn rating_quality_roundtrip() {
    for r in [Rating::Again, Rating::Hard, Rating::Good, Rating::Easy] {
        assert_eq!(Rating::from_quality(r.quality()), Some(r));
    }
    assert_eq!(Rating::from_quality(6), None);
}
