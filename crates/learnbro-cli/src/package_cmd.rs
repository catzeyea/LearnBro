//! `learnbro package …` – Lernpaket `learnbro.package` v1 erzeugen und prüfen (#29).

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::package;

use crate::import_cmd::{find_subject, open_db};

#[derive(Subcommand)]
pub enum PackageCommand {
    /// Erzeugt ein Lernpaket aus einem oder mehreren Fächern
    Export {
        /// Fächer, z.B. LF7
        #[arg(required = true)]
        subjects: Vec<String>,
        /// Zieldatei (Standard: <Fach>.learnbro.json im aktuellen Ordner)
        #[arg(long)]
        out: Option<PathBuf>,
        /// Vorhandene Datei überschreiben
        #[arg(long)]
        force: bool,
    },
    /// Prüft eine Paketdatei streng (Format, Version, Felder, Quellen)
    Check { file: PathBuf },
}

pub fn run(cmd: PackageCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        PackageCommand::Export {
            subjects,
            out,
            force,
        } => export(data_dir, &subjects, out, force),
        PackageCommand::Check { file } => check(&file),
    }
}

fn export(data_dir: &Path, names: &[String], out: Option<PathBuf>, force: bool) -> Result<()> {
    let db = open_db(data_dir)?;
    let subjects = names
        .iter()
        .map(|n| find_subject(&db, n))
        .collect::<Result<Vec<_>>>()?;
    let path = out.unwrap_or_else(|| {
        // Nur Zeichen, die `learnbro send` akzeptiert.
        let base: String = subjects
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join("-")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        PathBuf::from(format!("{base}.learnbro.json"))
    });
    if path.exists() && !force {
        bail!("{} gibt es schon (überschreiben: --force)", path.display());
    }
    let pkg = package::export(&db, &subjects)?;
    // Zur Sicherheit mit demselben strengen Leser prüfen wie die App.
    let json = pkg.to_json()?;
    package::parse(&json).context("erzeugtes Paket ist nicht gültig")?;
    std::fs::write(&path, json).with_context(|| format!("{} schreiben", path.display()))?;
    println!(
        "{}: {} Aufgaben, {} Übungsblätter, {} Karten, {} Lernzettel, {} Quellen-Chunks",
        path.display(),
        pkg.questions.len(),
        pkg.exams.len(),
        pkg.cards.len(),
        pkg.study_sheets.len(),
        pkg.chunks.len()
    );
    println!("Aufs Handy: learnbro send {}", path.display());
    Ok(())
}

fn check(file: &Path) -> Result<()> {
    let json =
        std::fs::read_to_string(file).with_context(|| format!("{} lesen", file.display()))?;
    let pkg = package::parse(&json)?;
    println!(
        "OK: learnbro.package v{}, {} Fächer, {} Aufgaben, {} Karten, {} Lernzettel",
        pkg.version,
        pkg.subjects.len(),
        pkg.questions.len(),
        pkg.cards.len(),
        pkg.study_sheets.len()
    );
    Ok(())
}
