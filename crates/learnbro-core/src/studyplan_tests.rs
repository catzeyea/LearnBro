//! Tests der KI-Themensuche mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::assessment::AssessmentInput;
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

fn setup() -> (Db, Subject, Vec<Source>, String) {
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
    let chunks: Vec<_> = ["MQTT nutzt einen Broker.", "TCP baut eine Verbindung auf."]
        .iter()
        .enumerate()
        .map(|(i, t)| NewChunk {
            text: t.to_string(),
            page_from: Some(i as i64 + 1),
            page_to: Some(i as i64 + 1),
        })
        .collect();
    db.replace_chunks(&item.id, &chunks).unwrap();
    let sources: Vec<Source> = db
        .list_chunks(&item.id)
        .unwrap()
        .into_iter()
        .map(|chunk| Source {
            chunk,
            title: "Netze.pdf".into(),
        })
        .collect();
    let a = db
        .assessment_create(&AssessmentInput {
            subject_id: subject.id.clone(),
            title: "KA".into(),
            kind: "klassenarbeit".into(),
            topics: vec!["MQTT".into(), "TCP".into(), "Subnetze".into()],
            ..AssessmentInput::default()
        })
        .unwrap();
    (db, subject, sources, a.id)
}

fn topics() -> Vec<String> {
    vec!["MQTT".into(), "TCP".into(), "Subnetze".into()]
}

const OK: &str = r#"{"ok": true, "problems": []}"#;

#[test]
fn recommendations_have_sources_and_are_sorted_by_priority() {
    let (db, subject, sources, _) = setup();
    let llm = ScriptedLlm::new(&[
        r#"{"recommendations":[
            {"topic":"tcp","sources":[2],"priority":"could","reason":"Vertiefung"},
            {"topic":"MQTT","sources":[1,1],"priority":"must","reason":"Lehrkraft nannte es"}]}"#,
        OK,
    ]);
    let mut steps = Vec::new();
    let f = rate(
        &db,
        &subject,
        Models::single(&llm),
        &sources,
        &topics(),
        "MQTT kommt dran",
        &mut |s| steps.push(s),
    )
    .unwrap();
    assert_eq!(steps, [Step::Draft, Step::Critique]);
    assert_eq!(f.recommendations.len(), 2);
    assert_eq!(f.recommendations[0].topic, "MQTT");
    assert_eq!(f.recommendations[0].priority, Priority::Must);
    assert_eq!(
        f.recommendations[0].chunk_ids,
        [sources[0].chunk.id.clone()]
    );
    assert_eq!(f.recommendations[1].topic, "TCP");
    assert!(f.dropped.is_empty());
}

#[test]
fn recommendations_without_valid_source_are_revised_then_dropped() {
    let (db, subject, sources, _) = setup();
    let bad = r#"{"recommendations":[
        {"topic":"Subnetze","sources":[9],"priority":"must","reason":"wichtig"},
        {"topic":"MQTT","sources":[1],"priority":"should","reason":"Broker"}]}"#;
    // Entwurf, Kritik meldet Probleme, Überarbeitung bleibt bei der falschen Quelle.
    let llm = ScriptedLlm::new(&[
        bad,
        r#"{"ok": false, "problems": ["Empfehlung 1: falsch"]}"#,
        bad,
    ]);
    let mut steps = Vec::new();
    let f = rate(
        &db,
        &subject,
        Models::single(&llm),
        &sources,
        &topics(),
        "",
        &mut |s| steps.push(s),
    )
    .unwrap();
    assert_eq!(steps, [Step::Draft, Step::Critique, Step::Revise]);
    assert_eq!(f.recommendations.len(), 1);
    assert_eq!(f.recommendations[0].topic, "MQTT");
    assert_eq!(f.dropped.len(), 1);
    assert!(f
        .problems
        .iter()
        .any(|p| p.contains("keine gültige Quelle")));
}

#[test]
fn unknown_topic_and_priority_are_dropped() {
    let (db, subject, sources, _) = setup();
    let d = r#"{"recommendations":[
        {"topic":"Erfunden","sources":[1],"priority":"must","reason":"x"},
        {"topic":"TCP","sources":[2],"priority":"wichtig","reason":"x"}]}"#;
    let fixed = r#"{"recommendations":[{"topic":"TCP","sources":[2],"priority":"should","reason":"Verbindungsaufbau"}]}"#;
    let llm = ScriptedLlm::new(&[d, OK, fixed]);
    let f = rate(
        &db,
        &subject,
        Models::single(&llm),
        &sources,
        &topics(),
        "",
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(f.recommendations.len(), 1);
    assert_eq!(f.recommendations[0].priority, Priority::Should);
}

#[test]
fn store_replaces_per_topic_and_keeps_sources() {
    let (mut db, _subject, sources, aid) = setup();
    let c0 = sources[0].chunk.id.clone();
    let c1 = sources[1].chunk.id.clone();
    let recs = vec![
        Recommendation {
            topic: "TCP".into(),
            priority: Priority::Could,
            reason: "a".into(),
            chunk_ids: vec![c1.clone()],
        },
        Recommendation {
            topic: "MQTT".into(),
            priority: Priority::Must,
            reason: "b".into(),
            chunk_ids: vec![c0.clone(), c1.clone()],
        },
    ];
    let gaps = vec![Gap {
        topic: "Subnetze".into(),
        hint: GAP_HINT.into(),
    }];
    db.topic_hits_replace(&aid, &topics(), &recs, &gaps, "Fake")
        .unwrap();
    let list = db.topic_hits_list(&aid).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].topic, "MQTT");
    assert_eq!(list[0].chunk_ids.len(), 2);
    assert_eq!(list[0].model, "Fake");
    assert_eq!(db.topic_gaps_list(&aid).unwrap().len(), 1);

    db.topic_hit_set_done(&list[0].id, true).unwrap();
    assert!(db.topic_hits_list(&aid).unwrap()[0].done);

    // Nur ein Thema neu: das andere bleibt, auch sein Haken.
    let again = vec![Recommendation {
        topic: "TCP".into(),
        priority: Priority::Must,
        reason: "neu".into(),
        chunk_ids: vec![c1],
    }];
    db.topic_hits_replace(&aid, &["tcp".to_string()], &again, &[], "Fake2")
        .unwrap();
    let list = db.topic_hits_list(&aid).unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|h| h.topic == "MQTT" && h.done));
    assert!(list
        .iter()
        .any(|h| h.topic == "TCP" && h.reason == "neu" && h.model == "Fake2"));
    assert_eq!(db.topic_gaps_list(&aid).unwrap().len(), 1);
}

#[test]
fn store_refuses_recommendation_without_source() {
    let (mut db, _s, _src, aid) = setup();
    let r = vec![Recommendation {
        topic: "TCP".into(),
        priority: Priority::Must,
        reason: "x".into(),
        chunk_ids: vec![],
    }];
    assert!(db
        .topic_hits_replace(&aid, &topics(), &r, &[], "Fake")
        .is_err());
    assert!(db.topic_hits_list(&aid).unwrap().is_empty());
}

#[test]
fn deleting_the_assessment_removes_its_results() {
    let (mut db, _s, sources, aid) = setup();
    let r = vec![Recommendation {
        topic: "TCP".into(),
        priority: Priority::Must,
        reason: "x".into(),
        chunk_ids: vec![sources[1].chunk.id.clone()],
    }];
    db.topic_hits_replace(&aid, &topics(), &r, &[], "Fake")
        .unwrap();
    db.assessment_delete(&aid).unwrap();
    assert!(db.topic_hits_list(&aid).unwrap().is_empty());
}
