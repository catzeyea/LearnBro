//! Lernpaket `learnbro.package` v1 (#29): das Austauschformat zwischen PC und
//! Handy. Eine JSON-Datei mit Fächern, Aufgaben, Übungsblättern, Karten,
//! Lernzetteln und den **zitierten** Chunk-Texten.
//!
//! Regeln (siehe `docs/learnbro-package.schema.json` und docs/DESIGN.md):
//! - `format` und `version` stehen im Manifest. Unbekannte Versionen und
//!   unbekannte Felder werden abgelehnt ([`parse`]).
//! - Keine Embeddings, keine Zugangsdaten, keine Quell-Adressen und keine
//!   Dateipfade. Nur Texte, die gelernt werden, und die Chunks, auf die sie
//!   zeigen.
//! - Herkunft bleibt erhalten: jede Aufgabe, Karte und jeder Lernzettel-Abschnitt
//!   hat mindestens eine `sourceChunkIds`-Angabe, die auf einen Chunk im Paket
//!   zeigt. Abgelehnte Aufgaben werden nicht exportiert.
//! - Lernfortschritt (ReviewState/ReviewLog) gehört dem Gerät und ist nicht im
//!   Paket.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::{ContentStatus, Difficulty, QuestionOrigin, QuestionType, Subject};

/// Wert von `format`.
pub const FORMAT: &str = "learnbro.package";
/// Aktuelle Version des Formats.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Package {
    pub format: String,
    pub version: u32,
    /// Unix-Sekunden (UTC).
    pub created_at: i64,
    pub subjects: Vec<PkgSubject>,
    pub chunks: Vec<PkgChunk>,
    pub questions: Vec<PkgQuestion>,
    pub exams: Vec<PkgExam>,
    pub cards: Vec<PkgCard>,
    pub study_sheets: Vec<PkgStudySheet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgSubject {
    pub id: String,
    pub name: String,
}

