//! Tests der Prüfung-aus-Vorlage (#23) mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatResponse, LlmProvider, Locality};
use crate::model::{Source as SourceRow, SourceType};

struct Scripted {
    replies: RefCell<Vec<String>>,
    seen: RefCell<Vec<ChatRequest>>,
}

impl Scripted {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: RefCell::new(replies.iter().rev().map(|s| s.to_string()).collect()),
            seen: RefCell::new(Vec::new()),
        }
    }
}

impl LlmProvider for Scripted {
    fn name(&self) -> String {
        "Fake".into()
    }
    fn locality(&self) -> Locality {
        Locality::Local
    }
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        self.seen.borrow_mut().push(req.clone());
        Ok(ChatResponse {
            text: self.replies.borrow_mut().pop().expect("zu wenig Antworten"),
            model: "fake".into(),
            truncated: false,
            usage: None,
        })
    }
}

fn item(db: &Db, s: &Subject, remote: &str, title: &str, kind: ItemKind) -> String {
    db.upsert_item(&NewItem {
        subject_id: s.id.clone(),
        source_id: "src_s".into(),
        remote_id: remote.into(),
        kind,
        title: title.into(),
        section: None,
        mime: None,
        content_hash: None,
        remote_modified: None,
        url: None,
    })
    .unwrap()
    .id
}

fn chunk(text: &str) -> NewChunk {
    NewChunk {
        text: text.into(),
        page_from: Some(1),
        page_to: Some(1),
    }
}

fn setup() -> (Db, Subject, String, String) {
    let mut db = Db::open_in_memory().unwrap();
    db.upsert_source(&SourceRow {
        id: "src_s".into(),
        source_type: SourceType::Upload,
        base_url: None,
        name: "synthetisch".into(),
    })
    .unwrap();
    let s = db.create_subject("LF7").unwrap();
    let exam = item(&db, &s, "e1", "Alte Prüfung.pdf", ItemKind::Exam);
    let mat = item(&db, &s, "m1", "Netze.pdf", ItemKind::File);
    db.replace_chunks(
        &exam,
        &[chunk(
            "Aufgabe 1 (2 Punkte): Wer verteilt bei MQTT? Zeit: 90 Minuten.",
        )],
    )
    .unwrap();
    db.replace_chunks(
        &mat,
        &[
            chunk("MQTT nutzt einen Broker."),
            chunk("t = Datenmenge / Datenrate."),
        ],
    )
    .unwrap();
    (db, s, exam, mat)
}

const STRUCTURE: &str = r#"{"title":"Synth-Zwischenprüfung","time_limit_minutes":90,"tasks":[
 {"type":"mc","topic":"MQTT","points":2},{"type":"calc","topic":"Übertragungszeit","points":6}]}"#;

const TASKS: &str = r#"{"title":"Neue Prüfung","tasks":[
 {"type":"mc","prompt":"Wer verteilt bei MQTT die Nachrichten?",
  "choices":[{"text":"Broker","correct":true},{"text":"Client","correct":false},{"text":"Router","correct":false}],
  "solution":"Der Broker.","points":2,"calc_expression":"","calc_result":0,"sources":[1]},
 {"type":"calc","prompt":"800 MBit bei 100 MBit/s?","choices":[],"solution":"800/100 = 8 s","points":6,
  "calc_expression":"800 / 100","calc_result":8,"sources":[2]}]}"#;

fn run(db: &mut Db, s: &Subject, m: &Scripted, tpl: &str) -> Result<Generated> {
    generate(
        db,
        s,
        Models::single(m),
        tpl,
        &Scope::Subject,
        Difficulty::Medium,
        false,
        &mut |_| {},
    )
}

