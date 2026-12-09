//! Tests des Fach-Chats mit Fake-Embedder und Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatResponse, Locality};
use crate::model::{ItemKind, Source, SourceType};

/// Bag-of-words über feste Stichwörter: gleiche Wörter → ähnliche Vektoren.
struct FakeEmbedder {
    locality: Locality,
    calls: RefCell<usize>,
}

const WORDS: &[&str] = &[
    "opc", "mqtt", "sensor", "aktor", "cps", "server", "client", "broker",
];

impl FakeEmbedder {
    fn new() -> Self {
        Self {
            locality: Locality::Local,
            calls: RefCell::new(0),
        }
    }
}

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> String {
        "fake:bow".into()
    }
    fn locality(&self) -> Locality {
        self.locality
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        *self.calls.borrow_mut() += 1;
        Ok(texts
            .iter()
            .map(|t| {
                let t = t.to_lowercase();
                let mut v: Vec<f32> = WORDS.iter().map(|w| t.matches(w).count() as f32).collect();
                v.push(0.01); // nie Nullvektor
                v
            })
            .collect())
    }
}

/// Gibt eine feste Antwort zurück und merkt sich die Anfrage.
struct FakeLlm {
    reply: String,
    locality: Locality,
    seen: RefCell<Option<ChatRequest>>,
}

impl LlmProvider for FakeLlm {
    fn name(&self) -> String {
        "Fake".into()
    }
    fn locality(&self) -> Locality {
        self.locality
    }
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        *self.seen.borrow_mut() = Some(req.clone());
        Ok(ChatResponse {
            text: self.reply.clone(),
            model: "fake".into(),
            truncated: false,
            usage: None,
        })
    }
}

fn llm(reply: &str) -> FakeLlm {
    FakeLlm {
        reply: reply.into(),
        locality: Locality::Local,
        seen: RefCell::new(None),
    }
}

