//! Tests der Datenbank-Schicht (In-Memory, synthetische Daten).

use super::*;
use crate::ids;
use crate::model::*;

struct Fixture {
    db: Db,
    subject: Subject,
    item: Item,
    chunks: Vec<Chunk>,
}

fn source() -> Source {
    Source {
        id: "src_moodle".into(),
        source_type: SourceType::Moodle,
        base_url: Some("https://moodle.example.org".into()),
        name: "Moodle (synthetisch)".into(),
    }
}

fn new_item(subject_id: &str, remote_id: &str, title: &str) -> NewItem {
    NewItem {
        subject_id: subject_id.into(),
        source_id: "src_moodle".into(),
        remote_id: remote_id.into(),
        kind: ItemKind::File,
        title: title.into(),
        section: Some("Abschnitt 1".into()),
        mime: Some("application/pdf".into()),
        content_hash: Some("aa".repeat(32)),
        remote_modified: Some(1_700_000_000),
    }
}

fn fixture() -> Fixture {
    let mut db = Db::open_in_memory().unwrap();
    db.upsert_source(&source()).unwrap();
    let subject = db.create_subject("LF7").unwrap();
    let item = db
        .upsert_item(&new_item(&subject.id, "101", "LA1 Blind-Doku.pdf"))
        .unwrap();
    let chunks = db
        .replace_chunks(
            &item.id,
            &[
                NewChunk {
                    text: "OPC UA ist ein Kommunikationsstandard.".into(),
                    page_from: Some(1),
                    page_to: Some(1),
                },
                NewChunk {
                    text: "Ein CPS verbindet Physik und Software.".into(),
                    page_from: Some(2),
                    page_to: Some(2),
                },
            ],
        )
        .unwrap();
    Fixture {
        db,
        subject,
        item,
        chunks,
    }
}

fn question(f: &Fixture, sources: Vec<String>) -> Question {
    Question {
        id: ids::new_id("q"),
        subject_id: f.subject.id.clone(),
        question_type: QuestionType::Free,
        prompt: "Was ist OPC UA?".into(),
        solution: "Ein Kommunikationsstandard.".into(),
        points: Some(2.0),
        origin: QuestionOrigin::Generated,
        status: ContentStatus::Ok,
        generator_model: Some("test".into()),
        source_chunk_ids: sources,
    }
}

// ---------- Migrationen & Erweiterungen ----------

#[test]
fn migrates_from_empty_to_current() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
}

