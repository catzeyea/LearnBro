//! Importer-Tests mit einer Fake-Quelle und einem Moodle-Mock-Server.
//! Alle Daten sind SYNTHETISCH.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use mockito::{Matcher, Server};

use super::*;
use crate::moodle::{parse_base_url, ClientOptions, MoodleClient};
use crate::parse::tests::{synthetic_docx, synthetic_pdf};
use crate::secret::Secret;

// ---------- Fake-Quelle ----------

pub(super) struct FakeSource {
    pub(super) listing: RefCell<Listing>,
    /// url → Inhalt
    files: RefCell<HashMap<String, Vec<u8>>>,
    fetched: RefCell<Vec<String>>,
}

impl FakeSource {
    pub(super) fn new() -> Self {
        Self {
            listing: RefCell::new(Listing::default()),
            files: RefCell::new(HashMap::new()),
            fetched: RefCell::new(Vec::new()),
        }
    }

    pub(super) fn add_file(&self, name: &str, modified: i64, bytes: Vec<u8>) {
        let url = format!("fake://{name}");
        self.listing
            .borrow_mut()
            .entries
            .push(RemoteEntry::File(RemoteFile {
                remote_id: format!("cm1:/{name}"),
                filename: name.into(),
                kind: ItemKind::File,
                section: Some("Abschnitt 1".into()),
                size: Some(bytes.len() as u64),
                modified: Some(modified),
                mime: None,
                url: url.clone(),
            }));
        self.files.borrow_mut().insert(url, bytes);
    }

    pub(super) fn set_file(&self, name: &str, modified: i64, bytes: Vec<u8>) {
        let url = format!("fake://{name}");
        for e in self.listing.borrow_mut().entries.iter_mut() {
            if let RemoteEntry::File(f) = e {
                if f.filename == name {
                    f.modified = Some(modified);
                    f.size = Some(bytes.len() as u64);
                }
            }
        }
        self.files.borrow_mut().insert(url, bytes);
    }

    pub(super) fn fetch_count(&self) -> usize {
        self.fetched.borrow().len()
    }
}

impl MaterialSource for FakeSource {
    fn source(&self) -> Source {
        Source {
            id: "src_fake".into(),
            source_type: crate::model::SourceType::Upload,
            base_url: None,
            name: "Fake".into(),
        }
    }

    fn list(&self) -> Result<Listing> {
        Ok(self.listing.borrow().clone())
    }

    fn fetch(&self, file: &RemoteFile, dest: &Path, max_bytes: u64) -> Result<Download> {
        self.fetched.borrow_mut().push(file.filename.clone());
        let bytes = self.files.borrow()[&file.url].clone();
        if bytes.len() as u64 > max_bytes {
            return Err(Error::TooLarge { limit: max_bytes });
        }
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(dest, &bytes)?;
        Ok(Download {
            bytes: bytes.len() as u64,
            sha256: sha256_hex(&bytes),
            content_type: Some("application/octet-stream".into()),
        })
    }
}

