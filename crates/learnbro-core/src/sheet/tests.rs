//! Tests des Lernzettel-Generators mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatResponse, LlmProvider, Locality};
use crate::model::{ItemKind, Source as SourceRow, SourceType};

/// Gibt der Reihe nach feste Antworten zurück und merkt sich die Anfragen.
pub(super) struct ScriptedLlm {
    replies: RefCell<Vec<String>>,
    locality: Locality,
    pub(super) seen: RefCell<Vec<ChatRequest>>,
    name: &'static str,
}

impl ScriptedLlm {
    pub(super) fn new(replies: &[&str]) -> Self {
        Self {
            replies: RefCell::new(replies.iter().rev().map(|s| s.to_string()).collect()),
            locality: Locality::Local,
            seen: RefCell::new(Vec::new()),
            name: "Fake",
        }
    }
}

impl LlmProvider for ScriptedLlm {
    fn name(&self) -> String {
        self.name.into()
    }
    fn locality(&self) -> Locality {
        self.locality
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

pub(super) fn setup() -> (Db, Subject, String) {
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
            title: "Protokolle.pdf".into(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    let mut db = db;
    let chunks = [
        "OPC UA arbeitet nach dem Client-Server-Prinzip.",
        "MQTT nutzt einen Broker (Publish/Subscribe).",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| NewChunk {
        text: t.to_string(),
        page_from: Some(i as i64 + 1),
        page_to: Some(i as i64 + 1),
    })
    .collect::<Vec<_>>();
    db.replace_chunks(&item.id, &chunks).unwrap();
    (db, subject, item.id)
}

pub(super) const DRAFT: &str = r#"{"title":"Protokolle","sections":[
 {"heading":"Überblick","body":"OPC UA ist Client-Server.","sources":[1]},
 {"heading":"Erfunden","body":"Etwas ohne Quelle.","sources":[]},
 {"heading":"Falsche Nummer","body":"Quelle 9 gibt es nicht.","sources":[9]},
 {"heading":"Kernbegriffe","body":"- Broker: Vermittler bei MQTT","sources":[2,2,1]}
]}"#;

fn run(
    db: &mut Db,
    s: &Subject,
    m: &ScriptedLlm,
    scope: &Scope,
    critic: bool,
) -> Result<(Generated, Vec<Step>)> {
    let mut steps = Vec::new();
    let g = generate(
        db,
        s,
        Models::single(m),
        scope,
        None,
        Length::Normal,
        critic,
        &mut |st| steps.push(st),
    )?;
    Ok((g, steps))
}

#[test]
fn grounding_drops_sections_without_valid_source() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT]);
    let (g, steps) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap();
    assert_eq!(steps, vec![Step::Draft]);
    assert_eq!(g.dropped, vec!["Erfunden", "Falsche Nummer"]);
    assert_eq!(g.sheet.sections.len(), 2);
    // doppelte Nummern werden zusammengefasst, Reihenfolge bleibt
    let k = &g.sheet.sections[1];
    assert_eq!(
        k.source_chunk_ids,
        vec![g.sources[1].chunk.id.clone(), g.sources[0].chunk.id.clone()]
    );
    // gespeichert und wieder ladbar
    // (Quellen-Reihenfolge ist in der DB nicht festgelegt)
    let sorted = |mut sh: StudySheet| {
        for sec in &mut sh.sections {
            sec.source_chunk_ids.sort();
        }
        sh
    };
    let back = db.get_study_sheet(&g.sheet.id).unwrap().unwrap();
    assert_eq!(sorted(back), sorted(g.sheet.clone()));
    let list = db.list_study_sheets(&s.id).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].1, "Protokolle");
    // Quellen stehen nummeriert in der Anfrage, Schema wird mitgeschickt
    let req = &m.seen.borrow()[0];
    assert!(req.json_schema.is_some());
    assert!(req.messages[0].content.contains("[1] Protokolle.pdf, S. 1"));
    assert!(req.messages[0].content.contains("[2] Protokolle.pdf, S. 2"));
}

