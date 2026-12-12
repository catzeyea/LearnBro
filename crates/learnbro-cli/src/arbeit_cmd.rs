//! `learnbro arbeit new|list|show` – Arbeiten (Klassenarbeit, Test, Klausur, Prüfung) vorbereiten (#127).

use std::path::Path;

use anyhow::{bail, Result};
use clap::Subcommand;
use learnbro_core::assessment::{self, AssessmentInput, KINDS};

use crate::import_cmd::{find_subject, open_db};

#[derive(Subcommand)]
pub enum ArbeitCommand {
    /// Legt eine Arbeit an
    New {
        /// Fach, z.B. LF7
        subject: String,
        /// Titel, z.B. „Klassenarbeit 2“
        title: String,
        /// Art: klassenarbeit, test, klausur, zwischenpruefung, abschlusspruefung
        #[arg(long, default_value = "klassenarbeit")]
        kind: String,
        /// Datum JJJJ-MM-TT (optional)
        #[arg(long)]
        date: Option<String>,
        /// Thema (mehrfach möglich)
        #[arg(long = "topic")]
        topics: Vec<String>,
        /// Hinweise, z.B. der Lehrkraft
        #[arg(long, default_value = "")]
        notes: String,
    },
    /// Listet Arbeiten nach Datum (optional eines Fachs)
    List {
        /// Fach, z.B. LF7
        subject: Option<String>,
    },
    /// Zeigt eine Arbeit (Nr. aus `learnbro arbeit list`)
    Show {
        /// Nr. in der Liste
        nr: usize,
        /// Fach der Liste (wie bei `list`)
        subject: Option<String>,
    },
}

/// Heutiges Datum als Tage seit 1970 (UTC; für die Anzeige „in n Tagen“ genau genug).
fn today_days() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (secs / 86_400) as i64
}

fn countdown(due: &Option<String>) -> String {
    match due
        .as_deref()
        .map(|d| assessment::days_until(d, today_days()))
    {
        Some(Ok(0)) => "heute".into(),
        Some(Ok(1)) => "morgen".into(),
        Some(Ok(n)) if n > 1 => format!("in {n} Tagen"),
        Some(Ok(n)) => format!("vor {} Tagen", -n),
        _ => "ohne Datum".into(),
    }
}

pub fn run(cmd: ArbeitCommand, data_dir: &Path) -> Result<()> {
    let mut db = open_db(data_dir)?;
    match cmd {
        ArbeitCommand::New {
            subject,
            title,
            kind,
            date,
            topics,
            notes,
        } => {
            if !KINDS.contains(&kind.as_str()) {
                bail!("Art „{kind}“ unbekannt. Erlaubt: {}", KINDS.join(", "));
            }
            let s = find_subject(&db, &subject)?;
            let a = db.assessment_create(&AssessmentInput {
                subject_id: s.id,
                title,
                kind,
                due_date: date,
                topics,
                notes,
                status: None,
            })?;
            println!(
                "Angelegt: {} ({}, {}), {} Themen.",
                a.title,
                assessment::kind_label(&a.kind),
                countdown(&a.due_date),
                a.topics.len()
            );
        }
        ArbeitCommand::List { subject } => {
            let sid = subject
                .as_deref()
                .map(|s| find_subject(&db, s))
                .transpose()?
                .map(|s| s.id);
            let list = db.assessment_list(sid.as_deref())?;
            if list.is_empty() {
                println!("Noch keine Arbeit. Anlegen mit `learnbro arbeit new FACH \"Titel\" --date JJJJ-MM-TT`.");
            }
            for (i, a) in list.iter().enumerate() {
                println!(
                    "{:>2}. {} [{}] {} – {} Themen",
                    i + 1,
                    a.title,
                    assessment::kind_label(&a.kind),
                    countdown(&a.due_date),
                    a.topics.len()
                );
            }
        }
        ArbeitCommand::Show { nr, subject } => {
            let sid = subject
                .as_deref()
                .map(|s| find_subject(&db, s))
                .transpose()?
                .map(|s| s.id);
            let list = db.assessment_list(sid.as_deref())?;
            let Some(a) = nr.checked_sub(1).and_then(|i| list.get(i)) else {
                bail!("Keine Arbeit Nr. {nr} (siehe `learnbro arbeit list`)");
            };
            println!("{} – {}", a.title, assessment::kind_label(&a.kind));
            println!(
                "Datum:  {} ({})",
                a.due_date.as_deref().unwrap_or("offen"),
                countdown(&a.due_date)
            );
            println!("Status: {}", a.status);
            println!(
                "Themen: {}",
                if a.topics.is_empty() {
                    "keine".into()
                } else {
                    a.topics.join(", ")
                }
            );
            if !a.notes.is_empty() {
                println!("Hinweise: {}", a.notes);
            }
        }
    }
    Ok(())
}
