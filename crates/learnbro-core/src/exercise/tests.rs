//! Tests des Aufgaben-Generators mit Fake-Modell. Alle Daten SYNTHETISCH.

use std::cell::RefCell;

use super::*;
use crate::db::{NewChunk, NewItem};
use crate::llm::{ChatResponse, LlmProvider, Locality};
use crate::model::{ItemKind, Source as SourceRow, SourceType};

/// Gibt der Reihe nach feste Antworten zurück und merkt sich die Anfragen.
struct ScriptedLlm {
    replies: RefCell<Vec<String>>,
    locality: Locality,
    seen: RefCell<Vec<ChatRequest>>,
}

impl ScriptedLlm {
    fn new(replies: &[&str]) -> Self {
        Self {
            replies: RefCell::new(replies.iter().rev().map(|s| s.to_string()).collect()),
            locality: Locality::Local,
            seen: RefCell::new(Vec::new()),
        }
    }
}

impl LlmProvider for ScriptedLlm {
    fn name(&self) -> String {
        "Fake".into()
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

fn setup() -> (Db, Subject, String) {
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
    let chunks = [
        "MQTT nutzt einen Broker (Publish/Subscribe).",
        "Übertragungszeit t = Datenmenge / Datenrate.",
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

fn opts(critic: bool) -> Options<'static> {
    Options {
        count: 4,
        types: Vec::new(),
        difficulty: Difficulty::Medium,
        critic,
        focus: None,
    }
}

const MC_OK: &str = r#"{"type":"mc","prompt":"Wer verteilt bei MQTT die Nachrichten?",
  "choices":[{"text":"Broker","correct":true},{"text":"Client","correct":false},
             {"text":"Router","correct":false},{"text":"Switch","correct":false}],
  "solution":"Der Broker.","points":2,"calc_expression":"","calc_result":0,"sources":[1]}"#;

const CALC_OK: &str = r#"{"type":"calc","prompt":"800 MBit bei 100 MBit/s – wie lange?",
  "choices":[],"solution":"t = 800 / 100 = 8 s","points":4,
  "calc_expression":"800 / 100","calc_result":8,"sources":[2]}"#;

const CALC_WRONG: &str = r#"{"type":"calc","prompt":"600 MBit bei 50 MBit/s – wie lange?",
  "choices":[],"solution":"t = 600 / 50 = 10 s","points":4,
  "calc_expression":"600 / 50","calc_result":10,"sources":[2]}"#;

const NO_SOURCE: &str = r#"{"type":"free","prompt":"Erkläre TCP.","choices":[],
  "solution":"…","points":3,"calc_expression":"","calc_result":0,"sources":[7]}"#;

const MC_TWO_CORRECT: &str = r#"{"type":"mc","prompt":"Was stimmt?",
  "choices":[{"text":"A","correct":true},{"text":"B","correct":true},{"text":"C","correct":false}],
  "solution":"…","points":2,"calc_expression":"","calc_result":0,"sources":[1]}"#;

