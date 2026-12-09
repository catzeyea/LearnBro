//! Tests der Lernzettel-Formate (#21). Alle Daten SYNTHETISCH.

use super::tests::{setup, ScriptedLlm, DRAFT};
use super::*;

#[test]
fn every_style_uses_its_own_template_and_keeps_grounding() {
    let styles = [
        (Style::Glossary, "Format Glossar"),
        (Style::CheatSheet, "Format Cheat-Sheet"),
        (Style::Mindmap, "mermaid"),
        (Style::Comparison, "Markdown-Tabelle"),
        (Style::Beginner, "Format Einsteiger"),
    ];
    for (style, marker) in styles {
        let (mut db, s, item) = setup();
        let m = ScriptedLlm::new(&[DRAFT]);
        let g = generate_styled(
            &mut db,
            &s,
            Models::single(&m),
            &Scope::Item { item_id: &item },
            None,
            Length::Normal,
            style,
            false,
            &mut |_| {},
        )
        .unwrap();
        let sys = m.seen.borrow()[0].system.clone().unwrap();
        assert!(sys.contains(marker), "{style:?}: {sys}");
        assert!(
            !sys.contains("Prüfungsfallen: typische Verwechslungen") || style == Style::Standard
        );
        // Quellenpflicht gilt für jedes Format: Abschnitte ohne Quelle fliegen raus
        assert_eq!(g.dropped, vec!["Erfunden", "Falsche Nummer"], "{style:?}");
        assert!(g
            .sheet
            .sections
            .iter()
            .all(|s| !s.source_chunk_ids.is_empty()));
    }
}

#[test]
fn standard_style_keeps_the_default_template() {
    let (mut db, s, item) = setup();
    let m = ScriptedLlm::new(&[DRAFT]);
    generate(
        &mut db,
        &s,
        Models::single(&m),
        &Scope::Item { item_id: &item },
        None,
        Length::Normal,
        false,
        &mut |_| {},
    )
    .unwrap();
    let sys = m.seen.borrow()[0].system.clone().unwrap();
    assert!(sys.contains("Prüfungsfallen"));
    assert!(!sys.contains("Format Glossar"));
}
