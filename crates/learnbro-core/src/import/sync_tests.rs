//! Tests der Update-Prüfung (#10). Alle Daten SYNTHETISCH.

use super::tests::*;
use super::*;
use crate::parse::tests::synthetic_pdf;

// ---------- Auto-Sync: Prüfen ohne Download (#10) ----------

#[test]
fn sync_check_reports_new_and_changed_without_downloading() {
    use super::sync::check_updates;
    let (mut db, subject, dir) = setup();
    let src = FakeSource::new();
    src.add_file("A.pdf", 100, synthetic_pdf(&["Synth A"]));
    src.add_file("B.pdf", 100, synthetic_pdf(&["Synth B"]));
    src.listing
        .borrow_mut()
        .entries
        .push(RemoteEntry::Text(RemoteText {
            remote_id: "label1".into(),
            title: "Hinweis".into(),
            section: None,
            kind: ItemKind::Text,
            html: "<p>Synthetischer Hinweis</p>".into(),
            modified: None,
        }));
    let opts = ImportOptions::default();

    // Vor dem ersten Import ist alles neu, nichts wird geladen.
    let r = check_updates(&db, &src, &subject, &opts).unwrap();
    assert_eq!(r.new.len(), 3);
    assert!(r.has_updates());
    assert_eq!(src.fetch_count(), 0);

    import(&mut db, &src, &subject, &dir, &opts).unwrap();
    let before = src.fetch_count();
    let r = check_updates(&db, &src, &subject, &opts).unwrap();
    assert!(!r.has_updates(), "{r:?}");
    assert_eq!(r.unchanged, 3);

    // B geändert, C neu (plus .msi, das nie importiert wird), Label-Text geändert
    src.set_file("B.pdf", 200, synthetic_pdf(&["Synth B neu"]));
    src.add_file("C.pdf", 100, synthetic_pdf(&["Synth C"]));
    src.add_file("Setup.msi", 100, vec![0u8; 4]);
    if let RemoteEntry::Text(t) = &mut src.listing.borrow_mut().entries[2] {
        t.html = "<p>Neuer Hinweis</p>".into();
    }
    let r = check_updates(&db, &src, &subject, &opts).unwrap();
    assert_eq!(
        r.new.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        ["C.pdf"]
    );
    let mut changed: Vec<_> = r.changed.iter().map(|c| c.title.as_str()).collect();
    changed.sort();
    assert_eq!(changed, ["B.pdf", "Hinweis"]);
    assert_eq!(r.unchanged, 1);
    assert_eq!(r.not_importable, 1);
    assert_eq!(src.fetch_count(), before, "Prüfen lädt nichts herunter");
}