#[test]
fn migration_is_idempotent_on_reopen() {
    let dir = std::env::temp_dir().join(ids::new_id("lbtest"));
    let path = dir.join("learnbro.db");
    {
        let db = Db::open(&path).unwrap();
        db.create_subject("LF7").unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(db.list_subjects().unwrap().len(), 1);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rejects_newer_schema() {
    let dir = std::env::temp_dir().join(ids::new_id("lbtest"));
    let path = dir.join("learnbro.db");
    drop(Db::open(&path).unwrap());
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
    }
    assert!(Db::open(&path).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sqlite_vec_is_loaded() {
    let db = Db::open_in_memory().unwrap();
    let v = db.vec_version().unwrap();
    assert!(v.starts_with('v'), "unerwartete vec_version: {v}");
}

#[test]
fn foreign_keys_are_enforced() {
    let db = Db::open_in_memory().unwrap();
    db.upsert_source(&source()).unwrap();
    let err = db.upsert_item(&new_item("sub_gibtsnicht", "1", "x"));
    assert!(err.is_err());
}

// ---------- Sources & Subjects ----------

#[test]
fn source_roundtrip_and_token_guard() {
    let db = Db::open_in_memory().unwrap();
    db.upsert_source(&source()).unwrap();
    assert_eq!(db.get_source("src_moodle").unwrap(), Some(source()));

    let mut bad = source();
    bad.base_url = Some("https://moodle.example.org/?token=abc".into());
    assert!(db.upsert_source(&bad).is_err());
}

#[test]
fn subject_names_are_unique_and_trimmed() {
    let db = Db::open_in_memory().unwrap();
    db.create_subject("  LF7 ").unwrap();
    assert!(db.create_subject("LF7").is_err());
    assert!(db.create_subject("   ").is_err());
    assert!(db.subject_by_name("LF7").unwrap().is_some());
}

// ---------- Items ----------

#[test]
fn reimport_hits_same_item() {
    let f = fixture();
    let again =
        f.db.upsert_item(&new_item(&f.subject.id, "101", "LA1 neu.pdf"))
            .unwrap();
    assert_eq!(again.id, f.item.id);
    assert_eq!(again.title, "LA1 neu.pdf");
    assert_eq!(f.db.list_items(&f.subject.id).unwrap().len(), 1);
}

#[test]
fn upsert_keeps_status() {
    let f = fixture();
    f.db.set_item_status(&f.item.id, ItemStatus::Parsed, None)
        .unwrap();
    let again =
        f.db.upsert_item(&new_item(&f.subject.id, "101", "LA1.pdf"))
            .unwrap();
    assert_eq!(again.status, ItemStatus::Parsed);
}

#[test]
fn skipped_needs_reason() {
    let f = fixture();
    assert!(f
        .db
        .set_item_status(&f.item.id, ItemStatus::Skipped, None)
        .is_err());
    f.db.set_item_status(
        &f.item.id,
        ItemStatus::Skipped,
        Some("extension not allowed"),
    )
    .unwrap();
    let it = f.db.get_item(&f.item.id).unwrap().unwrap();
    assert_eq!(it.status, ItemStatus::Skipped);
    assert_eq!(it.skip_reason.as_deref(), Some("extension not allowed"));
}

#[test]
fn status_of_unknown_item_is_not_found() {
    let f = fixture();
    assert!(matches!(
        f.db.set_item_status("itm_nope", ItemStatus::Parsed, None),
        Err(crate::Error::NotFound(_))
    ));
}

// ---------- Chunks ----------

#[test]
fn chunks_are_ordered() {
    let f = fixture();
    let cs = f.db.list_chunks(&f.item.id).unwrap();
    assert_eq!(cs.len(), 2);
    assert_eq!(cs[0].ordinal, 0);
    assert_eq!(cs[1].page_from, Some(2));
}

#[test]
fn cannot_replace_chunks_while_referenced() {
    let mut f = fixture();
    let q = question(&f, vec![f.chunks[0].id.clone()]);
    f.db.insert_question(&q).unwrap();
    let item_id = f.item.id.clone();
    assert!(f.db.replace_chunks(&item_id, &[]).is_err());
    // Transaktion zurückgerollt: alte Chunks noch da
    assert_eq!(f.db.list_chunks(&item_id).unwrap().len(), 2);
}

// ---------- Invariante: keine Quelle, nichts gespeichert ----------

#[test]
fn question_without_source_is_rejected() {
    let mut f = fixture();
    let q = question(&f, vec![]);
    assert!(matches!(
        f.db.insert_question(&q),
        Err(crate::Error::MissingSource(_))
    ));
    assert!(f.db.get_question(&q.id).unwrap().is_none());
}

#[test]
fn question_with_unknown_chunk_is_rolled_back() {
    let mut f = fixture();
    let q = question(&f, vec!["chk_gibtsnicht".into()]);
    assert!(f.db.insert_question(&q).is_err());
    assert!(f.db.get_question(&q.id).unwrap().is_none());
}

#[test]
fn question_roundtrip() {
    let mut f = fixture();
    let mut srcs = vec![f.chunks[0].id.clone(), f.chunks[1].id.clone()];
    srcs.sort();
    let q = question(&f, srcs);
    f.db.insert_question(&q).unwrap();
    assert_eq!(f.db.get_question(&q.id).unwrap(), Some(q));
}

#[test]
fn card_without_source_is_rejected_and_roundtrip_works() {
    let mut f = fixture();
    let mut c = Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: "CPS?".into(),
        back: "Cyber-physisches System".into(),
        source_chunk_ids: vec![],
    };
    assert!(f.db.insert_card(&c).is_err());
    c.source_chunk_ids = vec![f.chunks[1].id.clone()];
    f.db.insert_card(&c).unwrap();
    assert_eq!(f.db.get_card(&c.id).unwrap(), Some(c));
}

#[test]
fn study_sheet_needs_source_per_section() {
    let mut f = fixture();
    let mut sheet = StudySheet {
        id: ids::new_id("sheet"),
        subject_id: f.subject.id.clone(),
        title: "LF7 Überblick".into(),
        generator_model: None,
        sections: vec![
            StudySheetSection {
                heading: "OPC UA".into(),
                body: "Standard für Maschinenkommunikation.".into(),
                source_chunk_ids: vec![f.chunks[0].id.clone()],
            },
            StudySheetSection {
                heading: "CPS".into(),
                body: "…".into(),
                source_chunk_ids: vec![],
            },
        ],
    };
    assert!(matches!(
        f.db.insert_study_sheet(&sheet),
        Err(crate::Error::MissingSource(_))
    ));
    assert!(f.db.get_study_sheet(&sheet.id).unwrap().is_none());

    sheet.sections[1].source_chunk_ids = vec![f.chunks[1].id.clone()];
    f.db.insert_study_sheet(&sheet).unwrap();
    assert_eq!(f.db.get_study_sheet(&sheet.id).unwrap(), Some(sheet));
}
