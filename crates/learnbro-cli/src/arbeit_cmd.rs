//! `learnbro arbeit new|list|show` – Arbeiten (Klassenarbeit, Test, Klausur, Prüfung) vorbereiten (#127).

use std::path::Path;

use anyhow::{bail, Result};
use clap::Subcommand;
use learnbro_core::assessment::{self, AssessmentInput, KINDS};
use learnbro_core::plan;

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
    /// Zeigt den Lernplan bis zum Datum (Tage × Themen, schwache Themen zuerst)
    Plan {
        /// Nr. in der Liste
        nr: usize,
        /// Fach der Liste (wie bei `list`)
        subject: Option<String>,
    },
    /// KI-Themensuche: die besten Lernstellen im Material zu den Themen finden und speichern
    Search {
        /// Nr. in der Liste
        nr: usize,
        /// Nur dieses Thema (neu) suchen
        #[arg(long)]
        topic: Option<String>,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
        /// KI nur für diesen Aufruf
        #[arg(long, value_enum)]
        ai: Option<crate::ai_cmd::Choice>,
    },
    /// Foto einer Mitschrift per OCR lesen und als Material der Arbeit speichern
    Photo {
        /// Nr. in der Liste
        nr: usize,
        /// Bilddatei (png, jpg, jpeg, tif, tiff, bmp)
        path: std::path::PathBuf,
        /// Titel des Materials
        #[arg(long, default_value = "")]
        title: String,
        /// Nur den erkannten Text zeigen, nichts speichern
        #[arg(long)]
        dry_run: bool,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
    },
    /// Erzeugt aus den Themen eine Probearbeit (Übungsblatt mit Zeitlimit)
    Probe {
        /// Nr. in der Liste
        nr: usize,
        /// Anzahl Aufgaben (1–15)
        #[arg(long, short = 'n', default_value_t = 8)]
        count: usize,
        /// Aufgabentypen, mit Komma getrennt (Standard: gemischt)
        #[arg(long = "type", value_enum, value_delimiter = ',')]
        types: Vec<crate::task_cmd::TypeArg>,
        /// Schwierigkeit
        #[arg(long, value_enum, default_value = "mittel")]
        difficulty: crate::task_cmd::DifficultyArg,
        /// Zeitlimit in Minuten (0 = ohne)
        #[arg(long, default_value_t = 45)]
        minutes: i64,
        /// Gewünschte Gesamtpunkte (Richtwert für die KI)
        #[arg(long)]
        points: Option<u32>,
        /// Ohne Kritik durch das Modell
        #[arg(long)]
        no_critic: bool,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
        /// KI nur für diesen Aufruf
        #[arg(long, value_enum)]
        ai: Option<crate::ai_cmd::Choice>,
    },
    /// Zeigt die Fortschritts-Ampel je Thema (Schätzung aus Karten- und Prüfungsantworten)
    Ampel {
        /// Nr. in der Liste
        nr: usize,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
    },
    /// Zeigt die gespeicherten Lernstellen einer Arbeit mit Quellen
    Spots {
        /// Nr. in der Liste
        nr: usize,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
    },
    /// Hakt ein Thema ab (oder mit --undo wieder auf)
    Done {
        /// Nr. in der Liste
        nr: usize,
        /// Thema, wie bei der Arbeit eingetragen
        topic: String,
        /// Wieder als offen markieren
        #[arg(long)]
        undo: bool,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
    },
    /// Trägt Note/Ergebnis und Notizen nach der Arbeit ein
    Result {
        /// Nr. in der Liste
        nr: usize,
        /// Note oder Ergebnis, z. B. „2“ oder „78 %“
        #[arg(long)]
        grade: Option<String>,
        /// Notizen: was lief gut, was nicht
        #[arg(long, default_value = "")]
        notes: String,
        /// Fach der Liste (wie bei `list`)
        #[arg(long)]
        subject: Option<String>,
    },
}

