//! Gegenprüfung eines Übungsblatts durch eine zweite KI (#175).
//!
//! Die zweite KI sieht je Aufgabe nur Frage, Antwortmöglichkeiten und die Quellen, **nicht** die
//! Musterlösung, und löst sie selbst. Multiple Choice wird im Code verglichen (gewählter Buchstabe
//! gegen die richtige Antwort). Bei Freitext und Rechenaufgaben vergleicht die zweite KI in einem
//! zweiten Schritt ihre Antwort mit der Musterlösung. Es wird nichts verändert, das Ergebnis ist
//! nur eine Einschätzung (ein Modell kann sich auch irren).

use serde_json::{json, Value};

use crate::db::Db;
use crate::error::{Error, Result};
use crate::llm::{ChatMessage, ChatRequest, LlmProvider};
use crate::model::{Question, QuestionType};

/// Ergebnis für eine Aufgabe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Die zweite KI kommt zum selben Ergebnis.
    Match,
    /// Die zweite KI kommt zu einem anderen Ergebnis.
    Differs,
    /// Nicht entscheidbar (unklare Antwort, kein Vergleich möglich).
    Unclear,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Match => "match",
            Verdict::Differs => "differs",
            Verdict::Unclear => "unclear",
        }
    }
}

/// Gegenprüfung einer Aufgabe.
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionCheck {
    pub question_id: String,
    pub prompt: String,
    pub verdict: Verdict,
    /// Antwort der zweiten KI (bei Multiple Choice der Text der gewählten Antwort).
    pub other_answer: String,
    /// Musterlösung der ersten KI.
    pub reference: String,
    pub note: String,
}

fn letter(i: usize) -> char {
    (b'A' + (i.min(25) as u8)) as char
}

fn question_text(q: &Question) -> String {
    let mut s = q.prompt.clone();
    for (i, c) in q.choices.iter().enumerate() {
        s.push_str(&format!("\n{}) {}", letter(i), c.text));
    }
    s
}

fn sources_text(db: &Db, q: &Question) -> Result<String> {
    let mut out = String::new();
    for (n, id) in q.source_chunk_ids.iter().enumerate() {
        if let Some((c, title)) = db.chunk_with_title(id)? {
            out.push_str(&format!("[{}] {}\n{}\n\n", n + 1, title, c.text));
        }
    }
    Ok(out)
}

/// Erster Buchstabe A–Z der Antwort als Index.
fn parse_letter(answer: &str) -> Option<usize> {
    let c = answer
        .trim()
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .chars()
        .next()?
        .to_ascii_uppercase();
    c.is_ascii_uppercase().then(|| (c as u8 - b'A') as usize)
}

