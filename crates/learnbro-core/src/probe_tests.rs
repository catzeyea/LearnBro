//! Tests der Probearbeit mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::assessment::AssessmentInput;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatRequest, ChatResponse, LlmProvider, Locality};
use crate::model::{ItemKind, Source as SourceRow, SourceType};
use crate::studyplan::{Priority, Recommendation};

struct ScriptedLlm {
    replies: RefCell<Vec<String>>,
    seen: RefCell<Vec<ChatRequest>>,
}

impl ScriptedLlm {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: RefCell::new(replies.iter().rev().map(|s| s.to_string()).collect()),
            seen: RefCell::new(Vec::new()),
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
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        self.seen.borrow_mut().push(req.clone());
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

const TASKS: &str = r#"{"title":"Netze","tasks":[
 {"type":"mc","prompt":"Wer verteilt bei MQTT die Nachrichten?",
  "choices":[{"text":"Broker","correct":true},{"text":"Client","correct":false},
             {"text":"Router","correct":false},{"text":"Switch","correct":false}],
  "solution":"Der Broker.","points":2,"calc_expression":"","calc_result":0,"sources":[1]},
 {"type":"free","prompt":"Erkläre TCP.","choices":[],"solution":"Verbindungsorientiert.",
  "points":4,"calc_expression":"","calc_result":0,"sources":[2]}]}"#;

fn setup() -> (Db, Subject, Assessment, Vec<String>) {
    let mut db = Db::open_in_memory().unwrap();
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
    let chunks: Vec<NewChunk> = ["MQTT nutzt einen Broker.", "TCP baut eine Verbindung auf."]
        .iter()
        .map(|t| NewChunk {
            text: t.to_string(),
            page_from: None,
            page_to: None,
        })
        .collect();
    db.replace_chunks(&item.id, &chunks).unwrap();
    let ids: Vec<String> = db
        .list_chunks(&item.id)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    let a = db
        .assessment_create(&AssessmentInput {
            subject_id: subject.id.clone(),
            title: "Klassenarbeit 2".into(),
            kind: "klassenarbeit".into(),
            topics: vec!["MQTT".into(), "TCP".into()],
            notes: "Taschenrechner erlaubt".into(),
            ..AssessmentInput::default()
        })
        .unwrap();
    (db, subject, a, ids)
}

fn opts() -> ProbeOptions {
    ProbeOptions {
        count: 4,
        critic: false,
        time_limit_minutes: Some(30),
        total_points: Some(40),
        ..ProbeOptions::default()
    }
}

#[test]
fn without_spots_or_embedder_it_explains_what_is_missing() {
    let (mut db, s, a, _) = setup();
    let llm = ScriptedLlm::new(&[]);
    let err = generate(
        &mut db,
        &s,
        &a,
        Models::single(&llm),
        None,
        &opts(),
        &mut |_| {},
    )
    .unwrap_err()
    .to_string();
    assert!(err.contains("Lernstellen"), "{err}");
}

#[test]
fn builds_a_timed_exam_from_the_spots_and_links_it_to_the_assessment() {
    let (mut db, s, a, ids) = setup();
    let rec = |topic: &str, chunk: &str| Recommendation {
        topic: topic.into(),
        priority: Priority::Must,
        reason: "x".into(),
        chunk_ids: vec![chunk.into()],
    };
    db.topic_hits_replace(
        &a.id,
        &a.topics,
        &[rec("MQTT", &ids[0]), rec("TCP", &ids[1])],
        &[],
        "Fake",
    )
    .unwrap();
    let llm = ScriptedLlm::new(&[TASKS]);
    let g = generate(
        &mut db,
        &s,
        &a,
        Models::single(&llm),
        None,
        &opts(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(g.questions.len(), 2);
    assert_eq!(g.exam.title, "Probearbeit: Klassenarbeit 2");
    assert_eq!(g.exam.time_limit_minutes, Some(30));
    // Der Auftrag nennt Themen, Hinweise und Punkte.
    let prompt = &llm.seen.borrow()[0].messages[0].content;
    assert!(prompt.contains("MQTT, TCP"), "{prompt}");
    assert!(prompt.contains("Taschenrechner erlaubt"));
    assert!(prompt.contains("etwa 40"));
    // Zuordnung und Titel sind gespeichert; jede Aufgabe hat eine Quelle.
    let linked = db.assessment_exams(&a.id).unwrap();
    assert_eq!(
        linked,
        [(
            g.exam.id.clone(),
            "Probearbeit: Klassenarbeit 2".to_string(),
            Some(30)
        )]
    );
    assert!(g.questions.iter().all(|q| !q.source_chunk_ids.is_empty()));
}

#[test]
fn rejects_invalid_time_limit_and_foreign_subject() {
    let (mut db, s, a, _) = setup();
    let llm = ScriptedLlm::new(&[]);
    let bad = ProbeOptions {
        time_limit_minutes: Some(0),
        ..opts()
    };
    assert!(generate(
        &mut db,
        &s,
        &a,
        Models::single(&llm),
        None,
        &bad,
        &mut |_| {}
    )
    .is_err());
    let other = db.create_subject("Anderes").unwrap();
    assert!(generate(
        &mut db,
        &other,
        &a,
        Models::single(&llm),
        None,
        &opts(),
        &mut |_| {}
    )
    .is_err());
}
