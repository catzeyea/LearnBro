//! Tests des Karten-Generators mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatResponse, LlmProvider, Locality};
use crate::model::{ItemKind, Source as SourceRow, SourceType};

struct ScriptedLlm {
    replies: RefCell<Vec<String>>,
}

impl ScriptedLlm {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: RefCell::new(replies.iter().rev().map(|s| s.to_string()).collect()),
        }
    }
}

impl LlmProvider for ScriptedLlm {
    fn name(&self) -> String {
        "Fake".into()
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    fn chat(&self, _req: &ChatRequest) -> Result<ChatResponse> {
        let text = self
            .replies
            .borrow_mut()
            .pop()
            .expect("mehr Anfragen als Antworten");
        Ok(ChatResponse {
            text,
            model: "fake".into(),
            truncated: false,
            usage: None,
        })
    }
}

fn setup() -> (Db, Subject) {
    let db = Db::open_in_memory().unwrap();
    db.upsert_source(&SourceRow {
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
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    let mut db = db;
    let chunks: Vec<_> = [
        "MQTT nutzt einen Broker (Publish/Subscribe).",
        "Die Übertragungszeit ergibt sich aus Datenmenge geteilt durch Datenrate.",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| NewChunk {
        text: t.to_string(),
        page_from: Some(i as i64 + 1),
        page_to: Some(i as i64 + 1),
    })
    .collect();
    db.replace_chunks(&item.id, &chunks).unwrap();
    (db, subject)
}

fn opts(critic: bool) -> Options<'static> {
    Options {
        count: 5,
        difficulty: Difficulty::Standard,
        card_type: CardType::Mixed,
        critic,
        focus: None,
        hint: None,
    }
}

const OK_CRITIC: &str = r#"{"ok":true,"problems":[]}"#;

#[test]
fn generates_cards_with_sources_and_drops_bad_ones() {
    let (mut db, s) = setup();
    let draft = r#"{"cards":[
      {"front":"Wer verteilt bei MQTT die Nachrichten?","back":"Der Broker.","sources":[1]},
      {"front":"Wie berechnet man die Übertragungszeit?","back":"Datenmenge / Datenrate.","sources":[2]},
      {"front":"Was ist TCP?","back":"…","sources":[9]},
      {"front":"Wer verteilt bei MQTT die Nachrichten","back":"Broker","sources":[1]}
    ]}"#;
    // Entwurf hat Probleme (Quelle 9) → Überarbeitung liefert dieselben Karten
    let fake = ScriptedLlm::new(&[draft, OK_CRITIC, draft]);
    let mut steps = Vec::new();
    let g = generate(
        &mut db,
        &s,
        Models::single(&fake),
        &Scope::Subject,
        &opts(true),
        &mut |st| steps.push(st),
    )
    .unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Critique, Step::Revise]);
    assert_eq!(g.cards.len(), 2);
    assert_eq!(g.dropped.len(), 2, "{:?}", g.dropped);
    assert!(g.dropped.iter().any(|d| d.contains("keine gültige Quelle")));
    assert!(g.dropped.iter().any(|d| d.contains("Duplikat")));
    let stored = db.list_cards(&s.id).unwrap();
    assert_eq!(stored.len(), 2);
    assert!(stored.iter().all(|c| !c.source_chunk_ids.is_empty()));
    let md = to_markdown(&db, &stored).unwrap();
    assert!(md.contains("Quelle: Netze.pdf, S. 1"), "{md}");
}

#[test]
fn duplicates_of_existing_cards_are_dropped() {
    let (mut db, s) = setup();
    let draft = r#"{"cards":[
      {"front":"Wer verteilt bei MQTT die Nachrichten?","back":"Der Broker.","sources":[1]}]}"#;
    let fake = ScriptedLlm::new(&[draft, draft]);
    generate(
        &mut db,
        &s,
        Models::single(&fake),
        &Scope::Subject,
        &opts(false),
        &mut |_| {},
    )
    .unwrap();
    // zweiter Lauf: nur das Duplikat → Fehler, nichts Neues gespeichert
    let err = generate(
        &mut db,
        &s,
        Models::single(&fake),
        &Scope::Subject,
        &opts(false),
        &mut |_| {},
    )
    .unwrap_err();
    assert!(err.to_string().contains("Duplikat"), "{err}");
    assert_eq!(db.list_cards(&s.id).unwrap().len(), 1);
}

