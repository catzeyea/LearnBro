//! Tests der Schwachstellen-Analyse. Alle Daten SYNTHETISCH.

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::ids;
use crate::model::{Card, ItemKind, Source, SourceType};

fn stat(title: &str, reviews: i64, failures: i64) -> ItemReviews {
    ItemReviews {
        item_id: format!("itm_{title}"),
        title: title.into(),
        section: None,
        cards: 1,
        reviews,
        failures,
    }
}

#[test]
fn ranks_weak_topics_and_ignores_thin_data() {
    let a = analyze(
        vec![
            stat("Netze", 10, 5),
            stat("MQTT", 10, 8),
            stat("OPC", 10, 1),
            stat("Neu", 2, 2),
            stat("Grenze", 5, 2),
        ],
        MIN_REVIEWS,
        WEAK_RATE,
    );
    let weak: Vec<_> = a.weak.iter().map(|t| t.stats.title.as_str()).collect();
    assert_eq!(weak, ["MQTT", "Netze", "Grenze"], "40 % zählt als schwach");
    assert_eq!(a.fine.len(), 1);
    assert_eq!(a.fine[0].stats.title, "OPC");
    assert_eq!(a.too_few.len(), 1, "2 Antworten sind keine Aussage");
}

#[test]
fn db_stats_follow_card_sources() {
    let mut db = Db::open_in_memory().unwrap();
    db.upsert_source(&Source {
        id: "src_s".into(),
        source_type: SourceType::Upload,
        base_url: None,
        name: "synthetisch".into(),
    })
    .unwrap();
    let subject = db.create_subject("LF7").unwrap();
    let item = db
        .upsert_item(&NewItem {
            subject_id: subject.id.clone(),
            source_id: "src_s".into(),
            remote_id: "r1".into(),
            kind: ItemKind::File,
            title: "Netze.pdf".into(),
            section: Some("Teil 1".into()),
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    let chunks = db
        .replace_chunks(
            &item.id,
            &[NewChunk {
                text: "MQTT nutzt einen Broker.".into(),
                page_from: Some(1),
                page_to: Some(1),
            }],
        )
        .unwrap()
        .0;
    let card = |front: &str| Card {
        id: ids::new_id("card"),
        subject_id: subject.id.clone(),
        front: front.into(),
        back: "x".into(),
        source_chunk_ids: vec![chunks[0].id.clone()],
        generator_model: None,
    };
    let (c1, c2) = (card("A?"), card("B?"));
    db.insert_card(&c1).unwrap();
    db.insert_card(&c2).unwrap();
    // c1: 5 Antworten, 3 verfehlt (Qualität 1); c2: 1 Antwort, gut
    for q in [1, 1, 1, 4, 5] {
        db.record_review_for_test(&c1.id, q);
    }
    db.record_review_for_test(&c2.id, 4);

    let stats = db.review_stats_by_item(&subject.id).unwrap();
    assert_eq!(stats.len(), 1);
    assert_eq!(
        (stats[0].cards, stats[0].reviews, stats[0].failures),
        (2, 6, 3)
    );
    assert_eq!(stats[0].section.as_deref(), Some("Teil 1"));
    let a = analyze_subject(&db, &subject.id).unwrap();
    assert_eq!(a.weak.len(), 1, "6 Antworten, 50 % verfehlt");

    // Fach ohne ReviewLog: nichts
    let other = db.create_subject("LF8").unwrap();
    assert!(db.review_stats_by_item(&other.id).unwrap().is_empty());
}
