//! Fortschritts-Ampel pro Thema einer Arbeit (#141): wie sicher bist du bei diesem Thema?
//!
//! Schätzung, keine Garantie. Grundlage sind die Antworten auf Karten (ReviewLog) und in
//! Probeprüfungen, deren Quell-Chunks zu den Lernstellen des Themas gehören (KI-Themensuche,
//! `topic_hits`). Eine Antwort gilt als verfehlt wie in [`crate::weakness`]: Karte mit Bewertung
//! unter 3, Prüfungsantwort mit weniger als der Hälfte der Punkte.
//!
//! Schwellen (Annahme, gleiche Mindestzahl wie bei den Schwachstellen):
//! - weniger als [`crate::weakness::MIN_REVIEWS`] Antworten oder keine Lernstellen: grau
//! - Fehlerquote ab [`RED_RATE`]: rot
//! - Fehlerquote ab [`YELLOW_RATE`]: gelb
//! - sonst: grün

use crate::db::Db;
use crate::error::{Error, Result};
use crate::weakness::MIN_REVIEWS;

/// Ab dieser Fehlerquote: rot (entspricht [`crate::weakness::WEAK_RATE`]).
pub const RED_RATE: f64 = 0.4;
/// Ab dieser Fehlerquote: gelb.
pub const YELLOW_RATE: f64 = 0.2;

/// Farbe der Ampel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
    /// Noch zu wenig Daten.
    Gray,
}

impl Light {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Red => "red",
            Self::Gray => "gray",
        }
    }

    /// Text neben dem Symbol (nicht nur Farbe).
    pub fn label(self) -> &'static str {
        match self {
            Self::Green => "Sicher",
            Self::Yellow => "Teils sicher",
            Self::Red => "Unsicher",
            Self::Gray => "Noch keine Daten",
        }
    }
}

/// Zahlen zu einem Thema.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Activity {
    pub topic: String,
    /// Lernstellen (Quellen) der Themensuche zu diesem Thema.
    pub spots: i64,
    /// Karten, die auf diese Stellen zeigen.
    pub cards: i64,
    /// Antworten auf Karten und in Prüfungen.
    pub answers: i64,
    /// Davon verfehlt.
    pub failures: i64,
}

/// Ampel eines Themas samt Erklärung.
#[derive(Debug, Clone, PartialEq)]
pub struct TopicLight {
    pub topic: String,
    pub light: Light,
    pub cards: i64,
    pub answers: i64,
    pub failures: i64,
    /// Erklärung in einem Satz (für den Klick auf die Ampel).
    pub explanation: String,
}

/// Bewertet die Zahlen eines Themas.
pub fn classify(a: &Activity) -> TopicLight {
    let (light, explanation) = if a.spots == 0 {
        (
            Light::Gray,
            "Zu diesem Thema gibt es noch keine Lernstellen. Starte „Das solltest du lernen“, dann kann die Ampel Karten und Aufgaben zuordnen.".to_string(),
        )
    } else if a.answers < MIN_REVIEWS {
        (
            Light::Gray,
            format!(
                "Erst {} von {} Antworten zu diesem Thema. Übe ein wenig, dann sagt die Ampel mehr.",
                a.answers, MIN_REVIEWS
            ),
        )
    } else {
        let rate = a.failures as f64 / a.answers as f64;
        let pct = (rate * 100.0).round() as i64;
        let light = if rate >= RED_RATE {
            Light::Red
        } else if rate >= YELLOW_RATE {
            Light::Yellow
        } else {
            Light::Green
        };
        (
            light,
            format!(
                "{} von {} Antworten waren falsch ({pct} %). Rot ab {} %, gelb ab {} %. Das ist eine Schätzung.",
                a.failures,
                a.answers,
                (RED_RATE * 100.0) as i64,
                (YELLOW_RATE * 100.0) as i64
            ),
        )
    };
    TopicLight {
        topic: a.topic.clone(),
        light,
        cards: a.cards,
        answers: a.answers,
        failures: a.failures,
        explanation,
    }
}