/// Zitierter Textausschnitt samt Anzeigename des Materials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgChunk {
    pub id: String,
    /// Titel des Materials, z.B. Dateiname. Kein Pfad, keine Adresse.
    pub item_title: String,
    pub text: String,
    pub page_from: Option<i64>,
    pub page_to: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgChoice {
    pub text: String,
    pub correct: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgQuestion {
    pub id: String,
    pub subject_id: String,
    /// `mc`, `free`, `calc`, `case`
    #[serde(rename = "type")]
    pub question_type: String,
    pub prompt: String,
    pub solution: String,
    pub points: Option<f64>,
    /// `generated` oder `exam-derived`
    pub origin: String,
    /// `ok` oder `flagged`
    pub status: String,
    /// `easy`, `medium`, `hard`
    pub difficulty: Option<String>,
    pub choices: Vec<PkgChoice>,
    pub check_note: Option<String>,
    /// Das Material hat sich seit der Erzeugung geändert.
    pub stale: bool,
    pub source_chunk_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgExam {
    pub id: String,
    pub title: String,
    pub subject_ids: Vec<String>,
    pub time_limit_minutes: Option<i64>,
    /// Aufgaben in Reihenfolge.
    pub question_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgCard {
    pub id: String,
    pub subject_id: String,
    pub front: String,
    pub back: String,
    pub source_chunk_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgSection {
    pub heading: String,
    pub body: String,
    pub source_chunk_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PkgStudySheet {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub sections: Vec<PkgSection>,
}

impl Package {
    /// Schön formatiertes JSON.
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| Error::InvalidInput(e.to_string()))
    }
}

/// Baut ein Paket aus den angegebenen Fächern.
pub fn export(db: &Db, subjects: &[Subject]) -> Result<Package> {
    if subjects.is_empty() {
        return Err(Error::InvalidInput("kein Fach angegeben".into()));
    }
    let subject_ids: BTreeSet<&str> = subjects.iter().map(|s| s.id.as_str()).collect();
    let mut pkg = Package {
        format: FORMAT.into(),
        version: VERSION,
        created_at: crate::db::now(),
        subjects: subjects
            .iter()
            .map(|s| PkgSubject {
                id: s.id.clone(),
                name: s.name.clone(),
            })
            .collect(),
        chunks: Vec::new(),
        questions: Vec::new(),
        exams: Vec::new(),
        cards: Vec::new(),
        study_sheets: Vec::new(),
    };
    let mut cited: BTreeSet<String> = BTreeSet::new();
    let mut question_ids: BTreeSet<String> = BTreeSet::new();

    for s in subjects {
        for id in db.list_question_ids(&s.id)? {
            let Some(q) = db.get_question(&id)? else {
                continue;
            };
            cited.extend(q.source_chunk_ids.iter().cloned());
            question_ids.insert(q.id.clone());
            pkg.questions.push(PkgQuestion {
                stale: db.question_is_stale(&q.id)?,
                id: q.id,
                subject_id: q.subject_id,
                question_type: q.question_type.to_string(),
                prompt: q.prompt,
                solution: q.solution,
                points: q.points,
                origin: q.origin.to_string(),
                status: q.status.to_string(),
                difficulty: q.difficulty.map(|d| d.to_string()),
                choices: q
                    .choices
                    .into_iter()
                    .map(|c| PkgChoice {
                        text: c.text,
                        correct: c.correct,
                    })
                    .collect(),
                check_note: q.check_note,
                source_chunk_ids: q.source_chunk_ids,
            });
        }
        for id in db.list_card_ids(&s.id)? {
            if let Some(c) = db.get_card(&id)? {
                cited.extend(c.source_chunk_ids.iter().cloned());
                pkg.cards.push(PkgCard {
                    id: c.id,
                    subject_id: c.subject_id,
                    front: c.front,
                    back: c.back,
                    source_chunk_ids: c.source_chunk_ids,
                });
            }
        }
        for (id, ..) in db.list_study_sheets(&s.id)? {
            if let Some(sh) = db.get_study_sheet(&id)? {
                for sec in &sh.sections {
                    cited.extend(sec.source_chunk_ids.iter().cloned());
                }
                pkg.study_sheets.push(PkgStudySheet {
                    id: sh.id,
                    subject_id: sh.subject_id,
                    title: sh.title,
                    sections: sh
                        .sections
                        .into_iter()
                        .map(|sec| PkgSection {
                            heading: sec.heading,
                            body: sec.body,
                            source_chunk_ids: sec.source_chunk_ids,
                        })
                        .collect(),
                });
            }
        }
        for e in db.list_exams(&s.id)? {
            if pkg.exams.iter().any(|x| x.id == e.id) {
                continue;
            }
            let Some(exam) = db.get_exam(&e.id)? else {
                continue;
            };
            // Nur vollständige Blätter: alle Fächer und alle Aufgaben im Paket.
            let complete = exam
                .subject_ids
                .iter()
                .all(|s| subject_ids.contains(s.as_str()))
                && exam.question_ids.iter().all(|q| question_ids.contains(q));
            if complete {
                pkg.exams.push(PkgExam {
                    id: exam.id,
                    title: exam.title,
                    subject_ids: exam.subject_ids,
                    time_limit_minutes: exam.time_limit_minutes,
                    question_ids: exam.question_ids,
                });
            }
        }
    }

    for cid in cited {
        let (c, title) = db
            .chunk_with_title(&cid)?
            .ok_or_else(|| Error::NotFound(format!("Chunk {cid}")))?;
        pkg.chunks.push(PkgChunk {
            id: c.id,
            item_title: title,
            text: c.text,
            page_from: c.page_from,
            page_to: c.page_to,
        });
    }
    Ok(pkg)
}

fn bad(msg: impl Into<String>) -> Error {
    Error::InvalidInput(format!("Lernpaket ungültig: {}", msg.into()))
}

/// Liest ein Paket streng: Format, Version, nur bekannte Felder, bekannte
/// Werte, jede Herkunftsangabe zeigt auf einen Chunk im Paket.
pub fn parse(json: &str) -> Result<Package> {
    // Erst nur das Manifest, damit eine fremde Version eine klare Meldung gibt,
    // statt an einem unbekannten Feld zu scheitern.
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| bad(format!("kein gültiges JSON ({e})")))?;
    match v.get("format").and_then(|f| f.as_str()) {
        Some(FORMAT) => {}
        other => return Err(bad(format!("format ist {other:?}, erwartet „{FORMAT}“"))),
    }
    match v.get("version").and_then(|f| f.as_u64()) {
        Some(n) if n == VERSION as u64 => {}
        other => {
            return Err(bad(format!(
                "Version {other:?} wird nicht unterstützt (nur {VERSION})"
            )))
        }
    }
    reject_credentials(&v, "$")?;
    let pkg: Package = serde_json::from_value(v).map_err(|e| bad(e.to_string()))?;
    validate(&pkg)?;
    Ok(pkg)
}

/// Feldnamen, die nach Zugangsdaten aussehen (klein geschrieben, ohne `_`/`-`).
const SECRET_KEYS: &[&str] = &[
    "token",
    "password",
    "passwort",
    "passwd",
    "secret",
    "apikey",
    "credential",
    "authorization",
    "bearer",
    "cookie",
    "session",
    "privatekey",
];

/// Lehnt Pakete ab, die Felder mit Zugangsdaten-Namen oder Moodle-Token in
/// Zeichenketten (`token=…`) enthalten. Läuft vor dem Einlesen in die Typen,
/// damit die Meldung den Grund nennt.
fn reject_credentials(v: &serde_json::Value, path: &str) -> Result<()> {
    match v {
        serde_json::Value::Object(m) => {
            for (k, val) in m {
                let norm: String = k
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .flat_map(|c| c.to_lowercase())
                    .collect();
                if SECRET_KEYS.iter().any(|s| norm.contains(s)) {
                    return Err(bad(format!(
                        "Feld „{k}“ in {path} sieht nach Zugangsdaten aus"
                    )));
                }
                reject_credentials(val, &format!("{path}.{k}"))?;
            }
        }
        serde_json::Value::Array(a) => {
            for (i, val) in a.iter().enumerate() {
                reject_credentials(val, &format!("{path}[{i}]"))?;
            }
        }
        serde_json::Value::String(s) if s.to_lowercase().contains("token=") => {
            return Err(bad(format!("Wert in {path} enthält einen Token")));
        }
        _ => {}
    }
    Ok(())
}

/// Ergebnis eines Imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportSummary {
    pub subjects: usize,
    pub chunks: usize,
    pub questions: usize,
    pub exams: usize,
    pub cards: usize,
    pub study_sheets: usize,
}

/// Liest ein Paket streng ([`parse`]) und legt es in der lokalen DB ab.
/// Fächer werden über den Namen zugeordnet (sonst neu angelegt). Alle Inhalte
/// bekommen neue IDs; die Chunks hängen an Materialien der Quelle „Lernpaket“.
/// Bei ungültigem Paket wird nichts geschrieben.
pub fn import(db: &mut Db, json: &str) -> Result<ImportSummary> {
    let pkg = parse(json)?;

    // Eine Aufgabe darf nur in einem Übungsblatt stehen (sie wird mit dem
    // Blatt gespeichert).
    let mut in_exam: BTreeSet<&str> = BTreeSet::new();
    for e in &pkg.exams {
        for q in &e.question_ids {
            if !in_exam.insert(q.as_str()) {
                return Err(bad(format!(
                    "Aufgabe „{q}“ steht in mehreren Übungsblättern"
                )));
            }
        }
    }

    // Fächer
    let mut subj: BTreeMap<&str, (String, String)> = BTreeMap::new(); // pkg-ID -> (DB-ID, Name)
    for s in &pkg.subjects {
        let local = match db.subject_by_name(&s.name)? {
            Some(x) => x,
            None => db.create_subject(&s.name)?,
        };
        subj.insert(s.id.as_str(), (local.id, local.name));
    }

    // Chunks: je (Fach des ersten Zitierenden, Titel) ein Material.
    let mut chunk_subject: BTreeMap<&str, &str> = BTreeMap::new();
    let citers = pkg
        .questions
        .iter()
        .map(|q| (&q.subject_id, &q.source_chunk_ids))
        .chain(
            pkg.cards
                .iter()
                .map(|c| (&c.subject_id, &c.source_chunk_ids)),
        )
        .chain(pkg.study_sheets.iter().flat_map(|s| {
            s.sections
                .iter()
                .map(move |sec| (&s.subject_id, &sec.source_chunk_ids))
        }));
    for (sid, ids) in citers {
        for id in ids {
            chunk_subject.entry(id.as_str()).or_insert(sid.as_str());
        }
    }
    db.upsert_source(&crate::model::Source {
        id: "share_package".into(),
        source_type: crate::model::SourceType::Share,
        base_url: None,
        name: "Lernpaket".into(),
    })?;
    let mut groups: BTreeMap<(&str, &str), Vec<&PkgChunk>> = BTreeMap::new();
    for c in &pkg.chunks {
        let sid = chunk_subject[c.id.as_str()];
        groups
            .entry((sid, c.item_title.as_str()))
            .or_default()
            .push(c);
    }
    let mut chunk_map: BTreeMap<String, String> = BTreeMap::new();
    for ((sid, title), chunks) in groups {
        let (local_sid, sname) = &subj[sid];
        let item = db.upsert_item(&crate::db::NewItem {
            subject_id: local_sid.clone(),
            source_id: "share_package".into(),
            remote_id: format!("{sname}/{title}"),
            kind: crate::model::ItemKind::Text,
            title: title.to_string(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        })?;
        let new: Vec<crate::db::NewChunk> = chunks
            .iter()
            .map(|c| crate::db::NewChunk {
                text: c.text.clone(),
                page_from: c.page_from,
                page_to: c.page_to,
            })
            .collect();
        let (saved, _) = db.replace_chunks(&item.id, &new)?;
        for (old, new) in chunks.iter().zip(saved) {
            chunk_map.insert(old.id.clone(), new.id);
        }
        db.set_item_status(&item.id, crate::model::ItemStatus::Parsed, None)?;
    }
    let map_src =
        |ids: &[String]| -> Vec<String> { ids.iter().map(|i| chunk_map[i].clone()).collect() };

    // Aufgaben
    let mut qmap: BTreeMap<&str, crate::model::Question> = BTreeMap::new();
    for q in &pkg.questions {
        qmap.insert(
            q.id.as_str(),
            crate::model::Question {
                id: crate::ids::new_id("q"),
                subject_id: subj[q.subject_id.as_str()].0.clone(),
                question_type: QuestionType::parse(&q.question_type)?,
                prompt: q.prompt.clone(),
                solution: q.solution.clone(),
                points: q.points,
                origin: QuestionOrigin::parse(&q.origin)?,
                status: ContentStatus::parse(&q.status)?,
                generator_model: None,
                difficulty: q.difficulty.as_deref().map(Difficulty::parse).transpose()?,
                choices: q
                    .choices
                    .iter()
                    .map(|c| crate::model::Choice {
                        text: c.text.clone(),
                        correct: c.correct,
                    })
                    .collect(),
                check_note: q.check_note.clone(),
                source_chunk_ids: map_src(&q.source_chunk_ids),
            },
        );
    }
    for e in &pkg.exams {
        let questions: Vec<_> = e
            .question_ids
            .iter()
            .map(|q| qmap[q.as_str()].clone())
            .collect();
        let exam = crate::model::Exam {
            id: crate::ids::new_id("exam"),
            title: e.title.clone(),
            subject_ids: e
                .subject_ids
                .iter()
                .map(|s| subj[s.as_str()].0.clone())
                .collect(),
            derived_from_item_id: None,
            time_limit_minutes: e.time_limit_minutes,
            question_ids: questions.iter().map(|q| q.id.clone()).collect(),
        };
        db.insert_exam_with_questions(&exam, &questions)?;
    }
    for q in &pkg.questions {
        if !in_exam.contains(q.id.as_str()) {
            db.insert_question(&qmap[q.id.as_str()])?;
        }
    }

    // Karten und Lernzettel
    for c in &pkg.cards {
        db.insert_card(&crate::model::Card {
            id: crate::ids::new_id("card"),
            subject_id: subj[c.subject_id.as_str()].0.clone(),
            front: c.front.clone(),
            back: c.back.clone(),
            source_chunk_ids: map_src(&c.source_chunk_ids),
            generator_model: None,
        })?;
    }
    for s in &pkg.study_sheets {
        db.insert_study_sheet(&crate::model::StudySheet {
            id: crate::ids::new_id("sheet"),
            subject_id: subj[s.subject_id.as_str()].0.clone(),
            title: s.title.clone(),
            generator_model: None,
            sections: s
                .sections
                .iter()
                .map(|x| crate::model::StudySheetSection {
                    heading: x.heading.clone(),
                    body: x.body.clone(),
                    source_chunk_ids: map_src(&x.source_chunk_ids),
                })
                .collect(),
        })?;
    }

    Ok(ImportSummary {
        subjects: pkg.subjects.len(),
        chunks: pkg.chunks.len(),
        questions: pkg.questions.len(),
        exams: pkg.exams.len(),
        cards: pkg.cards.len(),
        study_sheets: pkg.study_sheets.len(),
    })
}

/// Prüft Werte und Verweise eines Pakets.
pub fn validate(p: &Package) -> Result<()> {
    if p.format != FORMAT || p.version != VERSION {
        return Err(bad("Format oder Version stimmt nicht"));
    }
    let unique = |what: &str, ids: Vec<&str>| -> Result<BTreeSet<String>> {
        let mut set = BTreeSet::new();
        for id in ids {
            if id.is_empty() || !set.insert(id.to_string()) {
                return Err(bad(format!("{what}: ID „{id}“ leer oder doppelt")));
            }
        }
        Ok(set)
    };
    let subjects = unique(
        "subjects",
        p.subjects.iter().map(|s| s.id.as_str()).collect(),
    )?;
    let chunks = unique("chunks", p.chunks.iter().map(|s| s.id.as_str()).collect())?;
    let questions = unique(
        "questions",
        p.questions.iter().map(|s| s.id.as_str()).collect(),
    )?;
    unique("exams", p.exams.iter().map(|s| s.id.as_str()).collect())?;
    unique("cards", p.cards.iter().map(|s| s.id.as_str()).collect())?;
    unique(
        "studySheets",
        p.study_sheets.iter().map(|s| s.id.as_str()).collect(),
    )?;

    let subject = |what: &str, id: &str| -> Result<()> {
        subjects
            .contains(id)
            .then_some(())
            .ok_or_else(|| bad(format!("{what}: Fach „{id}“ fehlt im Paket")))
    };
    let sources = |what: &str, ids: &[String]| -> Result<()> {
        if ids.is_empty() {
            return Err(bad(format!("{what}: keine Quelle")));
        }
        for id in ids {
            if !chunks.contains(id) {
                return Err(bad(format!("{what}: Quelle „{id}“ fehlt im Paket")));
            }
        }
        Ok(())
    };
    for q in &p.questions {
        let what = format!("Aufgabe {}", q.id);
        subject(&what, &q.subject_id)?;
        sources(&what, &q.source_chunk_ids)?;
        QuestionType::parse(&q.question_type).map_err(|_| bad(format!("{what}: type")))?;
        QuestionOrigin::parse(&q.origin).map_err(|_| bad(format!("{what}: origin")))?;
        match ContentStatus::parse(&q.status) {
            Ok(ContentStatus::Ok | ContentStatus::Flagged) => {}
            _ => return Err(bad(format!("{what}: status muss ok oder flagged sein"))),
        }
        if let Some(d) = &q.difficulty {
            Difficulty::parse(d).map_err(|_| bad(format!("{what}: difficulty")))?;
        }
    }
    for c in &p.cards {
        let what = format!("Karte {}", c.id);
        subject(&what, &c.subject_id)?;
        sources(&what, &c.source_chunk_ids)?;
    }
    for sh in &p.study_sheets {
        let what = format!("Lernzettel {}", sh.id);
        subject(&what, &sh.subject_id)?;
        for sec in &sh.sections {
            sources(
                &format!("{what}, Abschnitt „{}“", sec.heading),
                &sec.source_chunk_ids,
            )?;
        }
    }
    for e in &p.exams {
        let what = format!("Übungsblatt {}", e.id);
        if e.subject_ids.is_empty() || e.question_ids.is_empty() {
            return Err(bad(format!("{what}: ohne Fach oder Aufgaben")));
        }
        for s in &e.subject_ids {
            subject(&what, s)?;
        }
        for q in &e.question_ids {
            if !questions.contains(q) {
                return Err(bad(format!("{what}: Aufgabe „{q}“ fehlt im Paket")));
            }
        }
    }
    // Chunks, auf die niemand zeigt, gehören nicht ins Paket.
    let mut used: BTreeMap<&str, bool> = p.chunks.iter().map(|c| (c.id.as_str(), false)).collect();
    let all_sources = p
        .questions
        .iter()
        .flat_map(|q| &q.source_chunk_ids)
        .chain(p.cards.iter().flat_map(|c| &c.source_chunk_ids))
        .chain(
            p.study_sheets
                .iter()
                .flat_map(|s| s.sections.iter().flat_map(|x| &x.source_chunk_ids)),
        );
    for id in all_sources {
        if let Some(u) = used.get_mut(id.as_str()) {
            *u = true;
        }
    }
    if let Some((id, _)) = used.iter().find(|(_, u)| !**u) {
        return Err(bad(format!("Chunk „{id}“ wird nirgends zitiert")));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
