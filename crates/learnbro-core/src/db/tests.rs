//! Tests der Datenbank-Schicht (In-Memory, synthetische Daten).

use super::*;
use crate::ids;
use crate::model::*;

pub(super) struct Fixture {
    pub(super) db: Db,
    pub(super) subject: Subject,
    pub(super) item: Item,
    pub(super) chunks: Vec<Chunk>,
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
        url: None,
    }
}

pub(super) fn fixture() -> Fixture {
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
        .unwrap()
        .0;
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
        difficulty: None,
        choices: Vec::new(),
        check_note: None,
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

fn stale_flag(db: &Db, table: &str, id: &str) -> i64 {
    db.conn
        .query_row(
            &format!("SELECT stale FROM {table} WHERE id = ?1"),
            [id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn replace_chunks_marks_derived_stale_and_keeps_sources() {
    let mut f = fixture();
    let q = question(&f, vec![f.chunks[0].id.clone()]);
    f.db.insert_question(&q).unwrap();
    let item_id = f.item.id.clone();
    let new = [NewChunk {
        text: "Neue Fassung (synthetisch).".into(),
        page_from: Some(1),
        page_to: Some(1),
    }];
    let (chunks, stale) = f.db.replace_chunks(&item_id, &new).unwrap();
    assert_eq!(stale, 1);
    assert_eq!(stale_flag(&f.db, "questions", &q.id), 1);
    // Nur die neuen Chunks gelten als aktuell, Ordnungszahlen wieder ab 0.
    let current = f.db.list_chunks(&item_id).unwrap();
    assert_eq!(current, chunks);
    assert_eq!(current[0].ordinal, 0);
    // Die zitierte alte Quelle bleibt erhalten, die nicht zitierte ist weg.
    let kept: Vec<(String, i64)> = {
        let mut st =
            f.db.conn
                .prepare("SELECT id, superseded FROM chunks WHERE item_id = ?1 ORDER BY superseded")
                .unwrap();
        st.query_map([&item_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1], (f.chunks[0].id.clone(), 1));
    assert_eq!(
        f.db.get_question(&q.id).unwrap().unwrap().source_chunk_ids,
        vec![f.chunks[0].id.clone()]
    );

    // Zweites Ersetzen: Frage ist schon stale, superseded-Chunk bleibt.
    let (_, stale) = f.db.replace_chunks(&item_id, &new).unwrap();
    assert_eq!(stale, 0);
    assert_eq!(f.db.list_chunks(&item_id).unwrap().len(), 1);
}

#[test]
fn replace_chunks_marks_cards_and_sheets_stale() {
    let mut f = fixture();
    let card = Card {
        id: ids::new_id("crd"),
        subject_id: f.subject.id.clone(),
        front: "Was ist OPC UA?".into(),
        back: "Ein Kommunikationsstandard.".into(),
        source_chunk_ids: vec![f.chunks[0].id.clone()],
        generator_model: None,
    };
    f.db.insert_card(&card).unwrap();
    let sheet = StudySheet {
        id: ids::new_id("sht"),
        subject_id: f.subject.id.clone(),
        title: "Lernzettel (synthetisch)".into(),
        generator_model: None,
        sections: vec![StudySheetSection {
            heading: "CPS".into(),
            body: "Physik + Software".into(),
            source_chunk_ids: vec![f.chunks[1].id.clone()],
        }],
    };
    f.db.insert_study_sheet(&sheet).unwrap();
    let item_id = f.item.id.clone();
    let (_, stale) = f.db.replace_chunks(&item_id, &[]).unwrap();
    assert_eq!(stale, 2);
    assert_eq!(stale_flag(&f.db, "cards", &card.id), 1);
    assert_eq!(stale_flag(&f.db, "study_sheets", &sheet.id), 1);
    assert!(f.db.list_chunks(&item_id).unwrap().is_empty());
}

#[test]
fn migration_0002_keeps_chunks_and_references() {
    // Datenbank auf Stand 0001 mit einer Frage, die auf einen Chunk zeigt.
    let dir = std::env::temp_dir().join(ids::new_id("lbtest"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("learnbro.db");
    {
        let c = rusqlite::Connection::open(&path).unwrap();
        c.pragma_update(None, "foreign_keys", "ON").unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        c.execute_batch(
            "INSERT INTO sources (id, type, name) VALUES ('src_s', 'upload', 'synthetisch');
             INSERT INTO subjects (id, name) VALUES ('sub_s', 'LF7');
             INSERT INTO items (id, subject_id, source_id, remote_id, kind, title, created_at, updated_at)
                 VALUES ('itm_s', 'sub_s', 'src_s', 'r1', 'file', 'a.pdf', 0, 0);
             INSERT INTO chunks (id, item_id, ordinal, text) VALUES ('chk_s', 'itm_s', 0, 'Text');
             INSERT INTO questions (id, subject_id, type, prompt, solution, origin, created_at)
                 VALUES ('qst_s', 'sub_s', 'free', 'F?', 'A', 'generated', 0);
             INSERT INTO question_sources (question_id, chunk_id) VALUES ('qst_s', 'chk_s');",
        )
        .unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let chunks = db.list_chunks("itm_s").unwrap();
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].id, "chk_s");
    assert_eq!(db.get_item("itm_s").unwrap().unwrap().url, None);
    // Fremdschlüssel sind wieder aktiv und zeigen auf die neue Tabelle.
    assert!(db.conn.execute("DELETE FROM chunks", []).is_err());
    let fk: i64 = db
        .conn
        .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk, 1);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn link_url_roundtrip() {
    let f = fixture();
    let mut n = new_item(&f.subject.id, "cm9", "Doku-Link");
    n.kind = ItemKind::Link;
    n.url = Some("https://example.org/doku".into());
    let item = f.db.upsert_item(&n).unwrap();
    assert_eq!(item.url.as_deref(), Some("https://example.org/doku"));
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
        generator_model: None,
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

#[test]
fn review_card_updates_state_and_logs_every_answer() {
    use crate::scheduler::{Rating, Sm2, DAY};
    let mut f = fixture();
    let c = Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: "Was ist OPC UA?".into(),
        back: "Ein Kommunikationsstandard.".into(),
        source_chunk_ids: vec![f.chunks[0].id.clone()],
        generator_model: None,
    };
    f.db.insert_card(&c).unwrap();
    // Neue Karte ist fällig.
    assert_eq!(
        f.db.due_card_ids(&f.subject.id, 1000, 10).unwrap(),
        vec![c.id.clone()]
    );

    let st =
        f.db.review_card(&Sm2, &c.id, Rating::Good, Some("Standard"), 1000)
            .unwrap();
    assert_eq!(st.due, 1000 + DAY);
    assert!(f
        .db
        .due_card_ids(&f.subject.id, 1000, 10)
        .unwrap()
        .is_empty());
    assert_eq!(
        f.db.due_card_ids(&f.subject.id, 1000 + DAY, 10)
            .unwrap()
            .len(),
        1
    );

    f.db.review_card(&Sm2, &c.id, Rating::Again, None, 2000)
        .unwrap();
    assert_eq!(f.db.review_log_count(&c.id).unwrap(), 2);
    let (algo, st) = f.db.get_review_state(&c.id).unwrap().unwrap();
    assert_eq!(algo, "sm2");
    assert_eq!(st.last_review, Some(2000));
    assert!(f
        .db
        .review_card(&Sm2, "card_fehlt", Rating::Good, None, 1)
        .is_err());
}

#[test]
fn only_unreviewed_cards_can_be_deleted_and_sheets_go_with_sections() {
    use crate::scheduler::{Rating, Sm2};
    let mut f = fixture();
    let mk = |front: &str, chunk: &str| Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: front.into(),
        back: "…".into(),
        source_chunk_ids: vec![chunk.into()],
        generator_model: None,
    };
    let fresh = mk("Neu?", &f.chunks[0].id);
    let learned = mk("Gelernt?", &f.chunks[1].id);
    f.db.insert_card(&fresh).unwrap();
    f.db.insert_card(&learned).unwrap();
    f.db.review_card(&Sm2, &learned.id, Rating::Good, None, 1000)
        .unwrap();
    let n = f
        .db
        .delete_unreviewed_cards(&[fresh.id.clone(), learned.id.clone(), "gibt-es-nicht".into()])
        .unwrap();
    assert_eq!(n, 1);
    assert!(f.db.get_card(&fresh.id).unwrap().is_none());
    assert!(f.db.get_card(&learned.id).unwrap().is_some());

    let sheet = StudySheet {
        id: ids::new_id("sheet"),
        subject_id: f.subject.id.clone(),
        title: "Weg damit".into(),
        generator_model: None,
        sections: vec![StudySheetSection {
            heading: "A".into(),
            body: "b".into(),
            source_chunk_ids: vec![f.chunks[0].id.clone()],
        }],
    };
    f.db.insert_study_sheet(&sheet).unwrap();
    assert!(f.db.delete_study_sheet(&sheet.id).unwrap());
    assert!(f.db.get_study_sheet(&sheet.id).unwrap().is_none());
    assert!(!f.db.delete_study_sheet(&sheet.id).unwrap());
}

#[test]
fn subjects_can_be_renamed_and_empty_ones_deleted() {
    // SYNTHETISCHE Daten.
    let db = Db::open_in_memory().unwrap();
    let a = db.create_subject("Mathe").unwrap();
    let b = db.create_subject("Deutsch").unwrap();
    db.rename_subject(&a.id, " Analysis ").unwrap();
    assert_eq!(db.subject_by_name("Analysis").unwrap().unwrap().id, a.id);
    assert!(db.rename_subject(&a.id, "Deutsch").is_err());
    assert!(db.rename_subject(&a.id, "  ").is_err());
    assert!(db.rename_subject("nope", "X").is_err());
    db.delete_subject(&b.id).unwrap();
    assert_eq!(db.list_subjects().unwrap().len(), 1);
    assert!(db.delete_subject(&b.id).is_err());
}