/// Ampeln aller Themen einer Arbeit, in der Reihenfolge der Themen.
pub fn for_assessment(db: &Db, assessment_id: &str) -> Result<Vec<TopicLight>> {
    let a = db
        .assessment_get(assessment_id)?
        .ok_or_else(|| Error::NotFound("Arbeit".into()))?;
    let activity = db.topic_activity(assessment_id)?;
    Ok(a.topics
        .iter()
        .map(|t| {
            let found = activity
                .iter()
                .find(|x| x.topic.eq_ignore_ascii_case(t))
                .cloned()
                .unwrap_or_default();
            classify(&Activity {
                topic: t.clone(),
                ..found
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(spots: i64, answers: i64, failures: i64) -> Activity {
        Activity {
            topic: "TCP".into(),
            spots,
            cards: 3,
            answers,
            failures,
        }
    }

    #[test]
    fn thresholds() {
        assert_eq!(classify(&act(0, 50, 0)).light, Light::Gray);
        assert_eq!(classify(&act(2, 4, 4)).light, Light::Gray);
        assert_eq!(classify(&act(2, 10, 0)).light, Light::Green);
        assert_eq!(classify(&act(2, 10, 1)).light, Light::Green);
        assert_eq!(classify(&act(2, 10, 2)).light, Light::Yellow);
        assert_eq!(classify(&act(2, 10, 3)).light, Light::Yellow);
        assert_eq!(classify(&act(2, 10, 4)).light, Light::Red);
    }

    #[test]
    fn explanations_name_the_numbers_and_are_marked_as_estimate() {
        let e = classify(&act(2, 10, 4)).explanation;
        assert!(e.contains("4 von 10"), "{e}");
        assert!(e.contains("Schätzung"), "{e}");
        assert!(classify(&act(0, 0, 0)).explanation.contains("Lernstellen"));
        assert!(classify(&act(1, 2, 0)).explanation.contains("2 von 5"));
    }

    #[test]
    fn labels_do_not_rely_on_color_alone() {
        for l in [Light::Green, Light::Yellow, Light::Red, Light::Gray] {
            assert!(!l.label().is_empty());
        }
    }

    /// SYNTHETISCH: Karten auf den Lernstellen eines Themas färben dessen Ampel.
    #[test]
    fn lights_follow_the_answers_on_cards_that_cite_the_spots() {
        use crate::assessment::AssessmentInput;
        use crate::db::{NewChunk, NewItem};
        use crate::model::{Card, ItemKind, Source, SourceType};
        use crate::studyplan::{Priority, Recommendation};
        let mut db = Db::open_in_memory().unwrap();
        db.upsert_source(&Source {
            id: "src_s".into(),
            source_type: SourceType::Upload,
            base_url: None,
            name: "synthetisch".into(),
        })
        .unwrap();
        let subject = db.create_subject("LF7").unwrap();
        let item = db
            .upsert_item(&NewItem {
                subject_id: subject.id.clone(),
                source_id: "src_s".into(),
                remote_id: "r1".into(),
                kind: ItemKind::File,
                title: "Netze.pdf".into(),
                section: None,
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        let chunks: Vec<NewChunk> = ["TCP baut Verbindungen auf.", "MQTT nutzt einen Broker."]
            .iter()
            .map(|t| NewChunk {
                text: t.to_string(),
                page_from: None,
                page_to: None,
            })
            .collect();
        db.replace_chunks(&item.id, &chunks).unwrap();
        let chunks = db.list_chunks(&item.id).unwrap();
        let a = db
            .assessment_create(&AssessmentInput {
                subject_id: subject.id.clone(),
                title: "KA".into(),
                kind: "test".into(),
                topics: vec!["TCP".into(), "MQTT".into(), "Subnetze".into()],
                ..AssessmentInput::default()
            })
            .unwrap();
        let rec = |topic: &str, chunk: &str| Recommendation {
            topic: topic.into(),
            priority: Priority::Should,
            reason: "x".into(),
            chunk_ids: vec![chunk.into()],
        };
        db.topic_hits_replace(
            &a.id,
            &a.topics,
            &[rec("TCP", &chunks[0].id), rec("MQTT", &chunks[1].id)],
            &[],
            "Fake",
        )
        .unwrap();
        let card = |front: &str, chunk: &str| Card {
            id: crate::ids::new_id("card"),
            subject_id: subject.id.clone(),
            front: front.into(),
            back: "A".into(),
            source_chunk_ids: vec![chunk.into()],
            generator_model: None,
        };
        let c1 = card("TCP?", &chunks[0].id);
        let c2 = card("MQTT?", &chunks[1].id);
        db.insert_card(&c1).unwrap();
        db.insert_card(&c2).unwrap();
        for _ in 0..4 {
            db.record_review_for_test(&c1.id, 5);
        }
        db.record_review_for_test(&c1.id, 1); // 1 von 5 falsch = 20 % → gelb
        for _ in 0..2 {
            db.record_review_for_test(&c2.id, 5); // erst 2 Antworten → grau
        }
        let lights = for_assessment(&db, &a.id).unwrap();
        let by = |t: &str| lights.iter().find(|l| l.topic == t).unwrap();
        assert_eq!(by("TCP").light, Light::Yellow);
        assert_eq!(by("TCP").answers, 5);
        assert_eq!(by("MQTT").light, Light::Gray);
        assert_eq!(by("Subnetze").light, Light::Gray);
        assert!(by("Subnetze").explanation.contains("Lernstellen"));
        // Gemeldete Karten zählen nicht mehr.
        db.flag(crate::db::FlagKind::Card, &c1.id, "falsch")
            .unwrap();
        assert_eq!(for_assessment(&db, &a.id).unwrap()[0].cards, 0);
    }
}
