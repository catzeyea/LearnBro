//! Tests der Fehlerhaft-Meldungen (#24). Alle Daten SYNTHETISCH.

use super::tests::*;
use crate::ids;
use crate::model::*;

#[test]
fn flagging_hides_cards_and_counts_per_model() {
    use super::FlagKind;
    let mut f = fixture();
    let c = Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: "Frage?".into(),
        back: "Antwort.".into(),
        source_chunk_ids: vec![f.chunks[0].id.clone()],
        generator_model: None,
    };
    f.db.insert_card(&c).unwrap();
    assert_eq!(f.db.list_card_ids(&f.subject.id).unwrap().len(), 1);

    assert!(
        f.db.flag(FlagKind::Card, &c.id, "  ").is_err(),
        "Grund nötig"
    );
    assert!(f.db.flag(FlagKind::Card, "card_fehlt", "x").is_err());
    assert!(f.db.flag(FlagKind::Card, &c.id, "Antwort falsch").unwrap());
    // gemeldete Karte verschwindet aus dem Export, bleibt aber gespeichert
    assert!(f.db.list_card_ids(&f.subject.id).unwrap().is_empty());
    assert!(f.db.get_card(&c.id).unwrap().is_some());
    let flags = f.db.list_flags(&f.subject.id).unwrap();
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0].reason, "Antwort falsch");
    assert_eq!(flags[0].preview, "Frage?");
    let stats = f.db.flag_stats().unwrap();
    assert!(stats
        .iter()
        .any(|s| s.kind == "card" && s.flagged == 1 && s.total == 1));

    f.db.unflag(FlagKind::Card, &c.id).unwrap();
    assert_eq!(f.db.list_card_ids(&f.subject.id).unwrap().len(), 1);
    assert!(f.db.list_flags(&f.subject.id).unwrap().is_empty());
}

#[test]
fn flagging_questions_and_sections_works() {
    use super::FlagKind;
    let mut f = fixture();
    let q = Question {
        id: ids::new_id("q"),
        subject_id: f.subject.id.clone(),
        question_type: QuestionType::Free,
        prompt: "Erkläre X.".into(),
        solution: "X ist Y.".into(),
        points: Some(2.0),
        origin: QuestionOrigin::Generated,
        status: ContentStatus::Ok,
        generator_model: Some("Fake".into()),
        difficulty: None,
        choices: Vec::new(),
        check_note: None,
        source_chunk_ids: vec![f.chunks[0].id.clone()],
    };
    f.db.insert_question(&q).unwrap();
    f.db.flag(FlagKind::Question, &q.id, "mehrdeutig").unwrap();
    assert_eq!(
        f.db.get_question(&q.id).unwrap().unwrap().status,
        ContentStatus::Flagged
    );
    let stats = f.db.flag_stats().unwrap();
    assert!(stats
        .iter()
        .any(|s| s.model == "Fake" && s.kind == "question" && s.flagged == 1));

    let sheet = StudySheet {
        id: ids::new_id("sht"),
        subject_id: f.subject.id.clone(),
        title: "T".into(),
        generator_model: Some("Fake".into()),
        sections: vec![StudySheetSection {
            heading: "H".into(),
            body: "B".into(),
            source_chunk_ids: vec![f.chunks[0].id.clone()],
        }],
    };
    f.db.insert_study_sheet(&sheet).unwrap();
    let sec = f.db.section_id(&sheet.id, 1).unwrap().unwrap();
    assert!(f.db.section_id(&sheet.id, 2).unwrap().is_none());
    f.db.flag(FlagKind::Section, &sec, "veraltet").unwrap();
    assert_eq!(f.db.list_flags(&f.subject.id).unwrap().len(), 2);
}

#[test]
fn flagged_cards_are_not_due() {
    use crate::scheduler::{Rating, Sm2, DAY};
    let mut f = fixture();
    let c = Card {
        id: ids::new_id("card"),
        subject_id: f.subject.id.clone(),
        front: "Frage?".into(),
        back: "Antwort.".into(),
        source_chunk_ids: vec![f.chunks[0].id.clone()],
        generator_model: None,
    };
    f.db.insert_card(&c).unwrap();
    assert_eq!(f.db.due_card_ids(&f.subject.id, 0, 10).unwrap().len(), 1);
    f.db.flag(super::FlagKind::Card, &c.id, "falsch").unwrap();
    assert!(f.db.due_card_ids(&f.subject.id, 0, 10).unwrap().is_empty());
    f.db.unflag(super::FlagKind::Card, &c.id).unwrap();
    f.db.review_card(&Sm2, &c.id, Rating::Good, None, 0)
        .unwrap();
    assert_eq!(f.db.due_card_ids(&f.subject.id, DAY, 10).unwrap().len(), 1);
}

/// SYNTHETISCH: Karten zählen unter der KI, die sie erzeugt hat (#142); alte ohne Angabe unter „unbekannt“.
#[test]
fn cards_are_counted_per_generator_model() {
    let mut f = fixture();
    for (front, model) in [
        ("A?", Some("Ollama (x)")),
        ("B?", Some("Ollama (x)")),
        ("C?", None),
    ] {
        f.db.insert_card(&Card {
            id: ids::new_id("card"),
            subject_id: f.subject.id.clone(),
            front: front.into(),
            back: "Antwort.".into(),
            source_chunk_ids: vec![f.chunks[0].id.clone()],
            generator_model: model.map(Into::into),
        })
        .unwrap();
    }
    let stats = f.db.flag_stats().unwrap();
    let get = |m: &str| {
        stats
            .iter()
            .find(|s| s.kind == "card" && s.model == m)
            .map(|s| s.total)
    };
    assert_eq!(get("Ollama (x)"), Some(2));
    assert_eq!(get("unbekannt"), Some(1));
}
