//! Lernsitzung für die Oberfläche (#72): fällige Karten mit Quellenangabe
//! holen und Antworten bewerten. Dünne Schicht über Scheduler und DB, damit
//! die App keine eigene Logik braucht.

use crate::db::{Db, FlagKind};
use crate::error::{Error, Result};
use crate::model::Chunk;
use crate::scheduler::{Rating, ReviewState, Sm2};

/// Eine Karte zum Lernen, mit lesbaren Quellenangaben.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyCard {
    pub id: String,
    pub front: String,
    pub back: String,
    /// z.B. „LA1 Blind-Doku.pdf, S. 3“.
    pub sources: Vec<String>,
}

/// Seitenangabe eines Chunks, z.B. „S. 3“ oder „S. 3–4“; leer ohne Seiten.
pub fn page_label(c: &Chunk) -> String {
    match (c.page_from, c.page_to) {
        (Some(a), Some(b)) if a == b => format!("S. {a}"),
        (Some(a), Some(b)) => format!("S. {a}–{b}"),
        _ => String::new(),
    }
}

/// Eine Karte in der Übersicht, auch gemeldete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseCard {
    pub id: String,
    pub front: String,
    pub back: String,
    pub sources: Vec<String>,
    /// Grund der Meldung, wenn die Karte als fehlerhaft gemeldet ist.
    pub flagged: Option<String>,
    /// Anzeigename der KI, die die Karte erzeugt hat (`None` bei alten Karten, #142).
    pub generator_model: Option<String>,
}

/// Alle Karten eines Fachs mit Quellen und Meldungen (älteste zuerst).
pub fn browse(db: &Db, subject_id: &str) -> Result<Vec<BrowseCard>> {
    let flags: std::collections::HashMap<String, String> = db
        .list_flags(subject_id)?
        .into_iter()
        .filter(|f| f.kind == "card")
        .map(|f| (f.target_id, f.reason))
        .collect();
    db.list_cards(subject_id)?
        .into_iter()
        .map(|c| {
            Ok(BrowseCard {
                sources: source_labels(db, &c.source_chunk_ids)?,
                flagged: flags.get(&c.id).cloned(),
                generator_model: c.generator_model,
                id: c.id,
                front: c.front,
                back: c.back,
            })
        })
        .collect()
}

/// Die Karten mit diesen IDs (in dieser Reihenfolge), mit Quellen und Meldung.
/// Unbekannte IDs werden übersprungen.
pub fn cards_by_ids(db: &Db, ids: &[String]) -> Result<Vec<BrowseCard>> {
    let mut out = Vec::new();
    for id in ids {
        let Some(c) = db.get_card(id)? else { continue };
        let flagged = db
            .list_flags(&c.subject_id)?
            .into_iter()
            .find(|f| f.kind == "card" && f.target_id == c.id)
            .map(|f| f.reason);
        out.push(BrowseCard {
            sources: source_labels(db, &c.source_chunk_ids)?,
            flagged,
            generator_model: c.generator_model,
            id: c.id,
            front: c.front,
            back: c.back,
        });
    }
    Ok(out)
}

/// Verwirft Karten, die noch nicht gelernt wurden (z.B. frisch erzeugte, die nicht passen).
/// Gibt die Zahl gelöschter Karten zurück.
pub fn discard_cards(db: &mut Db, ids: &[String]) -> Result<usize> {
    db.delete_unreviewed_cards(ids)
}

/// Nimmt eine Meldung zurück; die Karte kommt wieder dran.
pub fn restore_card(db: &mut Db, card_id: &str) -> Result<()> {
    db.unflag(FlagKind::Card, card_id)
}