fn pick(
    db: &learnbro_core::db::Db,
    nr: usize,
    subject: Option<&str>,
) -> Result<assessment::Assessment> {
    let sid = subject
        .map(|s| find_subject(db, s))
        .transpose()?
        .map(|s| s.id);
    let list = db.assessment_list(sid.as_deref())?;
    match nr.checked_sub(1).and_then(|i| list.into_iter().nth(i)) {
        Some(a) => Ok(a),
        None => bail!("Keine Arbeit Nr. {nr} (siehe `learnbro arbeit list`)"),
    }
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
            if !a.done_topics.is_empty() {
                println!("Abgehakt: {}", a.done_topics.join(", "));
            }
            if let Some(g) = &a.grade {
                println!("Ergebnis: {g}");
            }
            if !a.result_notes.is_empty() {
                println!("Notizen danach: {}", a.result_notes);
            }
        }
        ArbeitCommand::Plan { nr, subject } => {
            let a = pick(&db, nr, subject.as_deref())?;
            let analysis = learnbro_core::weakness::analyze_subject(&db, &a.subject_id)?;
            let today = today_days();
            let p = plan::for_assessment(&a, &analysis, today)?;
            println!("{} – {}", a.title, countdown(&a.due_date));
            if a.due_date.is_none() {
                println!(
                    "Ohne Datum gibt es keinen Plan. Datum eintragen, dann erscheint er hier."
                );
            } else if p.no_time && p.open_topics > 0 {
                println!(
                    "Kein Lerntag mehr übrig, {} Themen sind offen. Heute am besten die schwächsten wiederholen.",
                    p.open_topics
                );
            } else if p.open_topics == 0 {
                println!("Alle Themen abgehakt.");
            }
            for d in &p.days {
                let list: Vec<String> = d
                    .entries
                    .iter()
                    .map(|e| match e.phase {
                        plan::Phase::Learn => e.topic.clone(),
                        plan::Phase::Review => format!("{} (wiederholen)", e.topic),
                    })
                    .collect();
                println!(
                    "{} {}: {}",
                    if d.offset == 0 { "▶" } else { " " },
                    assessment::format_date(today + d.offset),
                    list.join(", ")
                );
            }
            if let Some(d) = a
                .due_date
                .as_deref()
                .and_then(|d| assessment::days_until(d, today).ok())
            {
                if let Some(note) = plan::pace_note(&p, d) {
                    println!("{note}");
                }
            }
            println!("(Schätzung: Die Verteilung ist ein Vorschlag, kein Muss.)");
        }
        ArbeitCommand::Search {
            nr,
            topic,
            subject,
            ai,
        } => {
            let a = pick(&db, nr, subject.as_deref())?;
            drop(db);
            let mut on_step = |step: &'static str| {
                eprintln!(
                    "{}",
                    match step {
                        "draft" => "Entwurf schreiben …",
                        "critique" => "Gegen die Quellen prüfen …",
                        _ => "Überarbeiten …",
                    }
                )
            };
            let made = learnbro_core::assistant::find_study_spots(
                data_dir,
                &a.id,
                topic.as_deref(),
                ai.map(Into::into),
                &mut on_step,
            )?;
            println!(
                "{} Empfehlungen gespeichert, {} Themen ohne Material. KI: {}",
                made.recommendations, made.gaps, made.model
            );
            for d in &made.dropped {
                println!("  verworfen: {d}");
            }
        }
        ArbeitCommand::Photo {
            nr,
            path,
            title,
            dry_run,
            subject,
        } => {
            let a = pick(&db, nr, subject.as_deref())?;
            let r = learnbro_core::import::photo::recognize(
                &path,
                &learnbro_core::parse::ocr::TesseractCli::default(),
                learnbro_core::import::photo::MAX_PHOTO_BYTES,
            )?;
            println!("{}\n", r.text);
            if let Some(w) = &r.warning {
                println!("Hinweis: {w}");
            }
            if dry_run {
                println!("(Trockenlauf, nichts gespeichert)");
            } else {
                let title = if title.is_empty() {
                    path.file_stem()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                } else {
                    title
                };
                learnbro_core::import::photo::save(&mut db, &a.id, &title, &r.text)?;
                println!("Gespeichert als Material der Arbeit „{}“.", a.title);
            }
        }
        ArbeitCommand::Probe {
            nr,
            count,
            types,
            difficulty,
            minutes,
            points,
            no_critic,
            subject,
            ai,
        } => {
            let a = pick(&db, nr, subject.as_deref())?;
            drop(db);
            let opts = learnbro_core::probe::ProbeOptions {
                count,
                types: types.into_iter().map(Into::into).collect(),
                difficulty: difficulty.into(),
                time_limit_minutes: (minutes > 0).then_some(minutes),
                total_points: points,
                critic: !no_critic,
            };
            let mut on_step = |step: &'static str| {
                eprintln!(
                    "{}",
                    match step {
                        "draft" => "Entwurf schreiben …",
                        "critique" => "Gegen die Quellen prüfen …",
                        _ => "Überarbeiten …",
                    }
                )
            };
            let made = learnbro_core::assistant::make_probe(
                data_dir,
                &a.id,
                &opts,
                ai.map(Into::into),
                &mut on_step,
            )?;
            println!(
                "{}: {} Aufgaben, {}. KI: {}. Durchspielen in der App unter „Üben“.",
                made.title,
                made.questions,
                made.time_limit_minutes
                    .map_or("ohne Zeitlimit".to_string(), |m| format!("{m} Minuten")),
                made.model
            );
            for d in &made.dropped {
                println!("  verworfen: {d}");
            }
        }
        ArbeitCommand::Ampel { nr, subject } => {
            let a = pick(&db, nr, subject.as_deref())?;
            for l in learnbro_core::ampel::for_assessment(&db, &a.id)? {
                let sym = match l.light {
                    learnbro_core::ampel::Light::Green => "✓",
                    learnbro_core::ampel::Light::Yellow => "▲",
                    learnbro_core::ampel::Light::Red => "✖",
                    learnbro_core::ampel::Light::Gray => "○",
                };
                println!(
                    "{sym} {:<24} {} – {}",
                    l.topic,
                    l.light.label(),
                    l.explanation
                );
            }
        }
        ArbeitCommand::Spots { nr, subject } => {
            let a = pick(&db, nr, subject.as_deref())?;
            let hits = db.topic_hits_list(&a.id)?;
            let gaps = db.topic_gaps_list(&a.id)?;
            if hits.is_empty() && gaps.is_empty() {
                println!("Noch keine Suche. Starten mit `learnbro arbeit search {nr}`.");
            }
            for h in &hits {
                let src = learnbro_core::study::source_labels(&db, &h.chunk_ids)?.join("; ");
                println!(
                    "[{}] {}{} – {} ({src}) · KI: {}",
                    h.priority.label(),
                    h.topic,
                    if h.done { " ✓" } else { "" },
                    h.reason,
                    h.model
                );
            }
            for g in &gaps {
                println!("[Lücke] {} – {}", g.topic, g.hint);
            }
        }
        ArbeitCommand::Done {
            nr,
            topic,
            undo,
            subject,
        } => {
            let a = pick(&db, nr, subject.as_deref())?;
            db.assessment_set_topic_done(&a.id, &topic, !undo)?;
            println!(
                "{} „{}“.",
                if undo { "Wieder offen:" } else { "Abgehakt:" },
                topic.trim()
            );
        }
        ArbeitCommand::Result {
            nr,
            grade,
            notes,
            subject,
        } => {
            let a = pick(&db, nr, subject.as_deref())?;
            db.assessment_set_result(&a.id, grade.as_deref(), &notes)?;
            println!("Gespeichert, Status „geschrieben“.");
        }
    }
    Ok(())
}