fn tmpdir() -> PathBuf {
    let d = std::env::temp_dir().join(ids::new_id("lbimp"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub(super) fn setup() -> (Db, Subject, PathBuf) {
    let db = Db::open_in_memory().unwrap();
    let subject = db.create_subject("LF7-SYNTH").unwrap();
    (db, subject, tmpdir())
}

fn outcome_of<'a>(r: &'a ImportReport, title: &str) -> &'a EntryReport {
    r.entries.iter().find(|e| e.title == title).unwrap()
}

fn item_by_title(db: &Db, subject: &Subject, title: &str) -> Item {
    db.list_items(&subject.id)
        .unwrap()
        .into_iter()
        .find(|i| i.title == title)
        .unwrap()
}

#[test]
fn first_import_downloads_filters_and_parses() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file(
        "Protokolle.pdf",
        100,
        synthetic_pdf(&["OPC UA Synthetik", "Seite zwei"]),
    );
    src.add_file(
        "Aufgabe.docx",
        100,
        synthetic_docx("<w:p><w:r><w:t>Synthetische Aufgabe zu MQTT</w:t></w:r></w:p>"),
    );
    src.add_file("Notizen.TXT", 100, b"Synthetische Notiz".to_vec());
    src.add_file("Setup.msi", 100, vec![0u8; 10]);
    src.add_file("Folien.pptx", 100, b"synthetisch".to_vec());
    src.add_file("Riesig.pdf", 100, vec![b'x'; 2048]);
    src.listing
        .borrow_mut()
        .entries
        .push(RemoteEntry::Text(RemoteText {
            remote_id: "assign7".into(),
            title: "Aufgabe 1".into(),
            section: None,
            kind: ItemKind::Assignment,
            html: "<p>Beschreiben Sie <b>synthetisch</b> das Protokoll.</p>".into(),
            modified: Some(5),
        }));

    let opts = ImportOptions {
        max_bytes: 1024,
        ..Default::default()
    };
    // PDF und DOCX sind klein genug, „Riesig.pdf“ nicht
    assert!(synthetic_pdf(&["OPC UA Synthetik", "Seite zwei"]).len() < 1024);
    let r = import(&mut db, &src, &subject, &dir, &opts).unwrap();

    // Übersprungenes wird gar nicht erst heruntergeladen
    let mut fetched = src.fetched.borrow().clone();
    fetched.sort();
    assert_eq!(
        fetched,
        [
            "Aufgabe.docx",
            "Folien.pptx",
            "Notizen.TXT",
            "Protokolle.pdf"
        ]
    );

    let pdf = outcome_of(&r, "Protokolle.pdf");
    assert_eq!(pdf.outcome, Outcome::New);
    assert!(pdf.chunks >= 1);
    let item = item_by_title(&db, &subject, "Protokolle.pdf");
    assert_eq!(item.status, ItemStatus::Parsed);
    let chunks = db.list_chunks(&item.id).unwrap();
    assert!(chunks[0].text.contains("OPC UA Synthetik"));
    assert_eq!(chunks[0].page_from, Some(1));
    assert_eq!(chunks.last().unwrap().page_to, Some(2));
    // Datei liegt unter files/<fach-id>/<sha256>.pdf
    let hash = item.content_hash.unwrap();
    assert!(dir.join(&subject.id).join(format!("{hash}.pdf")).is_file());
    // keine Reste vom Download
    assert_eq!(std::fs::read_dir(dir.join(".incoming")).unwrap().count(), 0);

    assert_eq!(outcome_of(&r, "Aufgabe.docx").outcome, Outcome::New);
    assert_eq!(
        item_by_title(&db, &subject, "Aufgabe.docx").status,
        ItemStatus::Parsed
    );
    assert_eq!(
        item_by_title(&db, &subject, "Notizen.TXT").status,
        ItemStatus::Parsed
    );

    let msi = item_by_title(&db, &subject, "Setup.msi");
    assert_eq!(msi.status, ItemStatus::Skipped);
    assert!(msi.skip_reason.unwrap().contains(".msi"));
    let big = item_by_title(&db, &subject, "Riesig.pdf");
    assert_eq!(big.status, ItemStatus::Skipped);
    assert!(big.skip_reason.unwrap().contains("zu groß"));

    let pptx = outcome_of(&r, "Folien.pptx");
    assert!(pptx.note.as_deref().unwrap().contains("kein Parser"));
    assert_eq!(
        item_by_title(&db, &subject, "Folien.pptx").status,
        ItemStatus::New
    );

    let a = item_by_title(&db, &subject, "Aufgabe 1");
    assert_eq!(a.kind, ItemKind::Assignment);
    assert_eq!(a.status, ItemStatus::Parsed);
    assert_eq!(
        db.list_chunks(&a.id).unwrap()[0].text,
        "Beschreiben Sie synthetisch das Protokoll."
    );
}