fn tasks(list: &[&str]) -> String {
    format!(r#"{{"title":"Netze","tasks":[{}]}}"#, list.join(","))
}

fn run(
    db: &mut Db,
    s: &Subject,
    m: &ScriptedLlm,
    scope: &Scope,
    o: &Options,
) -> Result<(Generated, Vec<Step>)> {
    let mut steps = Vec::new();
    let g = generate(db, s, Models::single(m), scope, o, &mut |st| steps.push(st))?;
    Ok((g, steps))
}

#[test]
fn clean_draft_is_saved_as_exercise_sheet() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[&tasks(&[MC_OK, CALC_OK])]);
    let (g, steps) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap();
    assert_eq!(steps, vec![Step::Draft]);
    assert!(g.problems.is_empty() && g.dropped.is_empty());
    assert_eq!(g.questions.len(), 2);

    let mc = &g.questions[0];
    assert_eq!(mc.question_type, QuestionType::MultipleChoice);
    assert_eq!(mc.choices.len(), 4);
    assert_eq!(mc.choices.iter().filter(|c| c.correct).count(), 1);
    assert_eq!(mc.source_chunk_ids, vec![g.sources[0].chunk.id.clone()]);
    assert_eq!(mc.difficulty, Some(Difficulty::Medium));

    let calc = &g.questions[1];
    assert_eq!(calc.status, ContentStatus::Ok);
    assert_eq!(
        calc.check_note.as_deref(),
        Some("Nachgerechnet: 800 / 100 = 8")
    );

    // gespeichert und wieder ladbar, Reihenfolge bleibt
    let exam = db.get_exam(&g.exam.id).unwrap().unwrap();
    assert_eq!(exam, g.exam);
    assert_eq!(db.get_question(&mc.id).unwrap().unwrap(), *mc);
    let list = db.list_exams(&s.id).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title, "Netze");
    assert_eq!(list[0].questions, 2);
    assert!(!list[0].stale);

    // Anfrage enthält Quellen, Schema und Einstellungen
    let req = &m.seen.borrow()[0];
    assert!(req.json_schema.is_some());
    let text = &req.messages[0].content;
    assert!(text.contains("[1] Netze.pdf, S. 1"));
    assert!(text.contains("Anzahl: 4 Aufgaben"));
    assert!(text.contains("mittel"));
}

#[test]
fn code_problems_trigger_revision_even_without_critic() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[
        &tasks(&[MC_OK, CALC_WRONG, NO_SOURCE]),
        &tasks(&[MC_OK, CALC_OK]),
    ]);
    let (g, steps) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Revise]);
    assert_eq!(g.problems.len(), 2, "{:?}", g.problems);
    assert!(g.problems[0].starts_with("Aufgabe 2: Nachgerechnet: 600 / 50 = 12"));
    assert!(g.problems[1].starts_with("Aufgabe 3: keine gültige Quellennummer"));
    // die Probleme stehen in der Überarbeitungs-Anfrage
    assert!(m.seen.borrow()[1].messages[0]
        .content
        .contains("600 / 50 = 12"));
    assert_eq!(g.questions.len(), 2);
    assert!(g.questions.iter().all(|q| q.status == ContentStatus::Ok));
}

#[test]
fn critic_problems_are_merged_and_revised() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[
        &tasks(&[MC_OK]),
        r#"{"ok":false,"problems":["Aufgabe 1: Router ist offensichtlich falsch"]}"#,
        &tasks(&[MC_OK, CALC_OK]),
    ]);
    let (g, steps) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(true),
    )
    .unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Critique, Step::Revise]);
    assert_eq!(
        g.problems,
        vec!["Aufgabe 1: Router ist offensichtlich falsch"]
    );
    assert_eq!(g.questions.len(), 2);
}

#[test]
fn critic_ok_and_clean_code_check_skip_revision() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[&tasks(&[MC_OK]), r#"{"ok":true,"problems":[]}"#]);
    let (_, steps) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(true),
    )
    .unwrap();
    assert_eq!(steps, vec![Step::Draft, Step::Critique]);
}

#[test]
fn still_wrong_after_revision_is_flagged_or_dropped() {
    let (mut db, s, item) = setup();
    let bad = tasks(&[CALC_WRONG, MC_TWO_CORRECT, NO_SOURCE, MC_OK]);
    let m = ScriptedLlm::new(&[&bad, &bad]);
    let (g, _) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap();
    assert_eq!(g.questions.len(), 2);
    let calc = &g.questions[0];
    assert_eq!(calc.status, ContentStatus::Flagged);
    assert_eq!(
        calc.check_note.as_deref(),
        Some("Nachgerechnet: 600 / 50 = 12, angegeben ist 10")
    );
    assert_eq!(g.dropped.len(), 2, "{:?}", g.dropped);
    assert!(g.dropped[0].starts_with("Aufgabe 2: Multiple Choice braucht genau eine"));
    assert!(g.dropped[1].starts_with("Aufgabe 3: keine gültige Quelle"));
}

#[test]
fn nothing_usable_saves_nothing() {
    let (mut db, s, item) = setup();
    let bad = tasks(&[NO_SOURCE]);
    let m = ScriptedLlm::new(&[&bad, &bad]);
    let err = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap_err();
    assert!(matches!(err, Error::Llm(_)), "{err:?}");
    assert!(db.list_exams(&s.id).unwrap().is_empty());
}