#[test]
fn critic_triggers_revision() {
    let (mut db, s, item) = setup();
    let revised = r#"{"title":"Protokolle v2","sections":[
      {"heading":"Überblick","body":"Überarbeitet.","sources":[1,2]}]}"#;
    let m = ScriptedLlm::new(&[
        DRAFT,
        r#"{"ok":false,"problems":["Abschnitt Erfunden ohne Quelle"]}"#,
        revised,
    ]);
    let (g, steps) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, true).unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Critique, Step::Revise]);
    assert_eq!(g.problems, vec!["Abschnitt Erfunden ohne Quelle"]);
    assert_eq!(g.sheet.title, "Protokolle v2");
    assert_eq!(g.sheet.sections.len(), 1);
    assert!(g.dropped.is_empty());
    let seen = m.seen.borrow();
    assert_eq!(seen.len(), 3);
    assert!(seen[2].messages[0]
        .content
        .contains("Abschnitt Erfunden ohne Quelle"));
}

#[test]
fn separate_critic_model_only_critiques() {
    let (mut db, s, item) = setup();
    let revised = r#"{"title":"Protokolle v2","sections":[
      {"heading":"Überblick","body":"Überarbeitet.","sources":[1]}]}"#;
    let main = ScriptedLlm::new(&[DRAFT, revised]);
    let mut critic = ScriptedLlm::new(&[r#"{"ok":false,"problems":["Synthetisches Problem"]}"#]);
    critic.name = "Kritiker";
    let models = Models::with_critic(&main, Some(&critic));
    assert_eq!(models.label(), "Fake, Kritik: Kritiker");
    let g = generate(
        &mut db,
        &s,
        models,
        &Scope::Item { item_id: &item },
        None,
        Length::Normal,
        true,
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(main.seen.borrow().len(), 2);
    assert_eq!(critic.seen.borrow().len(), 1);
    assert_eq!(
        g.sheet.generator_model.as_deref(),
        Some("Fake, Kritik: Kritiker")
    );

    // Kritik-KI in der Cloud braucht die Erlaubnis des Fachs, auch wenn der
    // Generator lokal ist.
    let main = ScriptedLlm::new(&[DRAFT]);
    let mut critic = ScriptedLlm::new(&[]);
    critic.locality = Locality::Cloud;
    let err = generate(
        &mut db,
        &s,
        Models::with_critic(&main, Some(&critic)),
        &Scope::Item { item_id: &item },
        None,
        Length::Normal,
        true,
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(err, Error::CloudNotAllowed(_)), "{err:?}");
    assert!(main.seen.borrow().is_empty());
}

#[test]
fn critic_ok_keeps_draft() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT, r#"{"ok":true,"problems":[]}"#]);
    let (g, steps) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, true).unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Critique]);
    assert_eq!(g.sheet.title, "Protokolle");
    assert!(g.problems.is_empty());
}

#[test]
fn nothing_grounded_saves_nothing() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[
        r#"{"title":"x","sections":[{"heading":"a","body":"b","sources":[0]}]}"#,
    ]);
    let err = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap_err();
    assert!(matches!(err, Error::MissingSource(_)), "{err:?}");
    assert!(db.list_study_sheets(&s.id).unwrap().is_empty());
}

#[test]
fn invalid_json_is_llm_error() {
    let (mut db, s, _) = setup();
    let m = ScriptedLlm::new(&["kein json"]);
    let err = run(&mut db, &s, &m, &Scope::Subject, false).unwrap_err();
    assert!(matches!(err, Error::Llm(_)), "{err:?}");
}

#[test]
fn cloud_model_needs_permission() {
    let (mut db, s, item) = setup();
    let mut m = ScriptedLlm::new(&[DRAFT]);
    m.locality = Locality::Cloud;
    let err = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap_err();
    assert!(matches!(err, Error::CloudNotAllowed(_)), "{err:?}");
    assert!(m.seen.borrow().is_empty(), "nichts darf rausgehen");
    db.set_cloud_ai(&s.id, true).unwrap();
    run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap();
}

