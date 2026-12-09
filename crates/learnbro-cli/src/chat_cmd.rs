//! `learnbro index FACH` und `learnbro chat FACH [FRAGE]` – Fach-Chat (P6).

use learnbro_core::llm::usage::UsageLog;
use std::io::{BufRead, Write};
use std::path::Path;

use anyhow::{Context, Result};
use learnbro_core::llm::config::{AiConfig, ProviderChoice, Purpose};
use learnbro_core::llm::{ChatMessage, Role};
use learnbro_core::rag::{self, Answer};
use learnbro_core::{paths, Db};

fn open(data_dir: &Path, subject: &str) -> Result<(Db, learnbro_core::model::Subject)> {
    let path = paths::db_path(data_dir);
    let db = Db::open(&path)
        .with_context(|| format!("Datenbank {} konnte nicht geöffnet werden", path.display()))?;
    let s = db
        .subject_by_name(subject)?
        .with_context(|| format!("Fach „{subject}“ gibt es nicht – siehe `learnbro items`"))?;
    Ok((db, s))
}

/// `learnbro index FACH [--rebuild]`
pub fn index(data_dir: &Path, subject: &str, rebuild: bool) -> Result<()> {
    let (mut db, s) = open(data_dir, subject)?;
    let emb = AiConfig::load(data_dir)?.embedder()?;
    let r = rag::index_subject(&mut db, &s, &emb, rebuild, &mut |done, total| {
        eprint!("\r  {done}/{total} Textstücke eingebettet");
        let _ = std::io::stderr().flush();
    })?;
    if r.added > 0 {
        eprintln!();
    }
    println!(
        "{}: {} neu, {} Textstücke im Index ({})",
        s.name, r.added, r.total, r.model
    );
    Ok(())
}

/// Höchstens so viele frühere Fragen/Antworten gehen mit.
const HISTORY_TURNS: usize = 3;

/// `learnbro chat FACH [FRAGE] [--k N]`
pub fn chat(
    data_dir: &Path,
    subject: &str,
    question: Option<String>,
    k: usize,
    ai: Option<ProviderChoice>,
) -> Result<()> {
    let (db, s) = open(data_dir, subject)?;
    let cfg = AiConfig::load(data_dir)?;
    let emb = cfg.embedder()?;
    let log = UsageLog::new();
    let model = crate::ai_cmd::metered_for(&cfg, Purpose::Chat, ai, &log)?;

    let mut history: Vec<ChatMessage> = Vec::new();
    let run = |q: &str, history: &mut Vec<ChatMessage>| -> Result<()> {
        let mut out = std::io::stdout();
        let a = rag::ask(&db, &s, &emb, model.as_ref(), q, history, k, &mut |t| {
            print!("{t}");
            let _ = out.flush();
        });
        log.flush(&db)?;
        let a = a?;
        println!();
        print_sources(&a);
        history.push(ChatMessage::user(q));
        history.push(ChatMessage {
            role: Role::Assistant,
            content: a.text,
        });
        let keep = HISTORY_TURNS * 2;
        if history.len() > keep {
            history.drain(..history.len() - keep);
        }
        Ok(())
    };

    if let Some(q) = question {
        return run(&q, &mut history);
    }
    eprintln!(
        "Fach-Chat {} mit {} – Fragen eingeben, leere Zeile oder Strg+D beendet.",
        s.name,
        model.name()
    );
    let stdin = std::io::stdin();
    loop {
        eprint!("\n> ");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Err(e) = run(line.trim(), &mut history) {
            eprintln!("Fehler: {e:#}");
        }
    }
    Ok(())
}

fn print_sources(a: &Answer) {
    if a.sources.is_empty() {
        return;
    }
    if a.cited.is_empty() {
        println!("\n(Keine Quelle zitiert – Antwort mit Vorsicht genießen.)");
    }
    println!("\nQuellen:");
    for n in &a.cited {
        let h = &a.sources[n - 1];
        let p = rag::pages(h);
        let p = if p.is_empty() {
            String::new()
        } else {
            format!(", {p}")
        };
        println!("  [{n}] {}{p}", h.item_title);
    }
}
