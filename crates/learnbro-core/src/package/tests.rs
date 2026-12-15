//! Tests des Lernpakets. Alle Daten SYNTHETISCH.

use serde_json::Value;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::ids::new_id;
use crate::model::{
    Card, Choice, Exam, ItemKind, Question, Source, SourceType, StudySheet, StudySheetSection,
};

const SECRET_URL: &str =
    "https://moodle.synth.example/pluginfile.php/1/x.pdf?token=SYNTH-TOKEN-123";
const BASE_URL: &str = "https://moodle.synth.example";

fn setup() -> (Db, Subject) {
    let mut db = Db::open_in_memory().unwrap();
    db.upsert_source(&Source {
        id: "src_s".into(),
        source_type: SourceType::Moodle,
        base_url: Some(BASE_URL.into()),
        name: "synthetisch".into(),
    })
    .unwrap();
    let subject = db.create_subject("LF7").unwrap();
    let item = db
        .upsert_item(&NewItem {
            subject_id: subject.id.clone(),
            source_id: "src_s".into(),
            remote_id: "r1".into(),
            kind: ItemKind::Link,
            title: "Protokolle.pdf".into(),
            section: None,
            mime: None,
            content_hash: Some("abc".into()),
            remote_modified: Some(5),
            url: Some(SECRET_URL.into()),
        })
        .unwrap();
    db.replace_chunks(
        &item.id,
        &[
            NewChunk {
                text: "OPC UA ist Client-Server.".into(),
                page_from: Some(1),
                page_to: Some(1),
            },
            NewChunk {
                text: "MQTT nutzt einen Broker.".into(),
                page_from: Some(2),
                page_to: Some(2),
            },
            NewChunk {
                text: "Niemand zitiert mich.".into(),
                page_from: None,
                page_to: None,
            },
        ],
    )
    .unwrap();
    let chunks = db.list_chunks(&item.id).unwrap();
    // Embeddings anlegen, die nie ins Paket dürfen.
    let space = db.embedding_space("synth:model", 2).unwrap();
    let vecs: Vec<_> = chunks
        .iter()
        .map(|c| (c.id.clone(), vec![0.5f32, 0.25]))
        .collect();
    db.insert_embeddings(&space, &subject.id, &vecs).unwrap();

    let q = |prompt: &str, c: &str, status: ContentStatus| Question {
        id: new_id("q"),
        subject_id: subject.id.clone(),
        question_type: QuestionType::MultipleChoice,
        prompt: prompt.into(),
        solution: "A".into(),
        points: Some(2.0),
        origin: QuestionOrigin::Generated,
        status,
        generator_model: Some("synth-model".into()),
        difficulty: Some(Difficulty::Easy),
        choices: vec![
            Choice {
                text: "Client-Server".into(),
                correct: true,
            },
            Choice {
                text: "Ring".into(),
                correct: false,
            },
        ],
        check_note: Some("Nachgerechnet".into()),
        source_chunk_ids: vec![c.into()],
    };
    let q1 = q("Wie arbeitet OPC UA?", &chunks[0].id, ContentStatus::Ok);
    let q2 = q("Abgelehnte Frage", &chunks[1].id, ContentStatus::Rejected);
    let q3 = q(
        "Wozu dient ein Broker?",
        &chunks[1].id,
        ContentStatus::Flagged,
    );
    let exam = Exam {
        id: new_id("exam"),
        title: "Übungsblatt 1".into(),
        subject_ids: vec![subject.id.clone()],
        derived_from_item_id: None,
        time_limit_minutes: Some(30),
        question_ids: vec![],
    };
    db.insert_exam_with_questions(&exam, &[q1.clone(), q3])
        .unwrap();
    db.insert_question(&q2).unwrap();
    db.insert_card(&Card {
        id: new_id("card"),
        subject_id: subject.id.clone(),
        front: "Was ist ein Broker?".into(),
        back: "Vermittler bei MQTT".into(),
        source_chunk_ids: vec![chunks[1].id.clone()],
        generator_model: None,
    })
    .unwrap();
    db.insert_study_sheet(&StudySheet {
        id: new_id("sheet"),
        subject_id: subject.id.clone(),
        title: "Protokolle".into(),
        generator_model: Some("synth-model".into()),
        sections: vec![StudySheetSection {
            heading: "Überblick".into(),
            body: "OPC UA ist Client-Server.".into(),
            source_chunk_ids: vec![chunks[0].id.clone()],
        }],
    })
    .unwrap();
    (db, subject)
}

#[test]
fn export_roundtrips_through_strict_parse() {
    let (db, s) = setup();
    let pkg = export(&db, &[s]).unwrap();
    assert_eq!((pkg.format.as_str(), pkg.version), ("learnbro.package", 1));
    // abgelehnte Aufgabe fehlt, nur zitierte Chunks sind drin
    assert_eq!(pkg.questions.len(), 2);
    assert!(pkg.questions.iter().all(|q| q.prompt != "Abgelehnte Frage"));
    assert_eq!(pkg.chunks.len(), 2);
    assert!(pkg.chunks.iter().all(|c| c.text != "Niemand zitiert mich."));
    assert_eq!(
        (pkg.exams.len(), pkg.cards.len(), pkg.study_sheets.len()),
        (1, 1, 1)
    );
    assert_eq!(pkg.exams[0].question_ids.len(), 2);
    let json = pkg.to_json().unwrap();
    assert_eq!(parse(&json).unwrap(), pkg);
}

