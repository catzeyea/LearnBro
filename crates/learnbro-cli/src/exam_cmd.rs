//! `learnbro exam new|run` – Prüfung aus IHK-Vorlage und Prüfungsmodus (#23).

use std::io::{BufRead, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::examgen;
use learnbro_core::exercise::Step;
use learnbro_core::llm::config::{AiConfig, Purpose};
use learnbro_core::llm::usage::UsageLog;
use learnbro_core::llm::Models;
use learnbro_core::model::{Question, QuestionType};
use learnbro_core::sheet::Scope;

use crate::ai_cmd::{generator_models, Choice};
use crate::import_cmd::{find_item, find_subject, open_db};
use crate::task_cmd::DifficultyArg;

#[derive(Subcommand)]
pub enum ExamCommand {
    /// Erstellt eine neue Prüfung im Aufbau einer hochgeladenen alten Prüfung
    New {
        /// Fach, z.B. LF7
        subject: String,
        /// Vorlage: Titel der hochgeladenen Prüfung (`import file … --kind exam`)
        #[arg(long, value_name = "TITEL")]
        template: String,
        /// Inhalt nur zu diesem Thema (Fach muss indexiert sein)
        #[arg(long, conflicts_with = "item")]
        topic: Option<String>,
        /// Inhalt nur aus einem Eintrag
        #[arg(long, value_name = "TITEL")]
        item: Option<String>,
        /// Schwierigkeitsgrad
        #[arg(long, value_enum, default_value_t = DifficultyArg::Schwer)]
        difficulty: DifficultyArg,
        /// Ohne Kritik durch das Modell
        #[arg(long)]
        no_critic: bool,
        /// Anzahl Textstücke bei --topic
        #[arg(long, default_value_t = 12)]
        k: usize,
        /// KI nur für diesen Aufruf
        #[arg(long, value_enum)]
        ai: Option<Choice>,
    },
    /// Prüfungsmodus: Aufgaben mit Zeitlimit beantworten, danach Auswertung mit Musterlösung
    Run {
        /// Fach, z.B. LF7
        subject: String,
        /// Nummer aus `learnbro task list` (Standard: 1 = neueste)
        #[arg(default_value_t = 1)]
        nr: usize,
        /// Zeitlimit in Minuten (Standard: das der Prüfung, sonst unbegrenzt)
        #[arg(long)]
        minutes: Option<u64>,
    },
}

pub fn run(cmd: ExamCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        ExamCommand::New {
            subject,
            template,
            topic,
            item,
            difficulty,
            no_critic,
            k,
            ai,
        } => new(
            data_dir,
            &subject,
            &template,
            topic.as_deref(),
            item.as_deref(),
            difficulty,
            !no_critic,
            k,
            ai,
        ),
        ExamCommand::Run {
            subject,
            nr,
            minutes,
        } => take(data_dir, &subject, nr, minutes),
    }
}

#[allow(clippy::too_many_arguments)]
fn new(
    data_dir: &Path,
    subject: &str,
    template: &str,
    topic: Option<&str>,
    item: Option<&str>,
    difficulty: DifficultyArg,
    critic: bool,
    k: usize,
    ai: Option<Choice>,
) -> Result<()> {
    let mut db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let tpl = find_item(&db, &s, template)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (model, critic_model) = generator_models(&cfg, Purpose::Task, ai, critic, &log)?;
    let models = Models::with_critic(model.as_ref(), critic_model.as_deref());
    let embedder;
    let item_id;
    let scope = if let Some(t) = topic {
        embedder = cfg.embedder()?;
        Scope::Topic {
            topic: t,
            embedder: &embedder,
            k,
        }
    } else if let Some(title) = item {
        item_id = find_item(&db, &s, title)?.id;
        Scope::Item { item_id: &item_id }
    } else {
        Scope::Subject
    };
    eprintln!(
        "Neue Prüfung nach „{}“ für {} mit {} …",
        tpl.title,
        s.name,
        models.label()
    );
    let g = examgen::generate(
        &mut db,
        &s,
        models,
        &tpl.id,
        &scope,
        difficulty.into(),
        critic,
        &mut |step| {
            eprintln!(
                "{}",
                match step {
                    Step::Draft => "  Aufbau lesen, Aufgaben schreiben",
                    Step::Critique => "  gegen die Quellen prüfen",
                    Step::Revise => "  überarbeiten",
                }
            )
        },
    );
    log.flush(&db)?;
    let g = g?;
    for d in &g.dropped {
        eprintln!("  Verworfen: {d}");
    }
    let points: f64 = g.questions.iter().filter_map(|q| q.points).sum();
    eprintln!(
        "  {} Aufgaben, {points} Punkte{} gespeichert. Starten: `learnbro exam run {}`",
        g.questions.len(),
        g.exam
            .time_limit_minutes
            .map(|m| format!(", {m} Minuten"))
            .unwrap_or_default(),
        s.name
    );
    Ok(())
}