/// Lesbare Quellenangaben („Datei, S. 3“) zu Chunk-IDs, ohne Doppelte.
pub fn source_labels(db: &Db, chunk_ids: &[String]) -> Result<Vec<String>> {
    let mut labels: Vec<String> = Vec::new();
    for chunk_id in chunk_ids {
        if let Some((chunk, title)) = db.chunk_with_title(chunk_id)? {
            let pages = page_label(&chunk);
            let label = if pages.is_empty() {
                title
            } else {
                format!("{title}, {pages}")
            };
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    Ok(labels)
}

/// Bis zu `limit` fällige Karten des Fachs, älteste Fälligkeit zuerst.
pub fn queue(db: &Db, subject_id: &str, now: i64, limit: usize) -> Result<Vec<StudyCard>> {
    let mut out = Vec::new();
    for id in db.due_card_ids(subject_id, now, limit)? {
        let Some(card) = db.get_card(&id)? else {
            continue;
        };
        let sources = source_labels(db, &card.source_chunk_ids)?;
        out.push(StudyCard {
            id: card.id,
            front: card.front,
            back: card.back,
            sources,
        });
    }
    Ok(out)
}

/// Bewertung 1–4 (Nochmal, Schwer, Gut, Einfach) wie im Lern-Bildschirm.
pub fn rating_from_button(n: u8) -> Result<Rating> {
    match n {
        1 => Ok(Rating::Again),
        2 => Ok(Rating::Hard),
        3 => Ok(Rating::Good),
        4 => Ok(Rating::Easy),
        _ => Err(Error::InvalidInput(format!(
            "Bewertung {n} unbekannt, erlaubt sind 1 bis 4"
        ))),
    }
}

/// Speichert die Bewertung einer Karte (SM-2) und gibt die nächste Fälligkeit zurück.
pub fn answer(db: &mut Db, card_id: &str, button: u8, now: i64) -> Result<i64> {
    let rating = rating_from_button(button)?;
    Ok(db.review_card(&Sm2, card_id, rating, None, now)?.due)
}

/// Wie [`answer`], gibt zusätzlich den Zustand vor der Bewertung zurück, damit
/// [`undo_answer`] ihn wiederherstellen kann.
pub fn answer_undoable(
    db: &mut Db,
    card_id: &str,
    button: u8,
    now: i64,
) -> Result<(i64, Option<(String, ReviewState)>)> {
    let rating = rating_from_button(button)?;
    let prev = db.get_review_state(card_id)?;
    let due = db.review_card(&Sm2, card_id, rating, None, now)?.due;
    Ok((due, prev))
}

/// Nimmt die letzte Bewertung zurück (Fehlklick), `prev` stammt aus [`answer_undoable`].
pub fn undo_answer(db: &mut Db, card_id: &str, prev: Option<(String, ReviewState)>) -> Result<()> {
    db.undo_review(card_id, prev)
}

/// Korrigiert den Text einer Karte. Beide Seiten müssen Text haben.
pub fn edit_card(db: &mut Db, card_id: &str, front: &str, back: &str) -> Result<()> {
    let (front, back) = (front.trim(), back.trim());
    if front.is_empty() || back.is_empty() {
        return Err(Error::InvalidInput(
            "Frage und Antwort dürfen nicht leer sein".into(),
        ));
    }
    db.update_card_text(card_id, front, back)
}

/// Meldet eine Karte als fehlerhaft; sie kommt nicht mehr dran.
pub fn report_card(db: &mut Db, card_id: &str, reason: &str) -> Result<()> {
    db.flag(FlagKind::Card, card_id, reason)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids;
    use crate::model::Card;

    /// SYNTHETISCHE Daten.
    fn setup() -> (Db, String, String) {
        let mut db = Db::open_in_memory().unwrap();
        db.upsert_source(&crate::model::Source {
            id: "src_t".into(),
            source_type: crate::model::SourceType::Upload,
            base_url: None,
            name: "Test".into(),
        })
        .unwrap();
        let subject = db.create_subject("Testfach").unwrap();
        let item = db
            .upsert_item(&crate::db::NewItem {
                subject_id: subject.id.clone(),
                source_id: "src_t".into(),
                remote_id: "1".into(),
                kind: crate::model::ItemKind::File,
                title: "Skript.pdf".into(),
                section: None,
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        let (chunks, _) = db
            .replace_chunks(
                &item.id,
                &[crate::db::NewChunk {
                    text: "Text".into(),
                    page_from: Some(3),
                    page_to: Some(4),
                }],
            )
            .unwrap();
        let card = Card {
            id: ids::new_id("card"),
            subject_id: subject.id.clone(),
            front: "Frage?".into(),
            back: "Antwort.".into(),
            source_chunk_ids: vec![chunks[0].id.clone()],
            generator_model: None,
        };
        db.insert_card(&card).unwrap();
        (db, subject.id, card.id)
    }

    #[test]
    fn queue_shows_sources_and_answer_reschedules() {
        let (mut db, subject, card) = setup();
        let q = queue(&db, &subject, 1000, 10).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].sources, vec!["Skript.pdf, S. 3–4".to_string()]);
        let due = answer(&mut db, &card, 3, 1000).unwrap();
        assert!(due > 1000);
        assert!(queue(&db, &subject, 1000, 10).unwrap().is_empty());
        assert!(answer(&mut db, &card, 9, 1000).is_err());
    }

    #[test]
    fn undo_restores_state_and_log() {
        let (mut db, subject, card) = setup();
        let (_, prev) = answer_undoable(&mut db, &card, 3, 1000).unwrap();
        assert!(prev.is_none());
        assert!(queue(&db, &subject, 1000, 10).unwrap().is_empty());
        undo_answer(&mut db, &card, prev).unwrap();
        assert_eq!(db.review_log_count(&card).unwrap(), 0);
        assert_eq!(queue(&db, &subject, 1000, 10).unwrap().len(), 1);
        // Zweite Bewertung zurücknehmen stellt den Zustand der ersten wieder her.
        answer(&mut db, &card, 3, 1000).unwrap();
        let first = db.get_review_state(&card).unwrap();
        let (_, prev) = answer_undoable(&mut db, &card, 1, 2000).unwrap();
        undo_answer(&mut db, &card, prev).unwrap();
        assert_eq!(db.get_review_state(&card).unwrap(), first);
        assert_eq!(db.review_log_count(&card).unwrap(), 1);
        assert!(undo_answer(&mut db, "gibt-es-nicht", None).is_err());
    }

    #[test]
    fn edit_card_changes_text_and_rejects_empty() {
        let (mut db, _, card) = setup();
        edit_card(&mut db, &card, " Neue Frage? ", "Neue Antwort.").unwrap();
        let c = db.get_card(&card).unwrap().unwrap();
        assert_eq!(
            (c.front.as_str(), c.back.as_str()),
            ("Neue Frage?", "Neue Antwort.")
        );
        assert_eq!(c.source_chunk_ids.len(), 1);
        assert!(edit_card(&mut db, &card, " ", "x").is_err());
        assert!(edit_card(&mut db, "nope", "a", "b").is_err());
    }

    #[test]
    fn browse_shows_flagged_cards_and_restore_brings_them_back() {
        let (mut db, subject, card) = setup();
        let all = browse(&db, &subject).unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0].flagged.is_none());
        report_card(&mut db, &card, "Antwort falsch").unwrap();
        let all = browse(&db, &subject).unwrap();
        assert_eq!(all[0].flagged.as_deref(), Some("Antwort falsch"));
        assert!(queue(&db, &subject, 1000, 10).unwrap().is_empty());
        restore_card(&mut db, &card).unwrap();
        assert!(browse(&db, &subject).unwrap()[0].flagged.is_none());
        assert_eq!(queue(&db, &subject, 1000, 10).unwrap().len(), 1);
    }

    #[test]
    fn reported_card_is_not_asked_again() {
        let (mut db, subject, card) = setup();
        assert!(report_card(&mut db, &card, " ").is_err());
        report_card(&mut db, &card, "Antwort falsch").unwrap();
        assert!(queue(&db, &subject, 1000, 10).unwrap().is_empty());
    }

    #[test]
    fn new_cards_can_be_shown_and_discarded_until_learned() {
        let (mut db, subject, card) = setup();
        let ids = vec![card.clone(), "gibt-es-nicht".to_string()];
        let shown = cards_by_ids(&db, &ids).unwrap();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].sources, vec!["Skript.pdf, S. 3–4".to_string()]);
        // Gelernte Karten bleiben stehen.
        answer(&mut db, &card, 3, 1000).unwrap();
        assert_eq!(discard_cards(&mut db, &ids).unwrap(), 0);
        assert_eq!(browse(&db, &subject).unwrap().len(), 1);
    }
}