#[test]
fn no_embeddings_no_credentials_no_addresses() {
    let (db, s) = setup();
    let json = export(&db, &[s]).unwrap().to_json().unwrap();
    for forbidden in [
        "SYNTH-TOKEN",
        "token",
        BASE_URL,
        "pluginfile",
        "http",
        "embedding",
        "0.25",
        "password",
        "apiKey",
        "api-key",
        "secret",
        "generatorModel",
        "src_s",
    ] {
        assert!(!json.contains(forbidden), "„{forbidden}“ steht im Paket");
    }
    // Nur diese Felder auf oberster Ebene.
    let v: Value = serde_json::from_str(&json).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    let mut keys = keys;
    keys.sort();
    assert_eq!(
        keys,
        [
            "cards",
            "chunks",
            "createdAt",
            "exams",
            "format",
            "questions",
            "studySheets",
            "subjects",
            "version"
        ]
    );
}

fn mutate(f: impl FnOnce(&mut Value)) -> String {
    let (db, s) = setup();
    let mut v: Value =
        serde_json::from_str(&export(&db, &[s]).unwrap().to_json().unwrap()).unwrap();
    f(&mut v);
    v.to_string()
}

#[test]
fn rejects_unknown_version_format_and_fields() {
    let err = parse(&mutate(|v| v["version"] = 2.into()))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Version") && err.contains("nicht unterstützt"),
        "{err}"
    );
    let err = parse(&mutate(|v| v["format"] = "anderes".into()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("format"), "{err}");
    let err = parse(&mutate(|v| v["extra"] = 1.into()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("extra"), "{err}");
    let err = parse(&mutate(|v| v["cards"][0]["apiKey"] = "sk-x".into()))
        .unwrap_err()
        .to_string();
    assert!(err.contains("apiKey"), "{err}");
    assert!(parse("kein json").is_err());
}

#[test]
fn rejects_broken_references() {
    // Karte ohne Quelle
    assert!(parse(&mutate(
        |v| v["cards"][0]["sourceChunkIds"] = serde_json::json!([])
    ))
    .is_err());
    // Quelle zeigt ins Leere
    let err = parse(&mutate(|v| {
        v["questions"][0]["sourceChunkIds"] = serde_json::json!(["chunk_fehlt"])
    }))
    .unwrap_err()
    .to_string();
    assert!(err.contains("fehlt im Paket"), "{err}");
    // unbekanntes Fach, unbekannter Typ, abgelehnter Status, fehlende Aufgabe im Blatt
    assert!(parse(&mutate(|v| v["cards"][0]["subjectId"] = "x".into())).is_err());
    assert!(parse(&mutate(|v| v["questions"][0]["type"] = "quiz".into())).is_err());
    assert!(parse(&mutate(|v| v["questions"][0]["status"] = "rejected".into())).is_err());
    assert!(parse(&mutate(
        |v| v["exams"][0]["questionIds"] = serde_json::json!(["q_x"])
    ))
    .is_err());
    // doppelte ID
    assert!(parse(&mutate(|v| {
        let c = v["subjects"][0].clone();
        v["subjects"].as_array_mut().unwrap().push(c);
    }))
    .is_err());
    // nicht zitierter Chunk
    assert!(parse(&mutate(|v| {
        v["chunks"].as_array_mut().unwrap().push(serde_json::json!(
            {"id": "c_extra", "itemTitle": "x", "text": "y", "pageFrom": null, "pageTo": null}
        ));
    }))
    .is_err());
}

#[test]
fn exam_with_questions_outside_selection_is_left_out() {
    let (db, s) = setup();
    let other = db.create_subject("LF8").unwrap();
    // Paket nur mit LF8: leer, aber gültig
    let pkg = export(&db, &[other]).unwrap();
    assert!(pkg.questions.is_empty() && pkg.exams.is_empty() && pkg.chunks.is_empty());
    validate(&pkg).unwrap();
    assert!(export(&db, &[]).is_err());
    let _ = s;
}

#[test]
fn schema_file_matches_the_format() {
    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/learnbro-package.schema.json"
    ))
    .unwrap();
    assert_eq!(schema["properties"]["format"]["const"], FORMAT);
    assert_eq!(schema["properties"]["version"]["const"], VERSION);
    let (db, s) = setup();
    let v: Value = serde_json::from_str(&export(&db, &[s]).unwrap().to_json().unwrap()).unwrap();
    // Jedes Feld der Daten steht im Schema und umgekehrt (je Objektart).
    let defs = &schema["$defs"];
    let check = |sample: &Value, def: &str| {
        let mut have: Vec<&str> = sample
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let mut want: Vec<&str> = defs[def]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        have.sort();
        want.sort();
        assert_eq!(have, want, "{def}");
        assert_eq!(defs[def]["additionalProperties"], false, "{def}");
    };
    let top: Vec<&str> = {
        let mut k: Vec<&str> = schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        k.sort();
        k
    };
    let mut have: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    have.sort();
    assert_eq!(have, top);
    assert_eq!(schema["additionalProperties"], false);
    check(&v["subjects"][0], "subject");
    check(&v["chunks"][0], "chunk");
    check(&v["questions"][0], "question");
    check(&v["questions"][0]["choices"][0], "choice");
    check(&v["exams"][0], "exam");
    check(&v["cards"][0], "card");
    check(&v["studySheets"][0], "studySheet");
    check(&v["studySheets"][0]["sections"][0], "section");
}
