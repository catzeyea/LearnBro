//! `learnbro card new|list` – Lernkarten (#25).

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::cards::{self, CardType, Difficulty, Options, Step};
use learnbro_core::llm::config::{AiConfig, Purpose};
use learnbro_core::llm::usage::UsageLog;
use learnbro_core::llm::Models;
use learnbro_core::sheet::Scope;

use crate::ai_cmd::{generator_models, Choice};
use crate::import_cmd::{find_item, find_subject, open_db};
use crate::sheet_cmd::output;

#[derive(Subcommand)]
pub enum CardCommand {
    /// Erzeugt Karten aus dem Material oder einem Lernzettel (jede Karte mit Quelle)
    New {
        /// Fach, z.B. LF7
        subject: String,
        /// Thema – nimmt die passendsten Textstücke (Fach muss indexiert sein)
        #[arg(long, conflicts_with_all = ["item", "sheet"])]
        topic: Option<String>,
        /// Nur aus einem Eintrag (Titel oder eindeutiger Teil davon)
        #[arg(long, value_name = "TITEL", conflicts_with = "sheet")]
        item: Option<String>,
        /// Aus einem Lernzettel (Nr. aus `learnbro sheet list`)
        #[arg(long, value_name = "NR")]
        sheet: Option<usize>,
        /// Höchstzahl Karten (1–30)
        #[arg(long, short = 'n', default_value_t = 10)]
        count: usize,
        /// Schwierigkeit: basic (Grundlagen), standard, exam (Prüfungsniveau)
        #[arg(long, default_value = "standard", value_parser = ["basic", "standard", "exam"])]
        difficulty: String,
        /// Kartentyp: mixed (gemischt), qa (Frage–Antwort), cloze (Lückentext), definition (Begriff–Definition)
        #[arg(long = "type", default_value = "mixed", value_parser = ["mixed", "qa", "cloze", "definition"])]
        card_type: String,
        /// Ohne Kritik durch das Modell (Prüfung per Code bleibt)
        #[arg(long)]
        no_critic: bool,
        /// Anzahl Textstücke bei --topic
        #[arg(long, default_value_t = 12)]
        k: usize,
        /// KI nur für diesen Aufruf (sonst `ai use … --for task` bzw. Standard)
        #[arg(long, value_enum)]
        ai: Option<Choice>,
    },
    /// Zeigt die Karten eines Fachs mit Quellen
    List {
        /// Fach, z.B. LF7
        subject: String,
        /// In eine Markdown-Datei schreiben statt anzeigen
        #[arg(long, value_name = "DATEI")]
        out: Option<PathBuf>,
    },
}

pub fn run(cmd: CardCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        CardCommand::New {
            subject,
            topic,
            item,
            sheet,
            count,
            difficulty,
            card_type,
            no_critic,
            k,
            ai,
        } => new(
            data_dir,
            &subject,
            topic.as_deref(),
            item.as_deref(),
            sheet,
            count,
            (&difficulty, &card_type),
            !no_critic,
            k,
            ai,
        ),
        CardCommand::List { subject, out } => list(data_dir, &subject, out),
    }
}

#[allow(clippy::too_many_arguments)]
fn new(
    data_dir: &Path,
    subject: &str,
    topic: Option<&str>,
    item: Option<&str>,
    sheet_nr: Option<usize>,
    count: usize,
    (difficulty, card_type): (&str, &str),
    critic: bool,
    k: usize,
    ai: Option<Choice>,
) -> Result<()> {
    let mut db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (model, critic_model) = generator_models(&cfg, Purpose::Task, ai, critic, &log)?;
    let models = Models::with_critic(model.as_ref(), critic_model.as_deref());
    let mut opts = Options {
        count,
        difficulty: Difficulty::parse(difficulty)?,
        card_type: CardType::parse(card_type)?,
        critic,
        focus: topic,
        hint: None,
    };
    let mut on_step = |step| {
        eprintln!(
            "{}",
            match step {
                Step::Draft => "  Entwurf schreiben",
                Step::Critique => "  gegen die Quellen prüfen",
                Step::Revise => "  überarbeiten",
            }
        )
    };
    eprintln!("Karten für {} mit {} …", s.name, models.label());
    let g = if let Some(nr) = sheet_nr {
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
        let (sources, hint) = cards::sources_of_sheet(&db, &sheet)?;
        opts.hint = Some(hint);
        opts.focus = Some(&sheet.title);
        cards::generate_from_sources(&mut db, &s, models, sources, &opts, &mut on_step)
    } else {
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
        cards::generate(&mut db, &s, models, &scope, &opts, &mut on_step)
    };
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
    eprintln!(
        "  {} Karten gespeichert. Ansehen: `learnbro card list {}`",
        g.cards.len(),
        s.name
    );
    output(&cards::to_markdown(&db, &g.cards)?, None)
}

fn list(data_dir: &Path, subject: &str, out: Option<PathBuf>) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let all = db.list_cards(&s.id)?;
    if all.is_empty() {
        println!(
            "Noch keine Karten in {} – `learnbro card new {}`",
            s.name, s.name
        );
        return Ok(());
    }
    output(&cards::to_markdown(&db, &all)?, out)
}
