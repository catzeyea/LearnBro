//! Probearbeit aus den Themen einer Arbeit (#140): ein Übungsblatt mit Zeitlimit, erzeugt über die
//! vorhandene Pipeline [`crate::exercise`] (Entwurf → Prüfung per Code → Kritik → Überarbeitung,
//! jede Aufgabe mit Quelle, Rechenaufgaben werden nachgerechnet).
//!
//! Das Blatt ist ein normales Übungsblatt und wird wie in „Üben“ durchgespielt und nach dem
//! (üblichen, ungeprüften) IHK-Schlüssel benotet. Die Zuordnung zur Arbeit steht in
//! `assessment_exams`. Weil jede Aufgabe ihre Quell-Chunks hat, fließt das Ergebnis über die
//! Lernstellen der Themensuche in die Ampel (#141) ein.

use crate::assessment::Assessment;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::exercise::{self, Extra, Generated, Step};
use crate::llm::{self, Embedder, Models};
use crate::model::{Difficulty, QuestionType, Subject};
use crate::sheet::Source;

/// Einstellungen der Probearbeit.
#[derive(Debug, Clone)]
pub struct ProbeOptions {
    /// Anzahl Aufgaben (1 bis [`exercise::MAX_COUNT`]).
    pub count: usize,
    /// Aufgabenmix: erlaubte Typen (leer = gemischt).
    pub types: Vec<QuestionType>,
    pub difficulty: Difficulty,
    /// Zeitlimit in Minuten, `None` = ohne.
    pub time_limit_minutes: Option<i64>,
    /// Gewünschte Gesamtpunktzahl als Richtwert für das Modell, `None` = Standardpunkte.
    pub total_points: Option<u32>,
    pub critic: bool,
}

impl Default for ProbeOptions {
    fn default() -> Self {
        Self {
            count: 8,
            types: Vec::new(),
            difficulty: Difficulty::Medium,
            time_limit_minutes: Some(45),
            total_points: None,
            critic: true,
        }
    }
}

/// Quellen der Probearbeit: die Lernstellen der Themensuche, dazu Foto-Material der Arbeit.
/// Gibt es keine Lernstellen, wird je Thema gesucht (Embeddings), sonst gibt es einen Fehler.
pub fn collect_sources(
    db: &Db,
    subject: &Subject,
    a: &Assessment,
    embedder: Option<&dyn Embedder>,
) -> Result<Vec<Source>> {
    let mut chunk_ids: Vec<String> = Vec::new();
    for h in db.topic_hits_list(&a.id)? {
        for c in h.chunk_ids {
            if !chunk_ids.contains(&c) {
                chunk_ids.push(c);
            }
        }
    }
    for (item_id, _) in db.assessment_items(&a.id)? {
        for c in db.list_chunks(&item_id)? {
            if !chunk_ids.contains(&c.id) {
                chunk_ids.push(c.id);
            }
        }
    }
    if !chunk_ids.is_empty() {
        return crate::sheet::collect_sources(
            db,
            subject,
            &crate::sheet::Scope::Chunks {
                chunk_ids: &chunk_ids,
            },
        );
    }
    let Some(embedder) = embedder else {
        return Err(Error::InvalidInput(
            "Noch keine Lernstellen. Starte zuerst „Das solltest du lernen“ oder trage Themen ein."
                .into(),
        ));
    };
    if a.topics.is_empty() {
        return Err(Error::InvalidInput(
            "Die Arbeit hat noch keine Themen. Trage zuerst Themen ein.".into(),
        ));
    }
    crate::sheet::collect_sources(
        db,
        subject,
        &crate::sheet::Scope::Topic {
            topic: &a.topics.join(", "),
            embedder,
            k: 12,
        },
    )
}

/// Zusatzanweisung an das Modell: Themen verteilen, Hinweise beachten, Punkte als Richtwert.
pub fn instructions(a: &Assessment, opts: &ProbeOptions) -> String {
    let mut s = format!(
        "Das ist eine Probearbeit für die Arbeit „{}“. Verteile die Aufgaben auf diese Themen: {}.",
        a.title,
        if a.topics.is_empty() {
            "(keine Themen angegeben, nimm die Quellen)".to_string()
        } else {
            a.topics.join(", ")
        }
    );
    if !a.notes.trim().is_empty() {
        s.push_str(&format!(" Hinweise zur Arbeit: {}", a.notes.trim()));
    }
    if let Some(p) = opts.total_points {
        s.push_str(&format!(
            " Die Punkte aller Aufgaben sollen zusammen etwa {p} ergeben."
        ));
    }
    s
}

/// Erzeugt die Probearbeit, speichert sie und ordnet sie der Arbeit zu.
pub fn generate(
    db: &mut Db,
    subject: &Subject,
    a: &Assessment,
    models: Models<'_>,
    embedder: Option<&dyn Embedder>,
    opts: &ProbeOptions,
    on_step: &mut dyn FnMut(Step),
) -> Result<Generated> {
    if let Some(m) = opts.time_limit_minutes {
        if !(1..=600).contains(&m) {
            return Err(Error::InvalidInput(
                "Das Zeitlimit muss zwischen 1 und 600 Minuten liegen.".into(),
            ));
        }
    }
    if a.subject_id != subject.id {
        return Err(Error::InvalidInput(
            "Arbeit gehört zu einem anderen Fach".into(),
        ));
    }
    if let Some(e) = embedder {
        llm::ensure_locality(db, subject, e.locality())?;
    }
    let sources = collect_sources(db, subject, a, embedder)?;
    let ex = exercise::Options {
        count: opts.count,
        types: opts.types.clone(),
        difficulty: opts.difficulty,
        critic: opts.critic,
        focus: Some(&a.title),
    };
    let extra = Extra {
        instructions: Some(instructions(a, opts)),
        time_limit_minutes: opts.time_limit_minutes,
        derived_from_item_id: None,
    };
    let g = exercise::generate_from_sources(db, subject, models, sources, &ex, &extra, on_step)?;
    let title = format!("Probearbeit: {}", a.title);
    db.assessment_add_exam(&a.id, &g.exam.id, &title)?;
    let mut g = g;
    g.exam.title = title;
    Ok(g)
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
