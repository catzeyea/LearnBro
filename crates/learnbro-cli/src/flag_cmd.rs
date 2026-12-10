//! `learnbro flag …` – „Fehlerhaft“-Knopf (#24).

use std::path::Path;

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::db::FlagKind;

use crate::import_cmd::{find_subject, open_db};
use crate::sheet_cmd::ago;

#[derive(Subcommand)]
pub enum FlagCommand {
    /// Meldet eine Aufgabe als fehlerhaft (wird nicht mehr abgefragt)
    Question {
        /// Fach, z.B. LF7
        subject: String,
        /// Nr. des Übungsblatts aus `learnbro task list`
        sheet: usize,
        /// Nr. der Aufgabe im Blatt
        task: usize,
        /// Was ist falsch?
        #[arg(long)]
        reason: String,
    },
    /// Meldet eine Karte als fehlerhaft (Nr. aus `learnbro card list`)
    Card {
        subject: String,
        /// Nr. der Karte
        nr: usize,
        #[arg(long)]
        reason: String,
    },
    /// Meldet einen Lernzettel-Abschnitt als fehlerhaft
    Section {
        subject: String,
        /// Nr. des Lernzettels aus `learnbro sheet list`
        sheet: usize,
        /// Nr. des Abschnitts
        section: usize,
        #[arg(long)]
        reason: String,
    },
    /// Nimmt eine Meldung zurück (gleiche Angaben wie beim Melden)
    #[command(subcommand)]
    Clear(ClearCommand),
    /// Zeigt offene Meldungen eines Fachs
    List { subject: String },
    /// Fehlerquote je Modell (gemeldet / erzeugt)
    Stats,
}

#[derive(Subcommand)]
pub enum ClearCommand {
    Question {
        subject: String,
        sheet: usize,
        task: usize,
    },
    Card {
        subject: String,
        nr: usize,
    },
    Section {
        subject: String,
        sheet: usize,
        section: usize,
    },
}

pub fn run(cmd: FlagCommand, data_dir: &Path) -> Result<()> {
    let mut db = open_db(data_dir)?;
    match cmd {
        FlagCommand::Question {
            subject,
            sheet,
            task,
            reason,
        } => {
            let id = question_id(&db, &subject, sheet, task)?;
            db.flag(FlagKind::Question, &id, &reason)?;
            println!("Aufgabe {task} aus Blatt {sheet} als fehlerhaft gemeldet.");
        }
        FlagCommand::Card {
            subject,
            nr,
            reason,
        } => {
            let id = card_id(&db, &subject, nr)?;
            db.flag(FlagKind::Card, &id, &reason)?;
            println!("Karte {nr} als fehlerhaft gemeldet – sie wird nicht mehr abgefragt.");
        }
        FlagCommand::Section {
            subject,
            sheet,
            section,
            reason,
        } => {
            let id = section_id(&db, &subject, sheet, section)?;
            db.flag(FlagKind::Section, &id, &reason)?;
            println!("Abschnitt {section} als fehlerhaft gemeldet.");
        }
        FlagCommand::Clear(c) => match c {
            ClearCommand::Question {
                subject,
                sheet,
                task,
            } => {
                let id = question_id(&db, &subject, sheet, task)?;
                db.unflag(FlagKind::Question, &id)?;
                println!("Meldung zurückgenommen.");
            }
            ClearCommand::Card { subject, nr } => {
                let id = card_id(&db, &subject, nr)?;
                db.unflag(FlagKind::Card, &id)?;
                println!("Meldung zurückgenommen.");
            }
            ClearCommand::Section {
                subject,
                sheet,
                section,
            } => {
                let id = section_id(&db, &subject, sheet, section)?;
                db.unflag(FlagKind::Section, &id)?;
                println!("Meldung zurückgenommen.");
            }
        },
        FlagCommand::List { subject } => {
            let s = find_subject(&db, &subject)?;
            let flags = db.list_flags(&s.id)?;
            if flags.is_empty() {
                println!("Keine offenen Meldungen in {}.", s.name);
            }
            for f in flags {
                println!(
                    "[{}] {}  –  {} ({})",
                    f.kind,
                    f.preview,
                    f.reason,
                    ago(f.created_at)
                );
            }
        }
        FlagCommand::Stats => {
            let stats = db.flag_stats()?;
            if stats.is_empty() {
                println!("Noch keine erzeugten Inhalte.");
            }
            for s in stats {
                let pct = if s.total > 0 {
                    100.0 * s.flagged as f64 / s.total as f64
                } else {
                    0.0
                };
                println!(
                    "{:<40} {:<9} {} von {} gemeldet ({pct:.0} %)",
                    s.model, s.kind, s.flagged, s.total
                );
            }
        }
    }
    Ok(())
}

fn nth<T: Clone>(items: &[T], nr: usize, what: &str) -> Result<T> {
    match nr.checked_sub(1).and_then(|i| items.get(i)) {
        Some(x) => Ok(x.clone()),
        None => bail!("{what} Nr. {nr} gibt es nicht"),
    }
}

fn question_id(db: &learnbro_core::Db, subject: &str, sheet: usize, task: usize) -> Result<String> {
    let s = find_subject(db, subject)?;
    let exams = db.list_exams(&s.id)?;
    let e = nth(&exams, sheet, "Übungsblatt")?;
    let exam = db.get_exam(&e.id)?.context("Übungsblatt nicht gefunden")?;
    nth(&exam.question_ids, task, "Aufgabe")
}

fn card_id(db: &learnbro_core::Db, subject: &str, nr: usize) -> Result<String> {
    let s = find_subject(db, subject)?;
    let cards = db.list_cards(&s.id)?;
    Ok(nth(&cards, nr, "Karte")?.id)
}

fn section_id(
    db: &learnbro_core::Db,
    subject: &str,
    sheet: usize,
    section: usize,
) -> Result<String> {
    let s = find_subject(db, subject)?;
    let sheets = db.list_study_sheets(&s.id)?;
    let (sheet_id, ..) = nth(&sheets, sheet, "Lernzettel")?;
    db.section_id(&sheet_id, section)?
        .with_context(|| format!("Abschnitt Nr. {section} gibt es nicht"))
}