fn setup() -> (Db, Subject, String) {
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
            title: "Protokolle.pdf".into(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    let texts = [
        "OPC UA arbeitet nach dem Client-Server-Prinzip. Ein OPC-Server stellt Daten bereit.",
        "MQTT nutzt einen Broker. Clients veröffentlichen Nachrichten beim Broker.",
        "Ein Sensor misst, ein Aktor greift ein. Sensor und Aktor gehören zum CPS.",
    ];
    let chunks: Vec<NewChunk> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| NewChunk {
            text: t.to_string(),
            page_from: Some(i as i64 + 1),
            page_to: Some(i as i64 + 1),
        })
        .collect();
    db.replace_chunks(&item.id, &chunks).unwrap();
    // ein zweites Fach, dessen Material nie auftauchen darf
    let other = db.create_subject("Deutsch").unwrap();
    let it2 = db
        .upsert_item(&NewItem {
            subject_id: other.id.clone(),
            source_id: "src_s".into(),
            remote_id: "r2".into(),
            kind: ItemKind::File,
            title: "Fremd.pdf".into(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    db.replace_chunks(
        &it2.id,
        &[NewChunk {
            text: "MQTT Broker MQTT Broker (fremdes Fach)".into(),
            page_from: None,
            page_to: None,
        }],
    )
    .unwrap();
    let e = FakeEmbedder::new();
    index_subject(&mut db, &other, &e, false, &mut |_, _| {}).unwrap();
    (db, subject, item.id)
}

#[test]
fn index_is_incremental_and_follows_changes() {
    let (mut db, subject, item_id) = setup();
    let e = FakeEmbedder::new();
    let mut seen = Vec::new();
    let r = index_subject(&mut db, &subject, &e, false, &mut |d, t| seen.push((d, t))).unwrap();
    assert_eq!((r.added, r.total), (3, 3));
    assert_eq!(seen.last(), Some(&(3, 3)));
    // Zweiter Lauf: nichts zu tun, kein Embedding-Aufruf
    let calls = *e.calls.borrow();
    let r = index_subject(&mut db, &subject, &e, false, &mut |_, _| {}).unwrap();
    assert_eq!((r.added, r.total), (0, 3));
    assert_eq!(*e.calls.borrow(), calls);
    // Datei geändert: alte Vektoren weg, neue dazu
    db.replace_chunks(
        &item_id,
        &[NewChunk {
            text: "Neue Fassung: OPC UA Sicherheit".into(),
            page_from: Some(1),
            page_to: Some(1),
        }],
    )
    .unwrap();
    let r = index_subject(&mut db, &subject, &e, false, &mut |_, _| {}).unwrap();
    assert_eq!((r.added, r.total), (1, 1));
    // --rebuild rechnet alles neu
    let r = index_subject(&mut db, &subject, &e, true, &mut |_, _| {}).unwrap();
    assert_eq!((r.added, r.total), (1, 1));
}

#[test]
fn retrieval_ranks_by_similarity_within_subject() {
    let (mut db, subject, _) = setup();
    let e = FakeEmbedder::new();
    index_subject(&mut db, &subject, &e, false, &mut |_, _| {}).unwrap();
    let hits = retrieve(&db, &subject, &e, "Wie funktioniert der MQTT Broker?", 3).unwrap();
    assert_eq!(hits.len(), 3);
    assert!(hits[0].chunk.text.starts_with("MQTT"));
    assert!(hits.iter().all(|h| h.item_title == "Protokolle.pdf"));
    assert!(hits[0].distance <= hits[1].distance);
}

#[test]
fn ask_builds_grounded_prompt_and_checks_citations() {
    let (mut db, subject, _) = setup();
    let e = FakeEmbedder::new();
    index_subject(&mut db, &subject, &e, false, &mut |_, _| {}).unwrap();
    let model = llm("Ein Sensor misst [1], ein Aktor greift ein [1][3]. Siehe auch [9].");
    let mut streamed = String::new();
    let a = ask(
        &db,
        &subject,
        &e,
        &model,
        "Was macht ein Sensor?",
        &[],
        2,
        &mut |t| streamed.push_str(t),
    )
    .unwrap();
    assert_eq!(streamed, a.text);
    assert_eq!(a.sources.len(), 2);
    assert_eq!(a.cited, vec![1]); // [3] und [9] gibt es nicht
    let req = model.seen.borrow().clone().unwrap();
    let system = req.system.unwrap();
    assert!(system.contains("[1] Protokolle.pdf, S. 3"));
    assert!(system.contains("ausschließlich"));
    assert_eq!(
        req.messages.last().unwrap().content,
        "Was macht ein Sensor?"
    );
}

#[test]
fn extra_paragraph_is_not_a_citation() {
    let (mut db, subject, _) = setup();
    let e = FakeEmbedder::new();
    index_subject(&mut db, &subject, &e, false, &mut |_, _| {}).unwrap();
    let model = llm(&format!(
        "Das Material nennt den Sensor nur [1].\n\n{EXTRA_LABEL} Ein Sensor wandelt Größen um [2]."
    ));
    let a = ask(&db, &subject, &e, &model, "Sensor?", &[], 2, &mut |_| {}).unwrap();
    assert_eq!(a.cited, vec![1]);
    let system = model.seen.borrow().clone().unwrap().system.unwrap();
    assert!(system.contains(EXTRA_LABEL));
    assert!(system.contains("nur, ohne ihn zu erklären"));
}

#[test]
fn not_indexed_and_cloud_are_refused() {
    let (db, subject, _) = setup();
    let e = FakeEmbedder::new();
    let err = retrieve(&db, &subject, &e, "x", 3).unwrap_err().to_string();
    assert!(err.contains("noch nicht indexiert"), "{err}");

    let mut cloud = llm("x");
    cloud.locality = Locality::Cloud;
    let err = ask(&db, &subject, &e, &cloud, "x", &[], 3, &mut |_| {}).unwrap_err();
    assert!(matches!(err, Error::CloudNotAllowed(_)));
    let mut ce = FakeEmbedder::new();
    ce.locality = Locality::Cloud;
    let mut db = db;
    assert!(index_subject(&mut db, &subject, &ce, false, &mut |_, _| {}).is_err());
}

#[test]
fn citation_parser() {
    assert_eq!(citations("a [2] b [1, 3] c [2][4]", 3), vec![1, 2, 3]);
    assert_eq!(citations("Array[0] und [x] und [", 5), Vec::<usize>::new());
    assert_eq!(citations("keine", 3), Vec::<usize>::new());
}
