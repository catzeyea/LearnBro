//! KI-Themensuche (#129): aus dem Fachmaterial die besten Stellen zum Lernen für eine Arbeit
//! finden. Ergebnis ist eine priorisierte Liste (Muss/Sollte/Kann) mit Begründung und Quellen,
//! dazu die Lücken (Themen ohne passendes Material).
//!
//! Ablauf wie bei Lernzetteln: Entwurf als JSON → Prüfung per Code (Thema bekannt, Priorität
//! gültig, mindestens eine gültige Quelle) → Kritik durch das Modell → bei Problemen eine
//! Überarbeitung → Empfehlungen ohne Quelle fliegen raus. Das Ergebnis ist Abgeleitetes und
//! bleibt neu erzeugbar (siehe `db/topic_hits.rs`).

use serde::Deserialize;
use serde_json::{json, Value};

use crate::db::Db;
use crate::error::{Error, Result};
use crate::llm::{self, ChatMessage, ChatRequest, Embedder, Models};
use crate::model::Subject;
use crate::sheet::{self, Critique, Source};

/// Passendste Textstücke je Thema.
pub const HITS_PER_TOPIC: usize = 6;

/// Wie wichtig eine Stelle für die Arbeit ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    Must,
    Should,
    Could,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Must => "must",
            Self::Should => "should",
            Self::Could => "could",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "must" => Some(Self::Must),
            "should" => Some(Self::Should),
            "could" => Some(Self::Could),
            _ => None,
        }
    }

    /// Anzeigename.
    pub fn label(self) -> &'static str {
        match self {
            Self::Must => "Muss",
            Self::Should => "Sollte",
            Self::Could => "Kann",
        }
    }
}

/// Eine Empfehlung: lerne diese Stellen zu diesem Thema.
#[derive(Debug, Clone, PartialEq)]
pub struct Recommendation {
    pub topic: String,
    pub priority: Priority,
    pub reason: String,
    /// Quell-Chunks, mindestens einer.
    pub chunk_ids: Vec<String>,
}

/// Thema ohne passendes Material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub topic: String,
    pub hint: String,
}

/// Ergebnis einer Suche.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Findings {
    pub recommendations: Vec<Recommendation>,
    pub gaps: Vec<Gap>,
    /// Verworfene Empfehlungen mit Grund.
    pub dropped: Vec<String>,
    /// Probleme, die Kritik oder Prüfung fanden (vor der Überarbeitung).
    pub problems: Vec<String>,
}

/// Schritte für die Fortschrittsanzeige.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Draft,
    Critique,
    Revise,
}

/// Hinweis bei einer Lücke.
pub const GAP_HINT: &str =
    "Dazu habe ich kein passendes Material gefunden. Prüfe den Moodle-Kurs oder importiere eine Datei oder ein Foto.";

#[derive(Debug, Clone, Deserialize)]
struct DraftRec {
    topic: String,
    sources: Vec<i64>,
    priority: String,
    reason: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Draft {
    recommendations: Vec<DraftRec>,
}

/// JSON-Schema der Antwort.
pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "recommendations": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "topic": {"type": "string"},
                        "sources": {"type": "array", "items": {"type": "integer"}},
                        "priority": {"type": "string", "enum": ["must", "should", "could"]},
                        "reason": {"type": "string"}
                    },
                    "required": ["topic", "sources", "priority", "reason"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["recommendations"],
        "additionalProperties": false
    })
}

fn system(subject: &str) -> String {
    format!(
        "Du bist LearnBro, ein Lernhelfer für das Fach {subject} an einer Berufsschule.\n\
         Eine Arbeit steht an. Du bekommst deren Themen, Hinweise und nummerierte Quellen aus dem \
         Fachmaterial. Wähle je Thema die besten Stellen zum Lernen aus.\n\
         - `topic` ist genau eines der genannten Themen.\n\
         - `sources` nennt die Nummern der Quellen, die diese Empfehlung tragen (mindestens eine). \
           Nenne nur Quellen, in denen das Thema wirklich steht.\n\
         - `priority`: must = steht in den Hinweisen der Lehrkraft oder ist zentral, should = \
           wichtig, could = vertiefend.\n\
         - `reason`: ein Satz, warum man das lernen sollte, z. B. „Lehrkraft nannte es“ oder \
           „Grundlage für die Berechnung“. Keine Behauptung, die nicht in den Quellen oder \
           Hinweisen steht.\n\
         - Hat ein Thema keine passende Quelle, gib dazu keine Empfehlung ab."
    )
}