#[test]
fn second_run_downloads_nothing() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file("A.pdf", 100, synthetic_pdf(&["Synthetisch A"]));
    src.add_file("B.txt", 100, b"Synthetisch B".to_vec());
    let opts = ImportOptions::default();
    import(&mut db, &src, &subject, &dir, &opts).unwrap();
    assert_eq!(src.fetch_count(), 2);
    let chunk_ids_before: Vec<String> = db
        .list_chunks(&item_by_title(&db, &subject, "A.pdf").id)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();

    let r = import(&mut db, &src, &subject, &dir, &opts).unwrap();
    assert_eq!(src.fetch_count(), 2, "zweiter Lauf lädt nichts");
    assert!(r.entries.iter().all(|e| e.outcome == Outcome::Unchanged));
    assert!(r.entries.iter().all(|e| e.chunks > 0));
    // Chunks bleiben dieselben (wichtig für Quellenverweise)
    let chunk_ids_after: Vec<String> = db
        .list_chunks(&item_by_title(&db, &subject, "A.pdf").id)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(chunk_ids_before, chunk_ids_after);

    // --force lädt neu, erkennt aber gleichen Inhalt
    let forced = ImportOptions {
        force: true,
        ..Default::default()
    };
    let r = import(&mut db, &src, &subject, &dir, &forced).unwrap();
    assert_eq!(src.fetch_count(), 4);
    assert!(r.entries.iter().all(|e| e.outcome == Outcome::Unchanged));
}

#[test]
fn changed_file_is_detected_and_reparsed() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file("A.txt", 100, b"Alte synthetische Version".to_vec());
    import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();

    // Nur der Zeitstempel ändert sich → neu laden, Inhalt gleich
    src.set_file("A.txt", 200, b"Alte synthetische Version".to_vec());
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(src.fetch_count(), 2);
    assert_eq!(r.entries[0].outcome, Outcome::Unchanged);

    // Inhalt ändert sich
    src.set_file("A.txt", 300, b"Neue synthetische Version".to_vec());
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries[0].outcome, Outcome::Changed);
    let item = item_by_title(&db, &subject, "A.txt");
    assert_eq!(item.remote_modified, Some(300));
    assert_eq!(
        db.list_chunks(&item.id).unwrap()[0].text,
        "Neue synthetische Version"
    );
}

#[test]
fn broken_file_does_not_stop_the_rest() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file("Kaputt.pdf", 100, b"%PDF-1.4 synthetisch kaputt".to_vec());
    src.add_file("Leer.pdf", 100, synthetic_pdf(&[""]));
    src.add_file("Gut.txt", 100, b"Synthetisch gut".to_vec());
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();

    assert!(matches!(
        outcome_of(&r, "Kaputt.pdf").outcome,
        Outcome::Failed(_)
    ));
    let broken = item_by_title(&db, &subject, "Kaputt.pdf");
    assert_eq!(broken.status, ItemStatus::Error);
    assert!(broken.skip_reason.is_some());

    // PDF ohne Text (wie ein Scan)
    let empty = item_by_title(&db, &subject, "Leer.pdf");
    assert_eq!(empty.status, ItemStatus::Error);
    assert!(empty.skip_reason.unwrap().contains("kein Text"));

    assert_eq!(
        item_by_title(&db, &subject, "Gut.txt").status,
        ItemStatus::Parsed
    );

    // Beim nächsten Lauf wird der Fehler erneut versucht, ohne neu zu laden
    let before = src.fetch_count();
    import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(src.fetch_count(), before);
}

#[test]
fn unchanged_assignment_is_not_rewritten() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    let text = |html: &str| {
        RemoteEntry::Text(RemoteText {
            remote_id: "assign1".into(),
            title: "Aufgabe".into(),
            section: None,
            kind: ItemKind::Assignment,
            html: html.into(),
            modified: None,
        })
    };
    src.listing
        .borrow_mut()
        .entries
        .push(text("<p>Synthetisch</p>"));
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries[0].outcome, Outcome::New);
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries[0].outcome, Outcome::Unchanged);
    src.listing.borrow_mut().entries[0] = text("<p>Synthetisch geändert</p>");
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries[0].outcome, Outcome::Changed);
    // leerer Aufgabentext → übersprungen
    src.listing.borrow_mut().entries[0] = text("<p> </p>");
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert!(matches!(r.entries[0].outcome, Outcome::Skipped(_)));
}

// ---------- Moodle-Quelle gegen Mock-Server ----------

const TOKEN: &str = "SYNTH-token-import-0123456789";

