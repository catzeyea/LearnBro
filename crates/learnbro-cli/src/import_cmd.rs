//! `learnbro import …`, `learnbro items`, `learnbro text`, `learnbro extract`

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::import::{
    self, moodle::moodle_source, ImportOptions, ImportReport, LocalFileSource, MoodleSource,
    Outcome,
};
use learnbro_core::model::{Item, ItemKind, ItemStatus, Subject};
use learnbro_core::{paths, Db};

use crate::moodle_cmd::{connect, human_size};

#[derive(Subcommand)]
pub enum ImportCommand {
    /// Holt alle Dateien (PDF, DOCX, …) und Aufgabentexte eines Moodle-Kurses
    /// und speichert den Text in der Datenbank. Mehrfach ausführbar: lädt nur Neues.
    Moodle {
        /// Kurs-ID (siehe `learnbro moodle courses`)
        course_id: i64,
        /// Fach, in das importiert wird (Standard: Kurzname des Kurses)
        #[arg(long)]
        subject: Option<String>,
        /// Größenlimit pro Datei in MB
        #[arg(long, default_value_t = 50)]
        max_mb: u64,
        /// Alles neu herunterladen und auslesen
        #[arg(long)]
        force: bool,
    },
    /// Holt alle Dateien eines Teams (Microsoft Teams, über Microsoft Graph).
    /// Braucht einen Token in `LEARNBRO_GRAPH_TOKEN` (siehe `learnbro teams --help`).
    Teams {
        /// Team-ID (siehe `learnbro teams list`)
        team_id: String,
        /// Fach, in das importiert wird (wird angelegt, falls neu)
        #[arg(long)]
        subject: String,
        /// Nur dieser Kanal des Teams (Name, siehe `learnbro teams channels`)
        #[arg(long)]
        channel: Option<String>,
        /// Größenlimit pro Datei in MB
        #[arg(long, default_value_t = 50)]
        max_mb: u64,
        /// Alles neu herunterladen und auslesen
        #[arg(long)]
        force: bool,
    },
    /// Importiert eine Datei oder einen ganzen Ordner vom Rechner (z.B.
    /// Teams-Exporte, Mitschriften, IHK-Prüfungen). Mehrfach ausführbar.
    File {
        /// Datei oder Ordner (Unterordner werden mitgenommen)
        path: PathBuf,
        /// Fach, in das importiert wird (wird angelegt, falls neu)
        #[arg(long)]
        subject: String,
        /// `file` für Lernmaterial, `exam` für eine (IHK-)Prüfung als Vorlage
        #[arg(long, value_enum, default_value_t = LocalKind::File)]
        kind: LocalKind,
        /// Größenlimit pro Datei in MB
        #[arg(long, default_value_t = 50)]
        max_mb: u64,
        /// Alles neu einlesen
        #[arg(long)]
        force: bool,
        /// Nur anzeigen, was importiert würde (nichts wird gespeichert)
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum LocalKind {
    File,
    Exam,
}

pub fn run(cmd: ImportCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        ImportCommand::Moodle {
            course_id,
            subject,
            max_mb,
            force,
        } => import_moodle(data_dir, course_id, subject, max_mb, force),
        ImportCommand::Teams {
            team_id,
            subject,
            channel,
            max_mb,
            force,
        } => import_teams(
            data_dir,
            &team_id,
            &subject,
            channel.as_deref(),
            max_mb,
            force,
        ),
        ImportCommand::File {
            path,
            subject,
            kind,
            max_mb,
            force,
            dry_run,
        } => import_local(data_dir, &path, &subject, kind, max_mb, force, dry_run),
    }
}

pub(crate) fn open_db(data_dir: &Path) -> Result<Db> {
    let path = paths::db_path(data_dir);
    Db::open(&path)
        .with_context(|| format!("Datenbank {} konnte nicht geöffnet werden", path.display()))
}

fn import_moodle(
    data_dir: &Path,
    course_id: i64,
    subject: Option<String>,
    max_mb: u64,
    force: bool,
) -> Result<()> {
    let client = connect(data_dir)?;
    let subject_name = match subject {
        Some(s) => s,
        None => {
            let info = client.site_info()?;
            client
                .users_courses(info.userid)?
                .into_iter()
                .find(|c| c.id == course_id)
                .and_then(|c| c.shortname.or(c.fullname))
                .with_context(|| {
                    format!("Kurs {course_id} nicht in deinen Kursen – Name mit --subject angeben")
                })?
        }
    };

    let mut db = open_db(data_dir)?;
    let subject = match db.subject_by_name(&subject_name)? {
        Some(s) => s,
        None => db.create_subject(&subject_name)?,
    };
    let source = moodle_source(&client);
    db.upsert_source(&source)?;
    db.add_subject_ref(&subject.id, &source.id, &course_id.to_string())?;

    println!(
        "Importiere Kurs {course_id} in Fach „{}“ (lädt Dateien, kann etwas dauern) …\n",
        subject.name
    );
    let opts = ImportOptions {
        max_bytes: max_mb * 1024 * 1024,
        force,
        ..ImportOptions::default()
    };
    let src = MoodleSource::new(&client, course_id);
    let report = import::import(&mut db, &src, &subject, &paths::files_dir(data_dir), &opts)?;

    print_report(&report);
    println!(
        "Dateien: {}",
        paths::files_dir(data_dir).join(&subject.id).display()
    );
    Ok(())
}

fn import_teams(
    data_dir: &Path,
    team_id: &str,
    subject_name: &str,
    channel: Option<&str>,
    max_mb: u64,
    force: bool,
) -> Result<()> {
    let client = crate::teams_cmd::connect()?;
    // Kanal: Name → Dateiordner im Team-Laufwerk.
    let (folder, remote_ref) = match channel {
        Some(name) => {
            let channels = client.channels(team_id)?;
            let ch = learnbro_core::teams::resolve_channel(&channels, name)?;
            let f = client.channel_files_folder(team_id, &ch.id)?;
            println!("Kanal „{}“, Ordner „{}“", ch.display_name, f.name);
            (Some(f.id), format!("{team_id}/{}", ch.id))
        }
        None => (None, team_id.to_string()),
    };
    let mut db = open_db(data_dir)?;
    let subject = match db.subject_by_name(subject_name)? {
        Some(s) => s,
        None => db.create_subject(subject_name)?,
    };
    let source = learnbro_core::teams::source::teams_source(&client);
    db.upsert_source(&source)?;
    db.add_subject_ref(&subject.id, &source.id, &remote_ref)?;
    println!(
        "Importiere Team {team_id} in Fach „{}“ (lädt Dateien, kann etwas dauern) …\n",
        subject.name
    );
    let opts = ImportOptions {
        max_bytes: max_mb * 1024 * 1024,
        force,
        ..ImportOptions::default()
    };
    let src = match &folder {
        Some(f) => learnbro_core::import::TeamsSource::with_folder(&client, team_id, f),
        None => learnbro_core::import::TeamsSource::new(&client, team_id),
    };
    let report = import::import(&mut db, &src, &subject, &paths::files_dir(data_dir), &opts)?;
    print_report(&report);
    Ok(())
}

fn print_report(report: &ImportReport) {
    for e in &report.entries {
        let size = if e.kind == ItemKind::Link {
            "nur Adresse".to_string()
        } else {
            format!("{} Textstücke", e.chunks)
        };
        let (mark, detail) = match &e.outcome {
            Outcome::New => ("neu      ", size),
            Outcome::Changed => ("geändert ", size),
            Outcome::Unchanged => ("gleich   ", size),
            Outcome::Skipped(r) => ("übersprungen", r.clone()),
            Outcome::Failed(r) => ("FEHLER   ", r.clone()),
        };
        let note = e
            .note
            .as_deref()
            .map(|n| format!(" – {n}"))
            .unwrap_or_default();
        println!("  {mark}  [{}] {}  ({detail}{note})", e.kind, e.title);
    }
    if !report.ignored.is_empty() {
        println!("\nNicht importiert:");
        for i in &report.ignored {
            println!("  - {i}");
        }
    }
    println!(
        "\nZusammenfassung: {} neu, {} geändert, {} gleich, {} übersprungen, {} Fehler.",
        report.count(|o| *o == Outcome::New),
        report.count(|o| *o == Outcome::Changed),
        report.count(|o| *o == Outcome::Unchanged),
        report.count(|o| matches!(o, Outcome::Skipped(_))),
        report.count(|o| matches!(o, Outcome::Failed(_))),
    );
}

fn import_local(
    data_dir: &Path,
    path: &Path,
    subject_name: &str,
    kind: LocalKind,
    max_mb: u64,
    force: bool,
    dry_run: bool,
) -> Result<()> {
    let kind = match kind {
        LocalKind::File => ItemKind::File,
        LocalKind::Exam => ItemKind::Exam,
    };
    let src = LocalFileSource::new(path, kind)?;
    if dry_run {
        let opts = ImportOptions {
            max_bytes: max_mb * 1024 * 1024,
            ..ImportOptions::default()
        };
        print_preview(&import::preview(&src, &opts)?);
        return Ok(());
    }
    let mut db = open_db(data_dir)?;
    let subject = match db.subject_by_name(subject_name)? {
        Some(s) => s,
        None => db.create_subject(subject_name)?,
    };
    println!(
        "Importiere {} in Fach „{}“ …\n",
        path.display(),
        subject.name
    );
    let opts = ImportOptions {
        max_bytes: max_mb * 1024 * 1024,
        force,
        ..ImportOptions::default()
    };
    let report = import::import(&mut db, &src, &subject, &paths::files_dir(data_dir), &opts)?;
    print_report(&report);
    Ok(())
}

pub(crate) fn find_subject(db: &Db, name: &str) -> Result<Subject> {
    match db.subject_by_name(name)? {
        Some(s) => Ok(s),
        None => {
            let names: Vec<String> = db.list_subjects()?.into_iter().map(|s| s.name).collect();
            bail!(
                "Fach „{name}“ gibt es nicht. Vorhanden: {}",
                if names.is_empty() {
                    "(keine)".into()
                } else {
                    names.join(", ")
                }
            )
        }
    }
}

/// `learnbro items [FACH]`
pub fn items(data_dir: &Path, subject: Option<String>) -> Result<()> {
    let db = open_db(data_dir)?;
    let Some(name) = subject else {
        let subjects = db.list_subjects()?;
        if subjects.is_empty() {
            println!("Noch keine Fächer – zuerst `learnbro import moodle <KURS-ID>` oder `learnbro import file <PFAD> --subject <FACH>`.");
        }
        for s in subjects {
            println!("{}  ({} Einträge)", s.name, db.list_items(&s.id)?.len());
        }
        return Ok(());
    };
    let subject = find_subject(&db, &name)?;
    for i in db.list_items(&subject.id)? {
        if i.kind == ItemKind::Link {
            println!("[link] {}  –  {}", i.title, i.url.as_deref().unwrap_or("?"));
            continue;
        }
        let chunks = db.list_chunks(&i.id)?.len();
        let status = match i.status {
            ItemStatus::Parsed => format!("ausgelesen, {chunks} Textstücke"),
            ItemStatus::New => "heruntergeladen, noch nicht ausgelesen".into(),
            ItemStatus::Skipped => {
                format!("übersprungen: {}", i.skip_reason.as_deref().unwrap_or(""))
            }
            ItemStatus::Error => format!("Fehler: {}", i.skip_reason.as_deref().unwrap_or("")),
        };
        println!("[{}] {}  –  {status}", i.kind, i.title);
    }
    Ok(())
}

/// Sucht einen Eintrag per exaktem Titel oder eindeutigem Teil davon.
pub(crate) fn find_item(db: &Db, subject: &Subject, title: &str) -> Result<Item> {
    let items = db.list_items(&subject.id)?;
    if let Some(i) = items.iter().find(|i| i.title == title) {
        return Ok(i.clone());
    }
    let t = title.to_lowercase();
    let mut hits = items.iter().filter(|i| i.title.to_lowercase().contains(&t));
    match (hits.next(), hits.next()) {
        (Some(i), None) => Ok(i.clone()),
        _ => bail!(
            "Kein eindeutiger Eintrag „{title}“ in {} – siehe `learnbro items {}`",
            subject.name,
            subject.name
        ),
    }
}

/// `learnbro text FACH TITEL`
pub fn text(data_dir: &Path, subject: &str, title: &str) -> Result<()> {
    let db = open_db(data_dir)?;
    let subject = find_subject(&db, subject)?;
    let item = find_item(&db, &subject, title)?;
    let chunks = db.list_chunks(&item.id)?;
    if chunks.is_empty() {
        println!("(kein Text gespeichert, Status: {})", item.status);
    }
    for c in chunks {
        let pages = match (c.page_from, c.page_to) {
            (Some(a), Some(b)) if a == b => format!(", Seite {a}"),
            (Some(a), Some(b)) => format!(", Seiten {a}–{b}"),
            _ => String::new(),
        };
        println!("──── Stück {}{pages} ────\n{}\n", c.ordinal + 1, c.text);
    }
    Ok(())
}

/// `learnbro extract DATEI` – Parser an einer lokalen Datei testen.
pub fn extract(path: &PathBuf) -> Result<()> {
    let pages = import::extract_file(path)
        .with_context(|| format!("{} konnte nicht ausgelesen werden", path.display()))?;
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let chars: usize = pages.iter().map(|p| p.text.chars().count()).sum();
    eprintln!(
        "{} ({}): {} Seite(n), {chars} Zeichen",
        path.display(),
        human_size(size),
        pages.len()
    );
    for p in pages {
        if let Some(n) = p.number {
            println!("──── Seite {n} ────");
        }
        println!("{}", p.text.trim_end());
    }
    Ok(())
}

fn print_preview(p: &import::Preview) {
    println!("Trockenlauf, es wird nichts gespeichert.\n");
    for f in &p.importable {
        let size = f
            .size
            .map(|s| format!("{:.1} MB", s as f64 / (1024.0 * 1024.0)))
            .unwrap_or_else(|| "Text".into());
        println!("  importieren    {}  ({size})", f.title);
    }
    for s in &p.skipped {
        println!("  übersprungen   {}  ({})", s.title, s.reason);
    }
    for i in &p.ignored {
        println!("  ignoriert      {i}");
    }
    println!(
        "\n{} Dateien würden importiert ({:.1} MB), {} übersprungen.",
        p.importable.len(),
        p.total_bytes() as f64 / (1024.0 * 1024.0),
        p.skipped.len()
    );
}