fn ask(model: &dyn LlmProvider, system: &str, user: String, schema: &Value) -> Result<Value> {
    model.chat_json(
        &ChatRequest {
            system: Some(system.into()),
            messages: vec![ChatMessage::user(user)],
            json_schema: None,
        },
        schema,
    )
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Prüft jede Aufgabe des Übungsblatts mit `checker`.
pub fn crosscheck_exam(
    db: &Db,
    checker: &dyn LlmProvider,
    exam_id: &str,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<Vec<QuestionCheck>> {
    let exam = db
        .get_exam(exam_id)?
        .ok_or_else(|| Error::NotFound("Prüfung".into()))?;
    let total = exam.question_ids.len();
    let mut out = Vec::with_capacity(total);
    for (i, id) in exam.question_ids.iter().enumerate() {
        on_progress(i, total);
        let q = db
            .get_question(id)?
            .ok_or_else(|| Error::NotFound("Aufgabe".into()))?;
        out.push(check_question(db, checker, &q)?);
    }
    on_progress(total, total);
    Ok(out)
}

fn check_question(db: &Db, checker: &dyn LlmProvider, q: &Question) -> Result<QuestionCheck> {
    let sources = sources_text(db, q)?;
    let solve_schema = json!({
        "type": "object",
        "properties": { "answer": {"type": "string"} },
        "required": ["answer"],
        "additionalProperties": false
    });
    let is_mc = q.question_type == QuestionType::MultipleChoice && !q.choices.is_empty();
    let hint = if is_mc {
        "Antworte nur mit dem Buchstaben der richtigen Antwort."
    } else {
        "Antworte knapp, bei Rechenaufgaben mit dem Ergebnis."
    };
    let solved = ask(
        checker,
        "Du löst eine Prüfungsaufgabe selbstständig mit Hilfe der Quellen. Du kennst keine Musterlösung.",
        format!(
            "Aufgabe:\n{}\n\nQuellen:\n{}\n{hint}",
            question_text(q),
            sources
        ),
        &solve_schema,
    )?;
    let answer = str_field(&solved, "answer");
    if is_mc {
        let picked = parse_letter(&answer);
        let correct = q.choices.iter().position(|c| c.correct);
        let (verdict, other, note) = match (picked, correct) {
            (Some(p), Some(c)) if p == c => (
                Verdict::Match,
                q.choices[p].text.clone(),
                "Beide wählen dieselbe Antwort.".to_string(),
            ),
            (Some(p), Some(c)) if p < q.choices.len() => (
                Verdict::Differs,
                q.choices[p].text.clone(),
                format!(
                    "Die zweite KI wählt {}), die Musterlösung ist {}).",
                    letter(p),
                    letter(c)
                ),
            ),
            _ => (
                Verdict::Unclear,
                answer.clone(),
                "Die Antwort der zweiten KI ließ sich keiner Antwort zuordnen.".to_string(),
            ),
        };
        return Ok(QuestionCheck {
            question_id: q.id.clone(),
            prompt: q.prompt.clone(),
            verdict,
            other_answer: other,
            reference: q.solution.clone(),
            note,
        });
    }
    let judge_schema = json!({
        "type": "object",
        "properties": {
            "verdict": {"type": "string", "enum": ["match", "differs", "unclear"]},
            "note": {"type": "string"}
        },
        "required": ["verdict", "note"],
        "additionalProperties": false
    });
    let judged = ask(
        checker,
        "Du vergleichst eine eigene Antwort mit einer Musterlösung. match = inhaltlich gleich \
         (Formulierung egal, Zahlenergebnis muss stimmen), differs = widersprüchlich oder \
         anderes Ergebnis, unclear = nicht entscheidbar. Die Notiz nennt in einem Satz den Unterschied.",
        format!(
            "Aufgabe:\n{}\n\nMusterlösung:\n{}\n\nEigene Antwort:\n{}",
            q.prompt, q.solution, answer
        ),
        &judge_schema,
    )?;
    let verdict = match str_field(&judged, "verdict").as_str() {
        "match" => Verdict::Match,
        "differs" => Verdict::Differs,
        _ => Verdict::Unclear,
    };
    Ok(QuestionCheck {
        question_id: q.id.clone(),
        prompt: q.prompt.clone(),
        verdict,
        other_answer: answer,
        reference: q.solution.clone(),
        note: str_field(&judged, "note"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{NewChunk, NewItem};
    use crate::exercise::{self, Options};
    use crate::llm::{ChatResponse, Locality, Models};
    use crate::model::{Difficulty, ItemKind, Source as SourceRow, SourceType};
    use crate::sheet::Scope;

    /// Fake-Modell (SYNTHETISCH): erzeugt beim Entwurf zwei Aufgaben, löst danach selbst.
    struct Fake {
        /// Welche Antwort die „zweite KI“ bei Multiple Choice wählt (Textstück der Antwort).
        pick: &'static str,
        judge: &'static str,
    }

    const TASKS: &str = r#"{"title":"Netze","tasks":[
     {"type":"mc","prompt":"Wer verteilt bei MQTT die Nachrichten?",
      "choices":[{"text":"Broker","correct":true},{"text":"Client","correct":false},
                 {"text":"Router","correct":false},{"text":"Switch","correct":false}],
      "solution":"Der Broker.","points":2,"calc_expression":"","calc_result":0,"sources":[1]},
     {"type":"free","prompt":"Erkläre TCP.","choices":[],"solution":"Verbindungsorientiert.",
      "points":4,"calc_expression":"","calc_result":0,"sources":[1]}]}"#;

    impl LlmProvider for Fake {
        fn name(&self) -> String {
            "Fake".into()
        }
        fn locality(&self) -> Locality {
            Locality::Local
        }
        fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
            let user = &req.messages[0].content;
            let text = if user.contains("Erstelle die Aufgaben") {
                TASKS.to_string()
            } else if user.contains("Musterlösung:") {
                format!(r#"{{"verdict":"{}","note":"Fake-Notiz"}}"#, self.judge)
            } else if user.contains("Wer verteilt") {
                let l = user
                    .lines()
                    .find(|l| l.contains(self.pick))
                    .and_then(|l| l.chars().next())
                    .unwrap();
                format!(r#"{{"answer":"{l}"}}"#)
            } else {
                r#"{"answer":"Sie baut eine Verbindung auf."}"#.to_string()
            };
            Ok(ChatResponse {
                text,
                model: "fake".into(),
                truncated: false,
                usage: None,
            })
        }
    }

    fn exam(db: &mut Db) -> String {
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
        db.replace_chunks(
            &item.id,
            &[NewChunk {
                text: "MQTT nutzt einen Broker. TCP baut eine Verbindung auf.".into(),
                page_from: None,
                page_to: None,
            }],
        )
        .unwrap();
        let m = Fake {
            pick: "",
            judge: "",
        };
        let o = Options {
            count: 2,
            types: vec![],
            difficulty: Difficulty::Medium,
            critic: false,
            focus: None,
        };
        let g = exercise::generate(
            db,
            &subject,
            Models::single(&m),
            &Scope::Item { item_id: &item.id },
            &o,
            &mut |_| {},
        )
        .unwrap();
        g.exam.id
    }

    #[test]
    fn same_answers_match_and_wrong_pick_differs() {
        let mut db = Db::open_in_memory().unwrap();
        let id = exam(&mut db);
        let ok = crosscheck_exam(
            &db,
            &Fake {
                pick: "Broker",
                judge: "match",
            },
            &id,
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(ok.len(), 2);
        assert!(ok.iter().all(|c| c.verdict == Verdict::Match), "{ok:?}");
        assert_eq!(ok[0].other_answer, "Broker");

        let bad = crosscheck_exam(
            &db,
            &Fake {
                pick: "Switch",
                judge: "differs",
            },
            &id,
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(bad[0].verdict, Verdict::Differs);
        assert_eq!(bad[0].other_answer, "Switch");
        assert_eq!(bad[1].verdict, Verdict::Differs);
        assert_eq!(bad[1].note, "Fake-Notiz");
    }

    #[test]
    fn exam_title_can_be_set() {
        let mut db = Db::open_in_memory().unwrap();
        let id = exam(&mut db);
        db.set_exam_title(&id, "Quiz: Netze").unwrap();
        assert_eq!(db.get_exam(&id).unwrap().unwrap().title, "Quiz: Netze");
        assert!(db.set_exam_title("fehlt", "x").is_err());
    }

    #[test]
    fn solver_never_sees_the_reference_solution() {
        let mut db = Db::open_in_memory().unwrap();
        let id = exam(&mut db);
        struct Spy(std::cell::RefCell<Vec<String>>);
        impl LlmProvider for Spy {
            fn name(&self) -> String {
                "Spy".into()
            }
            fn locality(&self) -> Locality {
                Locality::Local
            }
            fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
                let u = req.messages[0].content.clone();
                let judge = u.contains("Musterlösung:");
                self.0.borrow_mut().push(u);
                Ok(ChatResponse {
                    text: if judge {
                        r#"{"verdict":"unclear","note":""}"#.into()
                    } else {
                        r#"{"answer":"A"}"#.into()
                    },
                    model: "spy".into(),
                    truncated: false,
                    usage: None,
                })
            }
        }
        let spy = Spy(Default::default());
        crosscheck_exam(&db, &spy, &id, &mut |_, _| {}).unwrap();
        let seen = spy.0.borrow();
        let solving: Vec<_> = seen
            .iter()
            .filter(|u| !u.contains("Musterlösung:"))
            .collect();
        assert_eq!(solving.len(), 2);
        assert!(solving.iter().all(|u| !u.contains("Der Broker.")));
    }

    #[test]
    fn letter_is_read_from_noisy_answers() {
        assert_eq!(parse_letter("B"), Some(1));
        assert_eq!(parse_letter(" c) Broker"), Some(2));
        assert_eq!(parse_letter("(a)"), Some(0));
        assert_eq!(parse_letter("12"), None);
        assert_eq!(parse_letter(""), None);
    }

    #[test]
    fn verdict_names_are_stable() {
        assert_eq!(Verdict::Match.as_str(), "match");
        assert_eq!(Verdict::Differs.as_str(), "differs");
        assert_eq!(Verdict::Unclear.as_str(), "unclear");
    }
}