fn request_text(topics: &[String], notes: &str) -> String {
    let mut s = format!("Themen der Arbeit:\n- {}\n", topics.join("\n- "));
    if !notes.trim().is_empty() {
        s.push_str(&format!("\nHinweise zur Arbeit:\n{}\n", notes.trim()));
    }
    s
}

/// Prüfung per Code. Gibt die Probleme zurück.
fn check(draft: &Draft, topics: &[String], n_sources: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (i, r) in draft.recommendations.iter().enumerate() {
        let n = i + 1;
        if !topics
            .iter()
            .any(|t| t.eq_ignore_ascii_case(r.topic.trim()))
        {
            out.push(format!(
                "Empfehlung {n}: Thema „{}“ steht nicht in der Liste",
                r.topic
            ));
        }
        if Priority::parse(&r.priority).is_none() {
            out.push(format!(
                "Empfehlung {n}: Priorität „{}“ ungültig",
                r.priority
            ));
        }
        if r.reason.trim().is_empty() {
            out.push(format!("Empfehlung {n}: Begründung fehlt"));
        }
        let valid = r
            .sources
            .iter()
            .filter(|&&s| s >= 1 && (s as usize) <= n_sources)
            .count();
        if valid == 0 {
            out.push(format!("Empfehlung {n}: keine gültige Quelle"));
        }
    }
    out
}

/// Macht aus dem Entwurf Empfehlungen. Alles ohne gültige Quelle, Thema oder Priorität fliegt raus.
fn finalize(
    draft: &Draft,
    topics: &[String],
    sources: &[Source],
) -> (Vec<Recommendation>, Vec<String>) {
    let mut recs: Vec<Recommendation> = Vec::new();
    let mut dropped = Vec::new();
    for (i, r) in draft.recommendations.iter().enumerate() {
        let n = i + 1;
        let Some(topic) = topics
            .iter()
            .find(|t| t.eq_ignore_ascii_case(r.topic.trim()))
        else {
            dropped.push(format!("Empfehlung {n}: unbekanntes Thema „{}“", r.topic));
            continue;
        };
        let Some(priority) = Priority::parse(&r.priority) else {
            dropped.push(format!("Empfehlung {n}: ungültige Priorität"));
            continue;
        };
        let mut chunk_ids: Vec<String> = Vec::new();
        for &s in &r.sources {
            if s >= 1 && (s as usize) <= sources.len() {
                let id = sources[s as usize - 1].chunk.id.clone();
                if !chunk_ids.contains(&id) {
                    chunk_ids.push(id);
                }
            }
        }
        if chunk_ids.is_empty() || r.reason.trim().is_empty() {
            dropped.push(format!(
                "Empfehlung {n}: ohne Quelle oder Begründung verworfen"
            ));
            continue;
        }
        recs.push(Recommendation {
            topic: topic.clone(),
            priority,
            reason: r.reason.trim().to_string(),
            chunk_ids,
        });
    }
    // Wichtigstes zuerst, sonst Reihenfolge der Themen.
    recs.sort_by_key(|r| {
        (
            r.priority as u8,
            topics
                .iter()
                .position(|t| t == &r.topic)
                .unwrap_or(usize::MAX),
        )
    });
    (recs, dropped)
}