#[test]
fn disallowed_types_are_reported_and_dropped() {
    let (mut db, s, item) = setup();
    let o = Options {
        types: vec![QuestionType::Calc],
        ..opts(false)
    };
    let draft = tasks(&[MC_OK, CALC_OK]);
    let m = ScriptedLlm::new(&[&draft, &draft]);
    let (g, _) = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, &o).unwrap();
    assert_eq!(g.problems, vec!["Aufgabe 1: Typ mc ist nicht erlaubt"]);
    assert_eq!(g.questions.len(), 1);
    assert_eq!(g.questions[0].question_type, QuestionType::Calc);
    assert!(m.seen.borrow()[0].messages[0]
        .content
        .contains("Erlaubte Typen: calc"));
}

#[test]
fn count_is_limited() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[]);
    for count in [0, MAX_COUNT + 1] {
        let o = Options {
            count,
            ..opts(false)
        };
        let err = run(&mut db, &s, &m, &Scope::Item { item_id: &item }, &o).unwrap_err();
        assert!(matches!(err, Error::InvalidInput(_)), "{err:?}");
    }
}

#[test]
fn cloud_model_needs_permission() {
    let (mut db, s, item) = setup();
    let mut m = ScriptedLlm::new(&[&tasks(&[MC_OK])]);
    m.locality = Locality::Cloud;
    let err = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap_err();
    assert!(matches!(err, Error::CloudNotAllowed(_)), "{err:?}");
    assert!(m.seen.borrow().is_empty(), "nichts darf rausgehen");
}

#[test]
fn shuffle_keeps_all_choices() {
    let choices: Vec<Choice> = ["a", "b", "c", "d"]
        .iter()
        .enumerate()
        .map(|(i, t)| Choice {
            text: t.to_string(),
            correct: i == 0,
        })
        .collect();
    let mut positions = std::collections::HashSet::new();
    for i in 0..40 {
        let s = shuffled(&choices, &format!("q_{i}"));
        let mut texts: Vec<_> = s.iter().map(|c| c.text.clone()).collect();
        texts.sort();
        assert_eq!(texts, vec!["a", "b", "c", "d"]);
        positions.insert(s.iter().position(|c| c.correct).unwrap());
    }
    assert!(
        positions.len() > 1,
        "richtige Antwort steht nicht immer gleich"
    );
}

#[test]
fn markdown_hides_solutions_unless_asked() {
    let (mut db, s, item) = setup();
    let bad_calc = tasks(&[MC_OK, CALC_WRONG]);
    let m = ScriptedLlm::new(&[&bad_calc, &bad_calc]);
    let (g, _) = run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap();

    let md = to_markdown(&db, &g.exam, false).unwrap();
    assert!(md.starts_with("# Netze\n\n2 Aufgaben, 6 Punkte, Schwierigkeit: mittel\n"));
    assert!(md.contains("## Aufgabe 1 (Multiple Choice, 2 P.)"));
    assert!(md.contains("- A) "));
    assert!(!md.contains("# Lösungen"));
    assert!(!md.contains("Der Broker."));

    let md = to_markdown(&db, &g.exam, true).unwrap();
    assert!(md.contains("# Lösungen"));
    assert!(md.contains("Richtig: **"));
    assert!(md.contains("⚠ Achtung, Lösung prüfen – Nachgerechnet: 600 / 50 = 12"));
    assert!(md.contains("[^1]: Netze.pdf, S. 1\n"));
    assert!(md.contains("[^2]: Netze.pdf, S. 2\n"));
}

#[test]
fn replaced_material_marks_sheet_stale() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[&tasks(&[MC_OK])]);
    run(
        &mut db,
        &s,
        &m,
        &Scope::Item { item_id: &item },
        &opts(false),
    )
    .unwrap();
    db.replace_chunks(
        &item,
        &[NewChunk {
            text: "neu".into(),
            page_from: None,
            page_to: None,
        }],
    )
    .unwrap();
    assert!(db.list_exams(&s.id).unwrap()[0].stale);
}