fn rest_mock(server: &mut Server, function: &str, body: &str) -> mockito::Mock {
    server
        .mock("POST", "/webservice/rest/server.php")
        .match_body(Matcher::AllOf(vec![
            Matcher::UrlEncoded("wstoken".into(), TOKEN.into()),
            Matcher::UrlEncoded("wsfunction".into(), function.into()),
        ]))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(body)
        .create()
}

#[test]
fn moodle_course_import_end_to_end() {
    let mut server = Server::new();
    let base = server.url();
    let contents = serde_json::json!([
        {"id": 1, "name": "Protokolle", "modules": [
            {"id": 11, "name": "Skript", "modname": "resource", "contents": [
                {"type": "file", "filename": "Synth OPC-UA.pdf", "filepath": "/", "filesize": 900,
                 "fileurl": format!("{base}/webservice/pluginfile.php/1/mod_resource/content/1/Synth%20OPC-UA.pdf?forcedownload=1"),
                 "timemodified": 1700000000, "mimetype": "application/pdf"}]},
            {"id": 12, "name": "Tool", "modname": "resource", "contents": [
                {"type": "file", "filename": "tool.zip", "filepath": "/", "filesize": 12000000,
                 "fileurl": format!("{base}/webservice/pluginfile.php/1/mod_resource/content/1/tool.zip"),
                 "timemodified": 1700000000, "mimetype": "application/zip"}]},
            {"id": 13, "name": "Linksammlung", "modname": "url", "contents": []},
            {"id": 15, "name": "Synth-Doku", "modname": "url", "contents": [
                {"type": "url", "filename": "Synth-Doku", "filepath": null, "filesize": 0,
                 "fileurl": "https://example.org/synth-doku", "timemodified": 1700000001}]},
            {"id": 14, "name": "Abgabe 1", "modname": "assign", "contents": []},
            {"id": 16, "name": "Textfeld", "modname": "label",
             "description": "<div class=\"no-overflow\"><hr></div>"},
            {"id": 17, "name": "\nSynth Software", "modname": "label",
             "description": "<div class=\"no-overflow\"><hr>\n<strong>Synth Software</strong></div>"}
        ]},
        {"id": 2, "name": "Leer", "modules": []}
    ]);
    let assignments = serde_json::json!({"courses": [{"id": 4052, "assignments": [
        {"id": 77, "cmid": 14, "name": "Abgabe 1", "intro": "<p>Synthetische Aufgabe</p>", "timemodified": 1}
    ]}]});
    let m_contents = rest_mock(
        &mut server,
        "core_course_get_contents",
        &contents.to_string(),
    )
    .expect(2);
    let m_assign = rest_mock(
        &mut server,
        "mod_assign_get_assignments",
        &assignments.to_string(),
    )
    .expect(2);
    let pdf = synthetic_pdf(&["Synthetischer Moodle-Inhalt"]);
    let m_file = server
        .mock(
            "GET",
            "/webservice/pluginfile.php/1/mod_resource/content/1/Synth%20OPC-UA.pdf",
        )
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("token".into(), TOKEN.into()),
            Matcher::UrlEncoded("forcedownload".into(), "1".into()),
        ]))
        .with_status(200)
        .with_header("content-type", "application/pdf")
        .with_body(&pdf)
        .expect(1)
        .create();
    let m_zip = server
        .mock("GET", Matcher::Regex("tool.zip".into()))
        .expect(0)
        .create();

    let client = MoodleClient::new(
        parse_base_url(&base).unwrap(),
        Secret::new(TOKEN.into()),
        ClientOptions {
            request_delay: Duration::ZERO,
            timeout: Duration::from_secs(5),
            use_env_proxy: false,
        },
    );
    let (mut db, subject, dir) = setup();
    let src = MoodleSource::new(&client, 4052);
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();

    assert_eq!(outcome_of(&r, "Synth OPC-UA.pdf").outcome, Outcome::New);
    assert!(matches!(
        outcome_of(&r, "tool.zip").outcome,
        Outcome::Skipped(_)
    ));
    assert_eq!(outcome_of(&r, "Abgabe 1").kind, ItemKind::Assignment);
    assert_eq!(
        r.ignored,
        vec!["url: Linksammlung (keine Adresse)".to_string()]
    );
    // Label mit Text → Item text, Trennlinie ohne Text taucht nicht auf
    assert_eq!(outcome_of(&r, "Synth Software").kind, ItemKind::Text);
    assert_eq!(
        r.entries
            .iter()
            .filter(|e| e.kind == ItemKind::Text)
            .count(),
        1
    );
    // Link gespeichert, nie abgerufen (example.org ist kein Mock)
    assert_eq!(outcome_of(&r, "Synth-Doku").outcome, Outcome::New);
    let link = item_by_title(&db, &subject, "Synth-Doku");
    assert_eq!(link.kind, ItemKind::Link);
    assert_eq!(link.url.as_deref(), Some("https://example.org/synth-doku"));
    assert_eq!(link.section.as_deref(), Some("Protokolle"));
    assert_eq!(link.remote_modified, Some(1700000001));

    let item = item_by_title(&db, &subject, "Synth OPC-UA.pdf");
    assert_eq!(item.section.as_deref(), Some("Protokolle"));
    assert_eq!(item.remote_modified, Some(1700000000));
    assert!(db.list_chunks(&item.id).unwrap()[0]
        .text
        .contains("Synthetischer Moodle-Inhalt"));
    // Quelle ohne Token gespeichert
    let source = db.get_source(&item.source_id).unwrap().unwrap();
    assert!(!source.base_url.unwrap().contains(TOKEN));

    // Zweiter Lauf: kein Download
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    assert_eq!(
        outcome_of(&r, "Synth OPC-UA.pdf").outcome,
        Outcome::Unchanged
    );
    assert_eq!(outcome_of(&r, "Synth-Doku").outcome, Outcome::Unchanged);

    m_contents.assert();
    m_assign.assert();
    m_file.assert();
    m_zip.assert();
}

