//! `learnbro task new|list|show` – Übungsaufgaben (P7, #22).

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::exercise::{self, Options, Step};
use learnbro_core::llm::config::{AiConfig, Purpose};
use learnbro_core::llm::Models;
use learnbro_core::model::{Difficulty, QuestionType};
use learnbro_core::sheet::Scope;

use crate::ai_cmd::{generator_models, Choice};
use crate::import_cmd::{find_item, find_subject, open_db};
use crate::sheet_cmd::{ago, output};
use learnbro_core::llm::usage::UsageLog;

#[derive(Subcommand)]
pub enum TaskCommand {
    /// Erstellt ein Übungsblatt aus dem Material eines Fachs
    New {
        /// Fach, z.B. LF7
        subject: String,
        /// Thema – nimmt die passendsten Textstücke (Fach muss indexiert sein)
        #[arg(long, conflicts_with = "item")]
        topic: Option<String>,
        /// Nur aus einem Eintrag (Titel oder eindeutiger Teil davon)
        #[arg(long, value_name = "TITEL")]
        item: Option<String>,
        /// Anzahl Aufgaben (1–15)
        #[arg(long, short = 'n', default_value_t = 5)]
        count: usize,
        /// Aufgabentypen, mit Komma getrennt (Standard: gemischt)
        #[arg(long, value_enum, value_delimiter = ',')]
        types: Vec<TypeArg>,
        /// Schwierigkeitsgrad
        #[arg(long, value_enum, default_value_t = DifficultyArg::Mittel)]
        difficulty: DifficultyArg,
        /// Ohne Kritik durch das Modell (Prüfung per Code bleibt)
        #[arg(long)]
        no_critic: bool,
        /// Anzahl Textstücke bei --topic
        #[arg(long, default_value_t = 12)]
        k: usize,
        /// KI nur für diesen Aufruf (sonst `ai use … --for task` bzw. Standard)
        #[arg(long, value_enum)]
        ai: Option<Choice>,
        /// Zusätzlich als Markdown-Datei speichern (mit Lösungen)
        #[arg(long, value_name = "DATEI")]
        out: Option<PathBuf>,
    },
    /// Zeigt die Übungsblätter eines Fachs (neueste zuerst)
    List {
        /// Fach, z.B. LF7
        subject: String,
    },
    /// Zeigt ein Übungsblatt als Markdown
    Show {
        /// Fach, z.B. LF7
        subject: String,
        /// Nummer aus `learnbro task list` (Standard: 1 = neuestes)
        #[arg(default_value_t = 1)]
        nr: usize,
        /// Lösungen mit Quellen anhängen
        #[arg(long)]
        solutions: bool,
        /// In eine Markdown-Datei schreiben statt anzeigen
        #[arg(long, value_name = "DATEI")]
        out: Option<PathBuf>,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum TypeArg {
    /// Multiple Choice
    Mc,
    /// Freitext
    Frei,
    /// Rechenaufgabe
    Rechnen,
    /// Fallaufgabe
    Fall,
}

impl From<TypeArg> for QuestionType {
    fn from(t: TypeArg) -> Self {
        match t {
            TypeArg::Mc => QuestionType::MultipleChoice,
            TypeArg::Frei => QuestionType::Free,
            TypeArg::Rechnen => QuestionType::Calc,
            TypeArg::Fall => QuestionType::Case,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum DifficultyArg {
    Leicht,
    Mittel,
    Schwer,
}

impl From<DifficultyArg> for Difficulty {
    fn from(d: DifficultyArg) -> Self {
        match d {
            DifficultyArg::Leicht => Difficulty::Easy,
            DifficultyArg::Mittel => Difficulty::Medium,
            DifficultyArg::Schwer => Difficulty::Hard,
        }
    }
}

pub fn run(cmd: TaskCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        TaskCommand::New {
            subject,
            topic,
            item,
            count,
            types,
            difficulty,
            no_critic,
            k,
            ai,
            out,
        } => {
            let mut wanted: Vec<QuestionType> = Vec::new();
            for t in types {
                let t = t.into();
                if !wanted.contains(&t) {
                    wanted.push(t);
                }
            }
            let opts = Options {
                count,
                types: wanted,
                difficulty: difficulty.into(),
                critic: !no_critic,
                focus: topic.as_deref(),
            };
            new(
                data_dir,
                &subject,
                topic.as_deref(),
                item.as_deref(),
                k,
                ai,
                &opts,
                out,
            )
        }
        TaskCommand::List { subject } => list(data_dir, &subject),
        TaskCommand::Show {
            subject,
            nr,
            solutions,
            out,
        } => show(data_dir, &subject, nr, solutions, out),
    }
}

#[allow(clippy::too_many_arguments)]
fn new(
    data_dir: &Path,
    subject: &str,
    topic: Option<&str>,
    item: Option<&str>,
    k: usize,
    ai: Option<Choice>,
    opts: &Options,
    out: Option<PathBuf>,
) -> Result<()> {
    let mut db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (model, critic_model) = generator_models(&cfg, Purpose::Task, ai, opts.critic, &log)?;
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

    eprintln!("Übungsaufgaben für {} mit {} …", s.name, models.label());
    let g = exercise::generate(&mut db, &s, models, &scope, opts, &mut |step| {
        let msg = match step {
            Step::Draft => "  Entwurf schreiben",
            Step::Critique => "  gegen die Quellen prüfen",
            Step::Revise => "  überarbeiten",
        };
        eprintln!("{msg}");
    });
    log.flush(&db)?;
    let g = g?;
    if !g.problems.is_empty() {
        eprintln!("  Gefunden und zur Überarbeitung gegeben:");
        for p in &g.problems {
            eprintln!("    - {p}");
        }
    }
    if !g.dropped.is_empty() {
        eprintln!("  Verworfen:");
        for d in &g.dropped {
            eprintln!("    - {d}");
        }
    }
    let flagged = g
        .questions
        .iter()
        .filter(|q| q.status == learnbro_core::model::ContentStatus::Flagged)
        .count();
    if flagged > 0 {
        eprintln!("  ⚠ {flagged} Rechenaufgabe(n) passen nach dem Nachrechnen nicht – in den Lösungen markiert.");
    }
    eprintln!(
        "  {} Aufgaben gespeichert. Lösungen: `learnbro task show {} --solutions`",
        g.questions.len(),
        s.name
    );
    if let Some(p) = out {
        output(&exercise::to_markdown(&db, &g.exam, true)?, Some(p))?;
    }
    output(&exercise::to_markdown(&db, &g.exam, false)?, None)
}

fn list(data_dir: &Path, subject: &str) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let exams = db.list_exams(&s.id)?;
    if exams.is_empty() {
        println!(
            "Noch keine Übungsblätter in {} – `learnbro task new {}`",
            s.name, s.name
        );
    }
    for (i, e) in exams.iter().enumerate() {
        let stale = if e.stale {
            "  (veraltet: Material hat sich geändert)"
        } else {
            ""
        };
        println!(
            "{:>3}. {}  –  {} Aufgaben, {}{stale}",
            i + 1,
            e.title,
            e.questions,
            ago(e.created_at)
        );
    }
    Ok(())
}

fn show(
    data_dir: &Path,
    subject: &str,
    nr: usize,
    solutions: bool,
    out: Option<PathBuf>,
) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let exams = db.list_exams(&s.id)?;
    let Some(e) = nr.checked_sub(1).and_then(|i| exams.get(i)) else {
        bail!(
            "Übungsblatt Nr. {nr} gibt es nicht – siehe `learnbro task list {}`",
            s.name
        );
    };
    let exam = db.get_exam(&e.id)?.context("Übungsblatt nicht gefunden")?;
    output(&exercise::to_markdown(&db, &exam, solutions)?, out)
}