#[test]
fn scope_errors() {
    let (mut db, s, _) = setup();
    let m = ScriptedLlm::new(&[]);
    let err = run(&mut db, &s, &m, &Scope::Item { item_id: "nope" }, false).unwrap_err();
    assert!(matches!(err, Error::NotFound(_)), "{err:?}");

    // Eintrag aus einem anderen Fach
    let other = db.create_subject("LF8").unwrap();
    let foreign = db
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
    let err = run(
        &mut db,
        &s,
        &m,
        &Scope::Item {
            item_id: &foreign.id,
        },
        false,
    )
    .unwrap_err();
    assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");

    // Fach ohne Material
    let err = run(&mut db, &other, &m, &Scope::Subject, false).unwrap_err();
    assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");
}

#[test]
fn too_much_material_for_whole_subject() {
    let (mut db, s, item) = setup();
    let big = "x".repeat(MAX_SOURCE_CHARS + 1);
    db.replace_chunks(
        &item,
        &[NewChunk {
            text: big,
            page_from: None,
            page_to: None,
        }],
    )
    .unwrap();
    let m = ScriptedLlm::new(&[]);
    let err = run(&mut db, &s, &m, &Scope::Subject, false).unwrap_err();
    assert!(err.to_string().contains("--topic"), "{err}");
}

#[test]
fn markdown_has_footnotes() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT]);
    let (g, _) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap();
    let md = to_markdown(&db, &g.sheet).unwrap();
    assert!(md.starts_with("# Protokolle\n"));
    assert!(md.contains("## Überblick\n\nOPC UA ist Client-Server.\n\nQuellen: [^1]"));
    assert!(md.contains("Quellen: [^2] [^1]"));
    assert!(md.contains("[^1]: Protokolle.pdf, S. 1\n"));
    assert!(md.contains("[^2]: Protokolle.pdf, S. 2\n"));
    assert!(md.contains("Erstellt mit Fake"));
}

#[test]
fn html_print_view_has_footnotes_and_escapes_everything() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT]);
    let (mut g, _) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap();
    g.sheet.title = "A <b>& B".into();
    g.sheet.sections[0].body =
        "Text mit **fett** und `<script>x</script>`.\n\n- eins\n- *zwei*\n\n1. a\n2. b".into();
    let html = html::to_html(&db, &g.sheet).unwrap();
    assert!(html.contains("<title>A &lt;b&gt;&amp; B</title>"));
    assert!(html.contains("@page{size:A4"));
    assert!(html.contains("<strong>fett</strong>"));
    assert!(html.contains("<code>&lt;script&gt;x&lt;/script&gt;</code>"));
    assert!(!html.contains("<script>"));
    assert!(html.contains("<ul>\n<li>eins</li>\n<li><em>zwei</em></li>\n</ul>"));
    assert!(html.contains("<ol>\n<li>a</li>\n<li>b</li>\n</ol>"));
    assert!(html.contains("<li id=\"fn1\">Protokolle.pdf, S. 1</li>"));
    assert!(html.contains("<sup><a href=\"#fn1\">1</a></sup>"));
}