#[test]
fn check_flags_long_back_and_multiple_questions() {
    let d = Draft {
        cards: vec![DraftCard {
            front: "Was ist A? Und B?".into(),
            back: "x".repeat(MAX_BACK_CHARS + 1),
            sources: vec![1],
        }],
    };
    let p = check(&d, 1);
    assert_eq!(p.len(), 2, "{p:?}");
}

#[test]
fn duplicate_detection() {
    assert!(is_duplicate("Was ist ein Broker?", "was ist ein  broker"));
    assert!(!is_duplicate("Was ist ein Broker?", "Was ist ein Router?"));
    assert!(!is_duplicate("", "x"));
}

#[test]
fn count_limits_are_enforced() {
    let (mut db, s) = setup();
    let fake = ScriptedLlm::new(&[]);
    let mut o = opts(false);
    o.count = 0;
    assert!(generate(
        &mut db,
        &s,
        Models::single(&fake),
        &Scope::Subject,
        &o,
        &mut |_| {}
    )
    .is_err());
    o.count = MAX_COUNT + 1;
    assert!(generate(
        &mut db,
        &s,
        Models::single(&fake),
        &Scope::Subject,
        &o,
        &mut |_| {}
    )
    .is_err());
}

#[test]
fn cards_from_sheet_use_sheet_chunks() {
    use crate::model::{StudySheet, StudySheetSection};
    let (mut db, s) = setup();
    let item = db.list_items(&s.id).unwrap().remove(0);
    let chunks = db.list_chunks(&item.id).unwrap();
    let sheet = StudySheet {
        id: ids::new_id("sht"),
        subject_id: s.id.clone(),
        title: "Netze".into(),
        generator_model: None,
        sections: vec![StudySheetSection {
            heading: "MQTT".into(),
            body: "Broker verteilt.".into(),
            source_chunk_ids: vec![chunks[0].id.clone()],
        }],
    };
    db.insert_study_sheet(&sheet).unwrap();
    let (sources, hint) = sources_of_sheet(&db, &sheet).unwrap();
    assert_eq!(sources.len(), 1);
    assert!(hint.contains("Broker"));
    let fake = ScriptedLlm::new(&[
        r#"{"cards":[{"front":"Wer verteilt bei MQTT?","back":"Der Broker.","sources":[1]}]}"#,
    ]);
    let g = generate_from_sources(
        &mut db,
        &s,
        Models::single(&fake),
        sources,
        &opts(false),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(g.cards[0].source_chunk_ids, vec![chunks[0].id.clone()]);
}

#[test]
fn request_carries_difficulty_and_card_type() {
    let mut o = opts(true);
    let plain = card_request(&o);
    assert!(!plain.contains("Schwierigkeit") && !plain.contains("Kartentyp"));
    o.difficulty = Difficulty::Exam;
    o.card_type = CardType::Cloze;
    let r = card_request(&o);
    assert!(r.contains("Prüfungsniveau") && r.contains("Lückentext") && r.contains("____"));
    o.difficulty = Difficulty::Basic;
    o.card_type = CardType::Definition;
    let r = card_request(&o);
    assert!(r.contains("Grundlagen") && r.contains("Fachbegriff"));
}

#[test]
fn difficulty_and_type_parse_their_short_names() {
    assert_eq!(Difficulty::parse("exam").unwrap(), Difficulty::Exam);
    assert_eq!(CardType::parse("qa").unwrap(), CardType::Qa);
    assert_eq!(CardType::default(), CardType::Mixed);
    assert!(Difficulty::parse("schwer").is_err());
    assert!(CardType::parse("quiz").is_err());
}
