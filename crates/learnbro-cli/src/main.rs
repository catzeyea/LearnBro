//! `learnbro` – Kommandozeile über learnbro-core.
//!
//! CLI-Parsing mit clap (Derive-API): https://docs.rs/clap
//! Logging mit tracing-subscriber, Level über `RUST_LOG` (Standard: info)
//! oder `-v`/`-vv`.

mod ai_cmd;
mod arbeit_cmd;
mod card_cmd;
mod chat_cmd;
mod flag_cmd;
mod import_cmd;
mod moodle_cmd;
mod package_cmd;
mod pruefung_cmd;
mod send_cmd;
mod sheet_cmd;
mod sync_cmd;
mod task_cmd;
mod teams_cmd;
mod weak_cmd;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use learnbro_core::{paths, Db};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "learnbro",
    version,
    about = "LearnBro – Lernmaterial holen und daraus lernen"
)]
struct Cli {
    /// Mehr Ausgabe (-v = debug, -vv = trace)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,

    /// Datenordner (Standard: LEARNBRO_DATA_DIR oder ~/.local/share/learnbro)
    #[arg(long, global = true, value_name = "PFAD")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Zeigt Versions- und Build-Infos
    Info,
    /// Lernpaket fürs Handy erzeugen und prüfen
    #[command(subcommand)]
    Package(package_cmd::PackageCommand),
    /// Zeigt per USB (adb) erreichbare Handys
    Devices {
        /// Pfad zu adb (Standard: adb aus dem PATH)
        #[arg(long)]
        adb: Option<String>,
    },
    /// Schickt eine Lernpaket-Datei per USB (adb push) aufs Handy
    Send {
        /// Paketdatei (Name nur aus Buchstaben, Ziffern, . _ -)
        file: PathBuf,
        /// Pfad zu adb (Standard: adb aus dem PATH)
        #[arg(long)]
        adb: Option<String>,
    },
    /// Lokale Datenbank
    #[command(subcommand)]
    Db(DbCommand),
    /// Moodle (nur lesender Zugriff)
    #[command(subcommand)]
    Moodle(moodle_cmd::MoodleCommand),
    /// Microsoft Teams (nur lesend, über Microsoft Graph)
    #[command(subcommand)]
    Teams(teams_cmd::TeamsCommand),
    /// Material importieren (Dateien holen und Text auslesen)
    #[command(subcommand)]
    Import(import_cmd::ImportCommand),
    /// KI einrichten und testen (Ollama lokal oder Claude-API)
    #[command(subcommand)]
    Ai(ai_cmd::AiCommand),
    /// Baut den Suchindex eines Fachs (Embeddings über Ollama), nur Neues
    Index {
        /// Fach, z.B. LF7
        subject: String,
        /// Index komplett neu berechnen
        #[arg(long)]
        rebuild: bool,
    },
    /// Fach-Chat: beantwortet Fragen nur mit dem Material des Fachs, mit Quellen
    Chat {
        /// Fach, z.B. LF7
        subject: String,
        /// Frage (ohne: fortlaufender Chat)
        question: Option<String>,
        /// Anzahl Quellen pro Frage
        #[arg(long, default_value_t = learnbro_core::rag::DEFAULT_K)]
        k: usize,
        /// KI nur für diesen Aufruf (sonst `ai use … --for chat` bzw. Standard)
        #[arg(long, value_enum)]
        ai: Option<ai_cmd::Choice>,
    },
    /// Schwachstellen: welche Themen zuletzt oft verfehlt wurden (aus dem ReviewLog)
    Weak {
        /// Fach, z.B. LF7
        subject: String,
    },
    /// Lernzettel erstellen, auflisten und anzeigen (nur aus dem Material, mit Quellen)
    #[command(subcommand)]
    Sheet(sheet_cmd::SheetCommand),
    /// Übungsaufgaben erstellen, auflisten und anzeigen (MC, Freitext, Rechnen, Fall)
    #[command(subcommand)]
    Task(task_cmd::TaskCommand),
    /// Lernkarten erstellen und anzeigen (eine Info pro Karte, mit Quelle)
    #[command(subcommand)]
    Card(card_cmd::CardCommand),
    /// „Fehlerhaft“-Meldungen für Aufgaben, Karten und Lernzettel-Abschnitte
    #[command(subcommand)]
    Flag(flag_cmd::FlagCommand),
    /// Arbeiten (Klassenarbeit, Test, Klausur, Prüfung) mit Themen und Datum vorbereiten
    #[command(subcommand)]
    Arbeit(arbeit_cmd::ArbeitCommand),
    /// Zeigt Fächer bzw. die Einträge eines Fachs mit Status
    Items {
        /// Fach, z.B. LF7 (ohne Angabe: alle Fächer)
        subject: Option<String>,
    },
    /// Zeigt den gespeicherten Text eines Eintrags
    Text {
        /// Fach, z.B. LF7
        subject: String,
        /// Titel bzw. Dateiname (oder ein eindeutiger Teil davon)
        title: String,
    },
    /// Prüfung aus einer hochgeladenen IHK-Vorlage neu erstellen und im Prüfungsmodus lösen
    #[command(subcommand)]
    Exam(pruefung_cmd::ExamCommand),
    /// Liest eine lokale Datei aus (Parser testen, ohne Datenbank)
    Extract {
        /// Pfad zur Datei (pdf, docx, txt, md)
        path: PathBuf,
    },
    /// Prüft Moodle-Kurse auf neue/geänderte Dateien (ohne Download; `--apply` importiert)
    Sync {
        /// Nur dieses Fach (Standard: alle mit Moodle-Kurs)
        subject: Option<String>,
        /// Neues und Geändertes gleich importieren
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Subcommand)]
enum DbCommand {
    /// Legt die Datenbank an bzw. migriert sie und zeigt den Pfad
    Init,
}

