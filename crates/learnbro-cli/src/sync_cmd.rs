//! `learnbro sync [FACH] [--apply]` – neue und geänderte Moodle-Dateien melden (#10).
//!
//! Ohne `--apply` wird nur gemeldet (eine Auflistung je Kurs, kein Download,
//! keine Änderung). Mit `--apply` läuft danach der normale Import; geänderte
//! Dateien markieren dabei abgeleitete Inhalte als veraltet. Kurse werden
//! nacheinander abgefragt (der Client wartet zwischen Anfragen).

use std::path::Path;

use anyhow::{Context, Result};
use learnbro_core::import::sync::{check_updates, SyncReport};
use learnbro_core::import::{self, ImportOptions, MoodleSource};
use learnbro_core::model::{ItemKind, SourceType, Subject};
use learnbro_core::paths;

use crate::import_cmd::{find_subject, open_db};
use crate::moodle_cmd::connect;

pub fn run(data_dir: &Path, subject: Option<String>, apply: bool) -> Result<()> {
    let mut db = open_db(data_dir)?;
    let subjects: Vec<Subject> = match subject {
        Some(name) => vec![find_subject(&db, &name)?],
        None => db.list_subjects()?,
    };
    // Nur Fächer mit Moodle-Kurs.
    let mut jobs: Vec<(Subject, i64)> = Vec::new();
    for s in subjects {
        for (source_id, remote_ref) in db.subject_refs(&s.id)? {
            let is_moodle = db
                .get_source(&source_id)?
                .is_some_and(|src| src.source_type == SourceType::Moodle);
            if let (true, Ok(course)) = (is_moodle, remote_ref.parse::<i64>()) {
                jobs.push((s.clone(), course));
            }
        }
    }
    if jobs.is_empty() {
        println!(
            "Kein Fach ist mit einem Moodle-Kurs verknüpft – erst `learnbro import moodle KURS`."
        );
        return Ok(());
    }
    let client = connect(data_dir)?;
    let opts = ImportOptions::default();
    let mut any = false;
    for (subject, course) in jobs {
        let src = MoodleSource::new(&client, course);
        let report = check_updates(&db, &src, &subject, &opts)
            .with_context(|| format!("Kurs {course} ({}) nicht abrufbar", subject.name))?;
        any |= report.has_updates();
        print_report(&subject.name, &report);
        if apply && report.has_updates() {
            println!("  → importiere …");
            let r = import::import(&mut db, &src, &subject, &paths::files_dir(data_dir), &opts)?;
            println!(
                "  fertig: {} neu, {} geändert.",
                r.count(|o| *o == import::Outcome::New),
                r.count(|o| *o == import::Outcome::Changed)
            );
        }
    }
    if any && !apply {
        println!("\nZum Übernehmen: `learnbro sync --apply` (oder `learnbro import moodle KURS`).");
    }
    Ok(())
}

fn what(kind: ItemKind, n: usize) -> String {
    let (one, many) = match kind {
        ItemKind::File | ItemKind::Exam => ("Datei", "Dateien"),
        ItemKind::Assignment => ("Aufgabe", "Aufgaben"),
        ItemKind::Link => ("Link", "Links"),
        ItemKind::Text => ("Text", "Texte"),
    };
    format!("{n} {}", if n == 1 { one } else { many })
}

fn print_report(subject: &str, r: &SyncReport) {
    if !r.has_updates() {
        println!("{subject}: nichts Neues ({} unverändert).", r.unchanged);
        return;
    }
    for (label, list) in [("neu", &r.new), ("geändert", &r.changed)] {
        for kind in [
            ItemKind::File,
            ItemKind::Assignment,
            ItemKind::Link,
            ItemKind::Text,
        ] {
            let titles: Vec<&str> = list
                .iter()
                .filter(|c| c.kind == kind || (kind == ItemKind::File && c.kind == ItemKind::Exam))
                .map(|c| c.title.as_str())
                .collect();
            if !titles.is_empty() {
                println!(
                    "{subject}: {} {label}: {}",
                    what(kind, titles.len()),
                    titles.join(", ")
                );
            }
        }
    }
}
