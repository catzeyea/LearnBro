//! Prüfung üben für die Oberfläche (#87): Aufgaben ohne Lösungen holen,
//! Multiple Choice automatisch bewerten, Lösung samt Quelle zeigen, Note.
//! Das Ergebnis wird nicht gespeichert (wie in `learnbro exam run`).

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::QuestionType;

use super::{ihk_grade, score_mc};

/// Eine Aufgabe zum Bearbeiten. Enthält bewusst keine Lösung.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskView {
    pub id: String,
    /// `mc`, `free`, `calc` oder `case`.
    pub kind: String,
    pub prompt: String,
    pub points: f64,
    /// Antworttexte (nur bei Multiple Choice).
    pub choices: Vec<String>,
}

/// Eine Prüfung zum Üben.
#[derive(Debug, Clone, PartialEq)]
pub struct ExamView {
    pub title: String,
    pub time_limit_minutes: Option<i64>,
    pub total_points: f64,
    pub tasks: Vec<TaskView>,
}

/// Lösung einer Aufgabe, erst nach der Antwort zu zeigen.
#[derive(Debug, Clone, PartialEq)]
pub struct SolutionView {
    pub solution: String,
    pub note: Option<String>,
    pub sources: Vec<String>,
    pub max_points: f64,
    /// Bei Multiple Choice: automatisch vergebene Punkte, sonst `None` (selbst bewerten).
    pub auto_points: Option<f64>,
    /// Bei Multiple Choice: Nummer der richtigen Antwort (ab 0).
    pub correct_choice: Option<usize>,
}

/// Lädt eine Prüfung (ohne Lösungen).
pub fn load(db: &Db, exam_id: &str) -> Result<ExamView> {
    let exam = db
        .get_exam(exam_id)?
        .ok_or_else(|| Error::NotFound("Prüfung".into()))?;
    let mut tasks = Vec::new();
    for id in &exam.question_ids {
        let q = db
            .get_question(id)?
            .ok_or_else(|| Error::NotFound("Aufgabe".into()))?;
        tasks.push(TaskView {
            id: q.id,
            kind: q.question_type.as_str().into(),
            prompt: q.prompt,
            points: q.points.unwrap_or(0.0),
            choices: q.choices.into_iter().map(|c| c.text).collect(),
        });
    }
    Ok(ExamView {
        title: exam.title,
        time_limit_minutes: exam.time_limit_minutes.filter(|m| *m > 0),
        total_points: tasks.iter().map(|t| t.points).sum(),
        tasks,
    })
}

/// Lösung, Quelle und (bei Multiple Choice) Punkte zur gegebenen Antwort.
/// `answer` ist bei Multiple Choice ein Buchstabe oder eine Nummer.
pub fn solution(db: &Db, question_id: &str, answer: &str) -> Result<SolutionView> {
    let q = db
        .get_question(question_id)?
        .ok_or_else(|| Error::NotFound("Aufgabe".into()))?;
    let is_mc = q.question_type == QuestionType::MultipleChoice;
    let mut sources = Vec::new();
    for cid in &q.source_chunk_ids {
        if let Some((c, title)) = db.chunk_with_title(cid)? {
            let pages = crate::study::page_label(&c);
            sources.push(if pages.is_empty() {
                title
            } else {
                format!("{title}, {pages}")
            });
        }
    }
    Ok(SolutionView {
        auto_points: is_mc.then(|| score_mc(&q, answer)),
        correct_choice: if is_mc {
            q.choices.iter().position(|c| c.correct)
        } else {
            None
        },
        max_points: q.points.unwrap_or(0.0),
        solution: q.solution,
        note: q.check_note,
        sources,
    })
}

/// Ergebnis in Prozent und Note (üblicher IHK-Schlüssel, eine Annahme).
pub fn result(got: f64, total: f64) -> (f64, u8) {
    let percent = if total > 0.0 {
        100.0 * got / total
    } else {
        0.0
    };
    (percent, ihk_grade(percent))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids;
    use crate::model::*;

    /// SYNTHETISCHE Daten.
    fn setup() -> (Db, String, String) {
        let mut db = Db::open_in_memory().unwrap();
        db.upsert_source(&Source {
            id: "src_t".into(),
            source_type: SourceType::Upload,
            base_url: None,
            name: "Test".into(),
        })
        .unwrap();
        let subject = db.create_subject("Testfach").unwrap();
        let item = db
            .upsert_item(&crate::db::NewItem {
                subject_id: subject.id.clone(),
                source_id: "src_t".into(),
                remote_id: "1".into(),
                kind: ItemKind::File,
                title: "Skript.pdf".into(),
                section: None,
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        let (chunks, _) = db
            .replace_chunks(
                &item.id,
                &[crate::db::NewChunk {
                    text: "Text".into(),
                    page_from: Some(2),
                    page_to: Some(2),
                }],
            )
            .unwrap();
        let q = |prompt: &str, kind, choices: Vec<Choice>| Question {
            id: ids::new_id("q"),
            subject_id: subject.id.clone(),
            question_type: kind,
            prompt: prompt.into(),
            solution: "Musterlösung".into(),
            points: Some(4.0),
            origin: QuestionOrigin::Generated,
            status: ContentStatus::Ok,
            generator_model: Some("Fake".into()),
            difficulty: None,
            choices,
            check_note: None,
            source_chunk_ids: vec![chunks[0].id.clone()],
        };
        let mc = q(
            "Welche?",
            QuestionType::MultipleChoice,
            vec![
                Choice {
                    text: "A".into(),
                    correct: false,
                },
                Choice {
                    text: "B".into(),
                    correct: true,
                },
            ],
        );
        let free = q("Erkläre.", QuestionType::Free, Vec::new());
        let exam = Exam {
            id: ids::new_id("exam"),
            title: "Übung".into(),
            subject_ids: vec![subject.id.clone()],
            derived_from_item_id: None,
            time_limit_minutes: Some(30),
            question_ids: Vec::new(),
        };
        db.insert_exam_with_questions(&exam, &[mc.clone(), free])
            .unwrap();
        (db, exam.id, mc.id)
    }

    #[test]
    fn load_hides_solutions_and_scores_mc_automatically() {
        let (db, exam_id, mc_id) = setup();
        let v = load(&db, &exam_id).unwrap();
        assert_eq!(v.tasks.len(), 2);
        assert_eq!(v.total_points, 8.0);
        assert_eq!(v.time_limit_minutes, Some(30));
        assert_eq!(v.tasks[0].choices, vec!["A", "B"]);

        let right = solution(&db, &mc_id, "b").unwrap();
        assert_eq!(right.auto_points, Some(4.0));
        assert_eq!(right.correct_choice, Some(1));
        assert_eq!(right.sources, vec!["Skript.pdf, S. 2"]);
        assert_eq!(solution(&db, &mc_id, "a").unwrap().auto_points, Some(0.0));
        assert_eq!(solution(&db, &mc_id, "").unwrap().auto_points, Some(0.0));

        let free = solution(&db, &v.tasks[1].id, "meine Antwort").unwrap();
        assert_eq!(free.auto_points, None, "Freitext bewertet man selbst");
        assert!(load(&db, "gibt-es-nicht").is_err());
    }

    #[test]
    fn result_gives_percent_and_grade() {
        assert_eq!(result(46.0, 50.0), (92.0, 1));
        assert_eq!(result(0.0, 0.0), (0.0, 6));
        assert_eq!(result(25.0, 50.0).1, 4);
    }
}