// ---------- stale beim erneuten Import ----------

#[test]
fn changed_file_marks_derived_stale() {
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file("Notiz.txt", 1, b"Erste synthetische Fassung".to_vec());
    import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    let item = item_by_title(&db, &subject, "Notiz.txt");
    let chunk = db.list_chunks(&item.id).unwrap()[0].id.clone();
    db.insert_card(&crate::model::Card {
        id: ids::new_id("crd"),
        subject_id: subject.id.clone(),
        front: "Frage (synthetisch)".into(),
        back: "Antwort".into(),
        source_chunk_ids: vec![chunk],
        generator_model: None,
    })
    .unwrap();

    src.set_file("Notiz.txt", 2, b"Zweite synthetische Fassung".to_vec());
    let r = import(&mut db, &src, &subject, &dir, &ImportOptions::default()).unwrap();
    let e = outcome_of(&r, "Notiz.txt");
    assert_eq!(e.outcome, Outcome::Changed);
    assert!(e
        .note
        .as_deref()
        .unwrap()
        .contains("1 Fragen/Karten/Lernzettel"));
    let item = item_by_title(&db, &subject, "Notiz.txt");
    assert_eq!(item.status, ItemStatus::Parsed);
    assert!(db.list_chunks(&item.id).unwrap()[0].text.contains("Zweite"));
}

// ---------- Lokale Dateien ----------

