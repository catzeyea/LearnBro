//! Tests der Startseiten-Kennzahlen (#71, #78). Alle Daten SYNTHETISCH.

use super::tests::*;
use crate::ids;
use crate::model::*;
use crate::scheduler::{Rating, Sm2};

const DAY: i64 = 86_400;

fn add_card(f: &mut Fixture, front: &str) -> String {
    let c = Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: front.into(),
        back: "Antwort.".into(),
        source_chunk_ids: vec![f.chunks[0].id.clone()],
        generator_model: None,
    };
    f.db.insert_card(&c).unwrap();
    c.id
}

#[test]
fn overview_counts_material_cards_and_due() {
    let mut f = fixture();
    let a = add_card(&mut f, "A?");
    add_card(&mut f, "B?");
    let now = 1_000_000;
    let o = &f.db.subject_overviews(now).unwrap()[0];
    assert_eq!(o.name, "LF7");
    assert_eq!(o.cards, 2);
    assert_eq!(o.due, 2, "neue Karten sind fällig");
    assert!(o.chunks >= 1);

    f.db.review_card(&Sm2, &a, Rating::Good, None, now).unwrap();
    let o = &f.db.subject_overviews(now).unwrap()[0];
    assert_eq!(o.due, 1, "gelernte Karte ist erst später wieder fällig");
    assert_eq!(f.db.subject_overviews(now + 30 * DAY).unwrap()[0].due, 2);
}

#[test]
fn streak_counts_consecutive_days_in_local_time() {
    let mut f = fixture();
    let c = add_card(&mut f, "A?");
    let base = 100 * DAY + 10 * 3600; // 10:00 UTC
    for d in [0, 1, 2, 4] {
        f.db.review_card(&Sm2, &c, Rating::Good, None, base + d * DAY)
            .unwrap();
    }
    // am Tag 2 geblieben: Serie 3 (0,1,2), Tag 4 liegt in der Zukunft
    let s = f.db.study_streak(base + 2 * DAY, 0).unwrap();
    assert_eq!((s.today, s.streak_days), (1, 3));
    // am Tag 3 noch nicht gelernt: Serie bleibt bis gestern
    let s = f.db.study_streak(base + 3 * DAY, 0).unwrap();
    assert_eq!((s.today, s.streak_days), (0, 3));
    // Tag 5 ohne Lernen: gestern (Tag 4) war gelernt, davor Lücke
    let s = f.db.study_streak(base + 5 * DAY, 0).unwrap();
    assert_eq!(s.streak_days, 1);
    // Tag 7: Serie gerissen
    assert_eq!(f.db.study_streak(base + 7 * DAY, 0).unwrap().streak_days, 0);
}

#[test]
fn streak_uses_timezone_offset() {
    let mut f = fixture();
    let c = add_card(&mut f, "A?");
    let ts = 100 * DAY + 23 * 3600; // 23:00 UTC = 01:00 am nächsten Tag in UTC+2
    f.db.review_card(&Sm2, &c, Rating::Good, None, ts).unwrap();
    assert_eq!(f.db.study_streak(ts, 0).unwrap().today, 1);
    // um 00:30 UTC+2 des Folgetags (22:30 UTC) ist die Karte von 23:00 UTC noch nicht passiert
    let s = f.db.study_streak(ts + 1800, 2 * 3600).unwrap();
    assert_eq!(s.today, 1);
}

#[test]
fn material_rows_and_preview() {
    let f = fixture();
    let rows = f.db.material_rows(&f.subject.id).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "LA1 Blind-Doku.pdf");
    assert_eq!(rows[0].status, "new");
    assert!(rows[0].chunks >= 1);
    let p = f.db.material_preview(&f.item.id, 20).unwrap();
    assert!(p.starts_with("OPC UA"));
    assert!(p.ends_with(" …"), "lange Texte werden gekürzt: {p}");
    let full = f.db.material_preview(&f.item.id, 10_000).unwrap();
    assert!(full.contains("Kommunikationsstandard"));
    assert!(f
        .db
        .material_preview("itm_gibt_es_nicht", 100)
        .unwrap()
        .is_empty());
}