/// Sucht passende Textstücke je Thema (Embeddings) und bewertet sie mit dem Modell.
/// `topics` sind die zu suchenden Themen, `notes` die Hinweise zur Arbeit.
pub fn search(
    db: &Db,
    subject: &Subject,
    models: Models<'_>,
    embedder: &dyn Embedder,
    topics: &[String],
    notes: &str,
    on_step: &mut dyn FnMut(Step),
) -> Result<Findings> {
    if topics.is_empty() {
        return Err(Error::InvalidInput(
            "Die Arbeit hat noch keine Themen. Trage zuerst Themen ein.".into(),
        ));
    }
    llm::ensure_locality(db, subject, embedder.locality())?;
    let mut sources: Vec<Source> = Vec::new();
    for t in topics {
        let hits = crate::rag::retrieve(db, subject, embedder, t, HITS_PER_TOPIC)?;
        for h in hits {
            if !sources.iter().any(|s| s.chunk.id == h.chunk.id) {
                sources.push(Source {
                    chunk: h.chunk,
                    title: h.item_title,
                });
            }
        }
    }
    let mut found = if sources.is_empty() {
        Findings::default()
    } else {
        rate(db, subject, models, &sources, topics, notes, on_step)?
    };
    // Lücken: Themen ohne Treffer und Themen, zu denen nichts Belegtes übrig blieb.
    for t in topics {
        let covered = found.recommendations.iter().any(|r| &r.topic == t);
        if !covered && !found.gaps.iter().any(|g| &g.topic == t) {
            found.gaps.push(Gap {
                topic: t.clone(),
                hint: GAP_HINT.into(),
            });
        }
    }
    Ok(found)
}

/// Bewertet fertig gesammelte Quellen (ohne Embeddings, gut testbar).
pub fn rate(
    db: &Db,
    subject: &Subject,
    models: Models<'_>,
    sources: &[Source],
    topics: &[String],
    notes: &str,
    on_step: &mut dyn FnMut(Step),
) -> Result<Findings> {
    models.ensure_allowed(db, subject)?;
    let src_block = sheet::sources_block(sources);
    let request = request_text(topics, notes);
    let schema = schema();

    on_step(Step::Draft);
    let draft_req = ChatRequest {
        system: Some(system(&subject.name)),
        messages: vec![ChatMessage::user(format!(
            "{request}\nErstelle die Empfehlungen als JSON.\n\n{src_block}"
        ))],
        json_schema: None,
    };
    let mut draft: Draft = sheet::parse(models.main.chat_json(&draft_req, &schema)?)?;

    let mut problems = check(&draft, topics, sources.len());
    on_step(Step::Critique);
    let crit_req = ChatRequest {
        system: Some(
            "Du prüfst Lernempfehlungen streng gegen die Quellen. Melde für jede Empfehlung \
             (Format „Empfehlung N: …“): Quellen, in denen das Thema nicht wirklich steht, \
             Begründungen, die nicht durch Quellen oder Hinweise gedeckt sind, falsche \
             Prioritäten (must nur bei Hinweisen der Lehrkraft oder zentralem Stoff). \
             ok = true nur ohne Probleme."
                .into(),
        ),
        messages: vec![ChatMessage::user(format!(
            "{request}\n{src_block}\n\nEmpfehlungen (JSON):\n{}",
            draft_json(&draft)
        ))],
        json_schema: None,
    };
    let c: Critique = sheet::parse(
        models
            .critic
            .chat_json(&crit_req, &sheet::critique_schema())?,
    )?;
    if !c.ok {
        problems.extend(c.problems);
    }
    let had_problems = problems.clone();
    if !problems.is_empty() {
        on_step(Step::Revise);
        let revise_req = ChatRequest {
            system: Some(system(&subject.name)),
            messages: vec![ChatMessage::user(format!(
                "{request}\nÜberarbeite die Empfehlungen. Behebe diese Probleme:\n- {}\n\n\
                 Bisherige Empfehlungen (JSON):\n{}\n\n{src_block}",
                problems.join("\n- "),
                draft_json(&draft)
            ))],
            json_schema: None,
        };
        draft = sheet::parse(models.main.chat_json(&revise_req, &schema)?)?;
    }
    let (recommendations, dropped) = finalize(&draft, topics, sources);
    Ok(Findings {
        recommendations,
        gaps: Vec::new(),
        dropped,
        problems: had_problems,
    })
}

fn draft_json(d: &Draft) -> String {
    let v: Vec<Value> = d
        .recommendations
        .iter()
        .map(|r| json!({"topic": r.topic, "sources": r.sources, "priority": r.priority, "reason": r.reason}))
        .collect();
    json!({ "recommendations": v }).to_string()
}

#[cfg(test)]
#[path = "studyplan_tests.rs"]
mod tests;