#[test]
fn local_folder_import_is_idempotent() {
    let (mut db, subject, files) = setup();
    let root = tmpdir().join("Teams-Export");
    std::fs::create_dir_all(root.join("Woche 2")).unwrap();
    std::fs::create_dir_all(root.join(".versteckt")).unwrap();
    std::fs::write(root.join("Mitschrift.txt"), "Synthetische Mitschrift").unwrap();
    std::fs::write(
        root.join("Woche 2").join("Folien.pdf"),
        synthetic_pdf(&["Synthetische Folie"]),
    )
    .unwrap();
    std::fs::write(root.join("Setup.msi"), [0u8; 4]).unwrap();
    std::fs::write(
        root.join(".versteckt").join("geheim.txt"),
        "nicht importieren",
    )
    .unwrap();
    std::fs::write(root.join(".DS_Store"), "x").unwrap();

    let src = LocalFileSource::new(&root, ItemKind::File).unwrap();
    let r = import(&mut db, &src, &subject, &files, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries.len(), 3);
    assert_eq!(outcome_of(&r, "Mitschrift.txt").outcome, Outcome::New);
    assert_eq!(outcome_of(&r, "Folien.pdf").outcome, Outcome::New);
    assert!(matches!(
        outcome_of(&r, "Setup.msi").outcome,
        Outcome::Skipped(_)
    ));
    let pdf = item_by_title(&db, &subject, "Folien.pdf");
    assert_eq!(pdf.section.as_deref(), Some("Woche 2"));
    assert_eq!(pdf.status, ItemStatus::Parsed);
    assert_eq!(
        item_by_title(&db, &subject, "Mitschrift.txt")
            .section
            .as_deref(),
        Some("Teams-Export")
    );
    let hash = pdf.content_hash.unwrap();
    assert!(files
        .join(&subject.id)
        .join(format!("{hash}.pdf"))
        .is_file());

    // Zweiter Lauf: alles gleich
    let r = import(&mut db, &src, &subject, &files, &ImportOptions::default()).unwrap();
    assert_eq!(r.count(|o| *o == Outcome::Unchanged), 2);
    assert_eq!(r.count(|o| *o == Outcome::New), 0);
}