#[test]
fn new_exam_follows_structure_and_never_cites_the_template() {
    let (mut db, s, tpl, _) = setup();
    let m = Scripted::new(&[STRUCTURE, TASKS]);
    let g = run(&mut db, &s, &m, &tpl).unwrap();
    assert_eq!(g.questions.len(), 2);
    assert_eq!(g.exam.time_limit_minutes, Some(90));
    assert_eq!(g.exam.derived_from_item_id.as_deref(), Some(tpl.as_str()));
    // Quellen sind nur Material, die Vorlage ist nicht dabei
    assert_eq!(g.sources.len(), 2);
    assert!(g.sources.iter().all(|x| x.title == "Netze.pdf"));
    let stored = db.get_exam(&g.exam.id).unwrap().unwrap();
    assert_eq!(stored.time_limit_minutes, Some(90));
    // zweite Anfrage enthält den Aufbau und die Punkte
    let req = m.seen.borrow()[1].messages[0].content.clone();
    assert!(req.contains("1. Typ mc, 2 Punkte, Thema: MQTT"), "{req}");
    assert!(req.contains("2. Typ calc, 6 Punkte"), "{req}");
    // Der Vorlagentext selbst wird nur zur Analyse gesendet, nicht an den Generator
    assert!(!req.contains("Wer verteilt bei MQTT? Zeit"));
}

#[test]
fn rejects_non_exam_other_subject_and_empty_template() {
    let (mut db, s, tpl, mat) = setup();
    let m = Scripted::new(&[]);
    assert!(run(&mut db, &s, &m, &mat).is_err(), "kein Exam-Item");
    assert!(run(&mut db, &s, &m, "itm_fehlt").is_err());
    let other = db.create_subject("LF8").unwrap();
    assert!(run(&mut db, &other, &m, &tpl).is_err(), "anderes Fach");
    db.replace_chunks(&tpl, &[]).unwrap();
    let e = run(&mut db, &s, &m, &tpl).unwrap_err();
    assert!(e.to_string().contains("OCR"), "{e}");
}

#[test]
fn empty_structure_is_an_error() {
    let (mut db, s, tpl, _) = setup();
    let m = Scripted::new(&[r#"{"title":"x","time_limit_minutes":0,"tasks":[]}"#]);
    assert!(run(&mut db, &s, &m, &tpl).is_err());
}

#[test]
fn template_without_other_material_is_rejected() {
    let (mut db, s, tpl, mat) = setup();
    db.replace_chunks(&mat, &[]).unwrap();
    let m = Scripted::new(&[STRUCTURE]);
    let e = run(&mut db, &s, &m, &tpl).unwrap_err();
    assert!(e.to_string().contains("kein Material"), "{e}");
}

#[test]
fn choice_parsing_and_scoring() {
    assert_eq!(parse_choice("b", 4), Some(1));
    assert_eq!(parse_choice(" C) ", 4), Some(2));
    assert_eq!(parse_choice("2", 4), Some(1));
    assert_eq!(parse_choice("e", 4), None);
    assert_eq!(parse_choice("0", 4), None);
    assert_eq!(parse_choice("", 4), None);
    assert_eq!(parse_choice("Broker", 4), None);

    let (mut db, s, tpl, _) = setup();
    let m = Scripted::new(&[STRUCTURE, TASKS]);
    let g = run(&mut db, &s, &m, &tpl).unwrap();
    let q = g.questions.iter().find(|q| !q.choices.is_empty()).unwrap();
    let right = q.choices.iter().position(|c| c.correct).unwrap();
    let letter = (b'a' + right as u8) as char;
    assert_eq!(score_mc(q, &letter.to_string()), 2.0);
    let wrong = (right + 1) % q.choices.len();
    assert_eq!(
        score_mc(q, &((b'a' + wrong as u8) as char).to_string()),
        0.0
    );
    assert_eq!(score_mc(q, "x"), 0.0);
}

#[test]
fn grades_follow_the_ihk_scale() {
    assert_eq!(ihk_grade(100.0), 1);
    assert_eq!(ihk_grade(92.0), 1);
    assert_eq!(ihk_grade(91.9), 2);
    assert_eq!(ihk_grade(67.0), 3);
    assert_eq!(ihk_grade(50.0), 4);
    assert_eq!(ihk_grade(49.0), 5);
    assert_eq!(ihk_grade(29.9), 6);
}