fn init_logging(verbose: u8) {
    let default = match verbose {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            // {:#} zeigt die Kontext-Kette in einer Zeile, ohne Backtrace.
            eprintln!("Fehler: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.verbose);
    let data_dir = || paths::data_dir(cli.data_dir.as_deref());

    match cli.command {
        Some(Command::Info) => {
            println!("learnbro {}", learnbro_core::VERSION);
        }
        Some(Command::Db(DbCommand::Init)) => {
            let path = paths::db_path(&data_dir()?);
            let db = Db::open(&path).with_context(|| {
                format!("Datenbank {} konnte nicht geöffnet werden", path.display())
            })?;
            println!("Datenbank:      {}", path.display());
            println!("Schema-Version: {}", db.schema_version()?);
            println!("sqlite-vec:     {}", db.vec_version()?);
        }
        Some(Command::Package(cmd)) => package_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Devices { adb }) => send_cmd::devices(adb.as_deref())?,
        Some(Command::Send { file, adb }) => send_cmd::send(&file, adb.as_deref())?,
        Some(Command::Moodle(cmd)) => moodle_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Teams(cmd)) => teams_cmd::run(cmd)?,
        Some(Command::Import(cmd)) => import_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Ai(cmd)) => ai_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Index { subject, rebuild }) => {
            chat_cmd::index(&data_dir()?, &subject, rebuild)?
        }
        Some(Command::Chat {
            subject,
            question,
            k,
            ai,
        }) => chat_cmd::chat(&data_dir()?, &subject, question, k, ai.map(Into::into))?,
        Some(Command::Weak { subject }) => weak_cmd::run(&data_dir()?, &subject)?,
        Some(Command::Sheet(cmd)) => sheet_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Task(cmd)) => task_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Arbeit(cmd)) => arbeit_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Card(cmd)) => card_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Flag(cmd)) => flag_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Items { subject }) => import_cmd::items(&data_dir()?, subject)?,
        Some(Command::Text { subject, title }) => import_cmd::text(&data_dir()?, &subject, &title)?,
        Some(Command::Exam(cmd)) => pruefung_cmd::run(cmd, &data_dir()?)?,
        Some(Command::Extract { path }) => import_cmd::extract(&path)?,
        Some(Command::Sync { subject, apply }) => sync_cmd::run(&data_dir()?, subject, apply)?,
        None => {
            tracing::info!("Kein Befehl angegeben. Siehe `learnbro --help`.");
        }
    }
    Ok(())
}
