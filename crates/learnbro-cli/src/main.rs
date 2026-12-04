//! `learnbro` – Kommandozeile über learnbro-core.
//!
//! CLI-Parsing mit clap (Derive-API): https://docs.rs/clap
//! Logging mit tracing-subscriber, Level über `RUST_LOG` (Standard: info)
//! oder `-v`/`-vv`.

use anyhow::Result;
use clap::{Parser, Subcommand};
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

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Zeigt Versions- und Build-Infos
    Info,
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

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.verbose);

    match cli.command {
        Some(Command::Info) => {
            println!("learnbro {}", learnbro_core::VERSION);
        }
        None => {
            tracing::info!("Noch keine Befehle außer `info`. Siehe `learnbro --help`.");
        }
    }
    Ok(())
}
