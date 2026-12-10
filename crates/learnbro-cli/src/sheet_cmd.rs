//! `learnbro sheet new|list|show` – Lernzettel (P7).

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::llm::config::{AiConfig, Purpose};
use learnbro_core::llm::Models;
use learnbro_core::sheet::{self, Length, Scope, Step, Style};

use crate::ai_cmd::{generator_models, Choice};
use crate::import_cmd::{find_item, find_subject, open_db};
use learnbro_core::llm::usage::UsageLog;

#[derive(Subcommand)]
pub enum SheetCommand {
    /// Erstellt einen Lernzettel aus dem Material eines Fachs
    New {
        /// Fach, z.B. LF7
        subject: String,
        /// Thema – nimmt die passendsten Textstücke (Fach muss indexiert sein)
        #[arg(long, conflicts_with = "item")]
        topic: Option<String>,
        /// Nur aus einem Eintrag (Titel oder eindeutiger Teil davon)
        #[arg(long, value_name = "TITEL")]
        item: Option<String>,
        /// Umfang
        #[arg(long, value_enum, default_value_t = LengthArg::Normal)]
        length: LengthArg,
        /// Format: standard, glossar, cheatsheet, uebersicht (Mindmap), vergleich, einsteiger
        #[arg(long, value_enum, default_value_t = StyleArg::Standard)]
        style: StyleArg,
        /// Ohne Kritik- und Überarbeitungsschritt (schneller, weniger gründlich)
        #[arg(long)]
        no_critic: bool,
        /// Anzahl Textstücke bei --topic
        #[arg(long, default_value_t = 12)]
        k: usize,
        /// KI nur für diesen Aufruf (sonst `ai use … --for sheet` bzw. Standard)
        #[arg(long, value_enum)]
        ai: Option<Choice>,
        /// Zusätzlich als Markdown-Datei speichern
        #[arg(long, value_name = "DATEI")]
        out: Option<PathBuf>,
    },
    /// Zeigt die Lernzettel eines Fachs (neueste zuerst)
    List {
        /// Fach, z.B. LF7
        subject: String,
    },
    /// Zeigt einen Lernzettel als Markdown
    Show {
        /// Fach, z.B. LF7
        subject: String,
        /// Nummer aus `learnbro sheet list` (Standard: 1 = neuester)
        #[arg(default_value_t = 1)]
        nr: usize,
        /// In eine Datei schreiben statt anzeigen
        #[arg(long, value_name = "DATEI")]
        out: Option<PathBuf>,
        /// Format: `md` (Markdown) oder `html` (Druckansicht A4, im Browser als PDF speichern)
        #[arg(long, value_enum, default_value_t = FormatArg::Md)]
        format: FormatArg,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum FormatArg {
    Md,
    Html,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum StyleArg {
    Standard,
    Glossar,
    Cheatsheet,
    Uebersicht,
    Vergleich,
    Einsteiger,
}

impl From<StyleArg> for Style {
    fn from(s: StyleArg) -> Self {
        match s {
            StyleArg::Standard => Style::Standard,
            StyleArg::Glossar => Style::Glossary,
            StyleArg::Cheatsheet => Style::CheatSheet,
            StyleArg::Uebersicht => Style::Mindmap,
            StyleArg::Vergleich => Style::Comparison,
            StyleArg::Einsteiger => Style::Beginner,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum LengthArg {
    Kurz,
    Normal,
    Ausfuehrlich,
}

impl From<LengthArg> for Length {
    fn from(l: LengthArg) -> Self {
        match l {
            LengthArg::Kurz => Length::Short,
            LengthArg::Normal => Length::Normal,
            LengthArg::Ausfuehrlich => Length::Long,
        }
    }
}

pub fn run(cmd: SheetCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        SheetCommand::New {
            subject,
            topic,
            item,
            length,
            style,
            no_critic,
            k,
            ai,
            out,
        } => new(
            data_dir,
            &subject,
            topic.as_deref(),
            item.as_deref(),
            length.into(),
            style.into(),
            !no_critic,
            k,
            ai,
            out,
        ),
        SheetCommand::List { subject } => list(data_dir, &subject),
        SheetCommand::Show {
            subject,
            nr,
            out,
            format,
        } => show(data_dir, &subject, nr, out, format),
    }
}

#[allow(clippy::too_many_arguments)]
fn new(
    data_dir: &Path,
    subject: &str,
    topic: Option<&str>,
    item: Option<&str>,
    length: Length,
    style: Style,
    critic: bool,
    k: usize,
    ai: Option<Choice>,
    out: Option<PathBuf>,
) -> Result<()> {
    let mut db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (model, critic_model) = generator_models(&cfg, Purpose::Sheet, ai, critic, &log)?;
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

    eprintln!("{} für {} mit {} …", style.label(), s.name, models.label());
    let g = sheet::generate_styled(
        &mut db,
        &s,
        models,
        &scope,
        topic,
        length,
        style,
        critic,
        &mut |step| {
            let msg = match step {
                Step::Draft => "  1/3 Entwurf schreiben",
                Step::Critique => "  2/3 gegen die Quellen prüfen",
                Step::Revise => "  3/3 überarbeiten",
            };
            eprintln!("{msg}");
        },
    );
    log.flush(&db)?;
    let g = g?;
    if !g.problems.is_empty() {
        let n = g.problems.len();
        let word = if n == 1 { "Punkt" } else { "Punkte" };
        eprintln!("  Kritik ({n} {word}) eingearbeitet.");
    }
    if !g.dropped.is_empty() {
        eprintln!(
            "  Verworfen (keine gültige Quelle): {}",
            g.dropped.join(", ")
        );
    }
    let md = sheet::to_markdown(&db, &g.sheet)?;
    output(&md, out)
}

fn list(data_dir: &Path, subject: &str) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let sheets = db.list_study_sheets(&s.id)?;
    if sheets.is_empty() {
        println!(
            "Noch keine Lernzettel in {} – `learnbro sheet new {}`",
            s.name, s.name
        );
    }
    for (i, (_, title, created, stale)) in sheets.iter().enumerate() {
        let stale = if *stale {
            "  (veraltet: Material hat sich geändert)"
        } else {
            ""
        };
        println!("{:>3}. {title}  –  {}{stale}", i + 1, ago(*created));
    }
    Ok(())
}

fn show(
    data_dir: &Path,
    subject: &str,
    nr: usize,
    out: Option<PathBuf>,
    format: FormatArg,
) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let sheets = db.list_study_sheets(&s.id)?;
    let Some((id, ..)) = nr.checked_sub(1).and_then(|i| sheets.get(i)) else {
        bail!(
            "Lernzettel Nr. {nr} gibt es nicht – siehe `learnbro sheet list {}`",
            s.name
        );
    };
    let sheet = db
        .get_study_sheet(id)?
        .context("Lernzettel nicht gefunden")?;
    let text = match format {
        FormatArg::Md => sheet::to_markdown(&db, &sheet)?,
        FormatArg::Html => sheet::html::to_html(&db, &sheet)?,
    };
    output(&text, out)
}

pub(crate) fn output(md: &str, out: Option<PathBuf>) -> Result<()> {
    match out {
        Some(p) => {
            std::fs::write(&p, md)
                .with_context(|| format!("{} konnte nicht geschrieben werden", p.display()))?;
            eprintln!("Gespeichert: {}", p.display());
        }
        None => {
            let mut o = std::io::stdout();
            o.write_all(md.as_bytes())?;
            o.flush()?;
        }
    }
    Ok(())
}

/// Grobe Altersangabe, z.B. „vor 3 Std.“.
pub(crate) fn ago(ts: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let d = (now - ts).max(0);
    match d {
        0..=59 => "gerade eben".into(),
        60..=3599 => format!("vor {} Min.", d / 60),
        3600..=86_399 => format!("vor {} Std.", d / 3600),
        _ => format!("vor {} Tagen", d / 86_400),
    }
}
