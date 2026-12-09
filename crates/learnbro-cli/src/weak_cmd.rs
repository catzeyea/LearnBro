//! `learnbro weak FACH` – Schwachstellen aus dem ReviewLog (#27).

use std::path::Path;

use anyhow::Result;
use learnbro_core::weakness::{self, Topic};

use crate::import_cmd::{find_subject, open_db};

pub fn run(data_dir: &Path, subject: &str) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = find_subject(&db, subject)?;
    let a = weakness::analyze_subject(&db, &s.id)?;
    if a.weak.is_empty() && a.fine.is_empty() && a.too_few.is_empty() {
        println!(
            "Noch keine Antworten in {} – erst Karten lernen (`learnbro card new {}`).",
            s.name, s.name
        );
        return Ok(());
    }
    let line = |t: &Topic| {
        let sec = t
            .stats
            .section
            .as_deref()
            .map(|x| format!(" [{x}]"))
            .unwrap_or_default();
        format!(
            "{}{sec}: {} von {} Antworten verfehlt ({:.0} %)",
            t.stats.title,
            t.stats.failures,
            t.stats.reviews,
            100.0 * t.failure_rate
        )
    };
    if a.weak.is_empty() {
        println!("Keine auffällige Schwachstelle in {}.", s.name);
    } else {
        println!(
            "Das solltest du vor der Prüfung nochmal machen ({}):\n",
            s.name
        );
        for t in &a.weak {
            println!("  - {}", line(t));
            println!(
                "      Lernzettel:  learnbro sheet new {} --item \"{}\" --length kurz",
                s.name, t.stats.title
            );
            println!(
                "      Aufgaben:    learnbro task new {} --item \"{}\"",
                s.name, t.stats.title
            );
        }
    }
    if !a.fine.is_empty() {
        println!("\nSitzt (genug Antworten, wenig Fehler):");
        for t in &a.fine {
            println!("  - {}", line(t));
        }
    }
    if !a.too_few.is_empty() {
        println!(
            "\nNoch zu wenig Antworten für eine Aussage (unter {}): {}",
            weakness::MIN_REVIEWS,
            a.too_few
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    Ok(())
}