fn read_line() -> String {
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    line.trim().to_string()
}

fn ask(prompt: &str) -> String {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    read_line()
}

fn take(data_dir: &Path, subject: &str, nr: usize, minutes: Option<u64>) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let exams = db.list_exams(&s.id)?;
    let Some(e) = nr.checked_sub(1).and_then(|i| exams.get(i)) else {
        bail!(
            "Prüfung Nr. {nr} gibt es nicht – siehe `learnbro task list {}`",
            s.name
        );
    };
    let exam = db.get_exam(&e.id)?.context("Prüfung nicht gefunden")?;
    let mut questions: Vec<Question> = Vec::new();
    for id in &exam.question_ids {
        questions.push(db.get_question(id)?.context("Aufgabe nicht gefunden")?);
    }
    let limit = minutes
        .or(exam.time_limit_minutes.map(|m| m.max(0) as u64))
        .filter(|m| *m > 0)
        .map(|m| Duration::from_secs(m * 60));
    let total: f64 = questions.iter().filter_map(|q| q.points).sum();
    println!("{}\n", exam.title);
    println!(
        "{} Aufgaben, {total} Punkte, Zeit: {}",
        questions.len(),
        limit
            .map(|l| format!("{} Minuten", l.as_secs() / 60))
            .unwrap_or_else(|| "unbegrenzt".into())
    );
    println!(
        "Antworten: bei Multiple Choice den Buchstaben, sonst Text (eine Zeile). Leer = überspringen.\n\
         Die Zeit wird nach jeder Antwort geprüft; nach Ablauf endet die Prüfung."
    );
    ask("\nEnter zum Start …");
    let start = Instant::now();

    let mut answers: Vec<Option<String>> = vec![None; questions.len()];
    for (i, q) in questions.iter().enumerate() {
        if limit.is_some_and(|l| start.elapsed() > l) {
            println!("\nZeit abgelaufen.");
            break;
        }
        let left = limit
            .map(|l| {
                let r = l.saturating_sub(start.elapsed()).as_secs();
                format!(" – noch {} min", r.div_ceil(60))
            })
            .unwrap_or_default();
        println!(
            "\nAufgabe {} von {} ({} Punkte){left}\n\n{}",
            i + 1,
            questions.len(),
            q.points.unwrap_or(0.0),
            q.prompt
        );
        for (j, c) in q.choices.iter().enumerate() {
            println!("  {}) {}", (b'a' + j as u8) as char, c.text);
        }
        let a = ask("> ");
        if !a.is_empty() {
            answers[i] = Some(a);
        }
    }
    let used = start.elapsed();
    let over = limit.is_some_and(|l| used > l);

    println!("\n=== Auswertung ===\n");
    let mut got = 0.0;
    for (i, q) in questions.iter().enumerate() {
        let max = q.points.unwrap_or(0.0);
        println!("Aufgabe {} ({max} Punkte)\n{}\n", i + 1, q.prompt);
        let answer = answers[i].as_deref().unwrap_or("");
        println!(
            "Deine Antwort: {}",
            if answer.is_empty() { "(keine)" } else { answer }
        );
        println!("\nMusterlösung:\n{}", q.solution);
        if let Some(n) = &q.check_note {
            println!("({n})");
        }
        let mut src = Vec::new();
        for cid in &q.source_chunk_ids {
            if let Some((c, title)) = db.chunk_with_title(cid)? {
                src.push(match c.page_from {
                    Some(p) => format!("{title}, S. {p}"),
                    None => title,
                });
            }
        }
        println!("Quelle: {}", src.join("; "));
        let points = if q.question_type == QuestionType::MultipleChoice {
            let p = examgen::score_mc(q, answer);
            println!("→ {p} von {max} Punkten (automatisch)");
            p
        } else if answer.is_empty() {
            println!("→ 0 von {max} Punkten (nicht beantwortet)");
            0.0
        } else {
            let p = loop {
                let input = ask(&format!("Punkte für deine Antwort (0–{max}): "));
                match input.replace(',', ".").parse::<f64>() {
                    Ok(p) if (0.0..=max).contains(&p) => break p,
                    _ if input.is_empty() => break 0.0,
                    _ => println!("Bitte eine Zahl zwischen 0 und {max}."),
                }
            };
            p
        };
        got += points;
        println!();
    }
    let percent = if total > 0.0 {
        100.0 * got / total
    } else {
        0.0
    };
    println!(
        "Ergebnis: {got} von {total} Punkten ({percent:.0} %), Note {} (üblicher IHK-Schlüssel).",
        examgen::ihk_grade(percent)
    );
    println!(
        "Zeit: {} min{}",
        used.as_secs() / 60,
        if over { " – Zeit überschritten" } else { "" }
    );
    println!(
        "Das Ergebnis wird nicht gespeichert. Quellen und Antworten stehen mit `learnbro task show {} {nr} --solutions`.",
        s.name
    );
    Ok(())
}