#[test]
fn local_exam_file_and_size_limit() {
    let (mut db, subject, files) = setup();
    let root = tmpdir();
    let exam = root.join("IHK-AP1-synthetisch.txt");
    std::fs::write(&exam, "Aufgabe 1: Synthetische Prüfungsfrage").unwrap();
    let src = LocalFileSource::new(&exam, ItemKind::Exam).unwrap();
    let r = import(&mut db, &src, &subject, &files, &ImportOptions::default()).unwrap();
    assert_eq!(r.entries[0].kind, ItemKind::Exam);
    let item = item_by_title(&db, &subject, "IHK-AP1-synthetisch.txt");
    assert_eq!(item.kind, ItemKind::Exam);
    assert_eq!(item.section, None);
    assert_eq!(item.status, ItemStatus::Parsed);

    // Gleiche Datei nachträglich als normales Material: Art wird übernommen
    let as_file = LocalFileSource::new(&exam, ItemKind::File).unwrap();
    let r = import(
        &mut db,
        &as_file,
        &subject,
        &files,
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(r.entries[0].outcome, Outcome::Unchanged);
    let item = item_by_title(&db, &subject, "IHK-AP1-synthetisch.txt");
    assert_eq!(item.kind, ItemKind::File);

    // Datei wächst über das Limit: Fehler, Rest bleibt heil
    std::fs::write(&exam, vec![b'x'; 4096]).unwrap();
    let opts = ImportOptions {
        max_bytes: 1024,
        force: true,
        ..Default::default()
    };
    let r = import(&mut db, &src, &subject, &files, &opts).unwrap();
    assert!(matches!(r.entries[0].outcome, Outcome::Skipped(_)));
}

#[test]
fn local_source_rejects_missing_path_and_wrong_kind() {
    assert!(LocalFileSource::new(Path::new("/gibt/es/nicht/synth"), ItemKind::File).is_err());
    assert!(LocalFileSource::new(&tmpdir(), ItemKind::Link).is_err());
}

#[test]
fn local_fetch_enforces_limit_without_size_hint() {
    let root = tmpdir();
    let f = root.join("gross.txt");
    std::fs::write(&f, vec![b'x'; 2000]).unwrap();
    let src = LocalFileSource::new(&f, ItemKind::File).unwrap();
    let mut entry = match src.list().unwrap().entries.remove(0) {
        RemoteEntry::File(f) => f,
        _ => unreachable!(),
    };
    entry.size = None;
    let dest = root.join("out").join("x.part");
    assert!(matches!(
        src.fetch(&entry, &dest, 1000),
        Err(Error::TooLarge { .. })
    ));
    assert!(!dest.exists());
    // Pfade außerhalb der Quelle werden abgelehnt
    entry.url = "/etc/hostname".into();
    assert!(src.fetch(&entry, &dest, 1000).is_err());
}

// ---------- Moodle: Ordner, Seiten, Bücher (#7), synthetische Antworten ----------

#[test]
fn moodle_folder_page_and_book_become_items() {
    let mut server = Server::new();
    let base = server.url();
    let chapter =
        |id: u32| format!("{base}/webservice/pluginfile.php/1/mod_book/chapter/{id}/index.html");
    let toc = serde_json::json!([
        {"title": "Synth Einleitung", "href": "101/index.html", "level": 0, "subitems": [
            {"title": "Synth Detail", "href": "102/index.html", "level": 1}]}
    ])
    .to_string();
    let contents = serde_json::json!([
        {"id": 1, "name": "Stoff", "modules": [
            {"id": 21, "name": "Synth-Ordner", "modname": "folder", "contents": [
                {"type": "file", "filename": "a.txt", "filepath": "/sub/", "filesize": 5,
                 "fileurl": format!("{base}/webservice/pluginfile.php/1/mod_folder/content/0/sub/a.txt"),
                 "timemodified": 5, "mimetype": "text/plain"}]},
            {"id": 22, "name": "Synth-Seite", "modname": "page", "contents": []},
            {"id": 23, "name": "Synth-Buch", "modname": "book", "contents": [
                {"type": "content", "filename": "structure", "content": toc},
                {"type": "file", "filename": "index.html", "filepath": "/101/",
                 "fileurl": chapter(101), "timemodified": 7},
                {"type": "file", "filename": "index.html", "filepath": "/102/",
                 "fileurl": chapter(102), "timemodified": 8}]}
        ]}
    ]);
    let pages = serde_json::json!({"pages": [
        {"id": 5, "coursemodule": 22, "name": "Synth-Seite",
         "content": "<p>Seiteninhalt synthetisch</p>", "timemodified": 9},
        {"id": 6, "coursemodule": 999, "name": "Fremde Seite", "content": "<p>x</p>"}]});
    rest_mock(
        &mut server,
        "core_course_get_contents",
        &contents.to_string(),
    );
    let m_pages = rest_mock(
        &mut server,
        "mod_page_get_pages_by_courses",
        &pages.to_string(),
    );
    let m_ch1 = server
        .mock(
            "GET",
            "/webservice/pluginfile.php/1/mod_book/chapter/101/index.html",
        )
        .match_query(Matcher::UrlEncoded("token".into(), TOKEN.into()))
        .with_status(200)
        .with_header("content-type", "text/html")
        .with_body("<html><body><h1>Kapitel eins</h1><p>Buchtext synthetisch</p></body></html>")
        .create();
    let _m_ch2 = server
        .mock(
            "GET",
            "/webservice/pluginfile.php/1/mod_book/chapter/102/index.html",
        )
        .match_query(Matcher::Any)
        .with_status(404)
        .with_body("nope")
        .create();

    let client = MoodleClient::new(
        parse_base_url(&base).unwrap(),
        Secret::new(TOKEN.into()),
        ClientOptions {
            request_delay: Duration::ZERO,
            timeout: Duration::from_secs(5),
            use_env_proxy: false,
        },
    );
    let src = MoodleSource::new(&client, 4052);
    let listing = src.list().unwrap();
    let texts: Vec<_> = listing
        .entries
        .iter()
        .filter_map(|e| match e {
            RemoteEntry::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 2, "{:?}", listing.ignored);
    let page = texts.iter().find(|t| t.title == "Synth-Seite").unwrap();
    assert_eq!(page.remote_id, "page5");
    assert!(page.html.contains("Seiteninhalt"));
    assert_eq!(page.modified, Some(9));
    let ch = texts
        .iter()
        .find(|t| t.title == "Synth-Buch: Synth Einleitung")
        .unwrap();
    assert_eq!(ch.remote_id, "cm23:chapter101");
    assert!(ch.html.contains("Buchtext"));
    // Ordner-Datei kommt wie bisher als Datei
    assert!(listing.entries.iter().any(|e| matches!(
        e, RemoteEntry::File(f) if f.filename == "a.txt" && f.remote_id == "cm21:/sub/a.txt")));
    // Kaputtes Kapitel stoppt nichts, steht aber im Bericht
    assert_eq!(listing.ignored.len(), 1);
    assert!(listing.ignored[0].contains("Synth Detail"));
    m_pages.assert();
    m_ch1.assert();
}