#[test]
fn scope_items_collects_several_items_of_the_subject_only() {
    let (mut db, s, first) = setup();
    let second = db
        .upsert_item(&NewItem {
            subject_id: s.id.clone(),
            source_id: "src_s".into(),
            remote_id: "r2".into(),
            kind: ItemKind::File,
            title: "Zweites.pdf".into(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })
        .unwrap();
    db.replace_chunks(
        &second.id,
        &[NewChunk {
            text: "Ein dritter Textabschnitt.".into(),
            page_from: None,
            page_to: None,
        }],
    )
    .unwrap();
    let ids = vec![second.id.clone(), first.clone()];
    let src = collect_sources(&db, &s, &Scope::Items { item_ids: &ids }).unwrap();
    assert_eq!(src.len(), 3);
    assert_eq!(src[0].title, "Zweites.pdf");
    // Fremdes Fach wird abgelehnt.
    let other = db.create_subject("Anderes Fach").unwrap();
    let err = collect_sources(&db, &other, &Scope::Items { item_ids: &ids }).unwrap_err();
    assert!(err.to_string().contains("gehört nicht zu diesem Fach"));
    // Leere Auswahl: kein Material.
    assert!(collect_sources(&db, &s, &Scope::Items { item_ids: &[] }).is_err());
}

/// Neu erzeugen mit anderer KI (#142): derselbe Bereich aus den Quell-Chunks eines Lernzettels,
/// der alte Lernzettel bleibt, der neue trägt das Modell der anderen KI.
#[test]
fn chunks_scope_regenerates_from_the_sources_of_an_existing_sheet() {
    let (mut db, s, item) = setup();
    let first = ScriptedLlm::new(&[DRAFT]);
    let (g, _) = run(&mut db, &s, &first, &Scope::Item { item_id: &item }, false).unwrap();
    let mut ids: Vec<String> = Vec::new();
    for sec in &g.sheet.sections {
        for c in &sec.source_chunk_ids {
            if !ids.contains(c) {
                ids.push(c.clone());
            }
        }
    }
    let mut other = ScriptedLlm::new(&[DRAFT]);
    other.name = "Andere KI";
    let g2 = generate(
        &mut db,
        &s,
        Models::single(&other),
        &Scope::Chunks { chunk_ids: &ids },
        None,
        Length::Normal,
        false,
        &mut |_| {},
    )
    .unwrap();
    assert_ne!(g2.sheet.id, g.sheet.id);
    assert_eq!(g2.sheet.generator_model.as_deref(), Some("Andere KI"));
    assert_eq!(g.sheet.generator_model.as_deref(), Some("Fake"));
    // Beide Lernzettel sind gespeichert.
    assert_eq!(db.list_study_sheets(&s.id).unwrap().len(), 2);
    // Chunks eines fremden Fachs werden abgelehnt.
    let other_subject = db.create_subject("Anderes").unwrap();
    let err = generate(
        &mut db,
        &other_subject,
        Models::single(&other),
        &Scope::Chunks { chunk_ids: &ids },
        None,
        Length::Normal,
        false,
        &mut |_| {},
    );
    assert!(err.is_err());
}

/// Zweite Meinung (#137): eine andere KI prüft einen vorhandenen Lernzettel gegen seine Quellen,
/// meldet Probleme und ändert dabei nichts.
#[test]
fn review_reports_problems_without_changing_the_sheet() {
    let (mut db, s, item) = setup();
    let first = ScriptedLlm::new(&[DRAFT]);
    let (g, _) = run(&mut db, &s, &first, &Scope::Item { item_id: &item }, false).unwrap();
    let critic =
        ScriptedLlm::new(&[r#"{"ok":false,"problems":["Abschnitt „Überblick“ ist falsch."]}"#]);
    let problems = review(&db, &s, &critic, &g.sheet).unwrap();
    assert_eq!(problems, vec!["Abschnitt „Überblick“ ist falsch."]);
    // Die Quellen mit ihren Nummern gehen an die Prüfung.
    let seen = critic.seen.borrow();
    let text = &seen[0].messages[0].content;
    assert!(text.contains("OPC UA arbeitet nach dem Client-Server-Prinzip."));
    assert_eq!(db.list_study_sheets(&s.id).unwrap().len(), 1);
    let ok = ScriptedLlm::new(&[r#"{"ok":true,"problems":["ignoriert"]}"#]);
    assert!(review(&db, &s, &ok, &g.sheet).unwrap().is_empty());
}

/// Lernzettel im Artefakt-Stil (#160): Kopf mit Lesezeit, Inhalt zum Anspringen, nummerierte
/// Abschnitte mit Anker, mobil lesbar und druckbar.
#[test]
fn html_export_has_header_toc_numbered_sections_and_responsive_rules() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT]);
    let (g, _) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, false).unwrap();
    let html = html::to_html(&db, &g.sheet).unwrap();
    assert!(html.contains("<p class=\"eyebrow\">Lernzettel</p>"));
    assert!(html.contains("Min. Lesezeit"));
    assert!(html.contains("<nav class=\"toc\""));
    assert!(html.contains("<a href=\"#s1\">Überblick</a>"));
    assert!(html.contains("<section id=\"s1\">"));
    assert!(html.contains("<h2>1. Überblick"));
    assert!(html.contains("@media (max-width:560px)"));
    assert!(html.contains("@media print"));
}
