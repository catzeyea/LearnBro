//! Fotos von Mitschriften, Tafelbildern oder Themenzetteln als Quelle einer Arbeit (#143).
//!
//! Zwei Schritte, damit der erkannte Text vor dem Speichern geprüft und korrigiert werden
//! kann: [`recognize`] liest das Foto (nur Text zurück, nichts gespeichert), [`save`] legt den
//! (korrigierten) Text als Material des Fachs an und ordnet es der Arbeit zu. Der Text wird wie
//! jedes Material in Chunks geteilt und erscheint damit in Themensuche und Chat.

use std::path::Path;

use sha2::{Digest, Sha256};

use super::local::LOCAL_SOURCE_ID;
use super::{extension, LOCAL_IMAGE_EXTENSIONS};
use crate::db::{Db, NewItem};
use crate::error::{Error, Result};
use crate::model::{ItemKind, ItemStatus, Source, SourceType};
use crate::parse::chunk::chunk_pages;
use crate::parse::ocr::Ocr;
use crate::parse::Page;

/// Größenlimit wie beim Import (50 MB).
pub const MAX_PHOTO_BYTES: u64 = 50 * 1024 * 1024;

/// Erkannter Text mit Hinweis zur Qualität.
#[derive(Debug, Clone, PartialEq)]
pub struct Recognized {
    pub text: String,
    /// Hinweis bei schlechter Erkennung (zu kurz, viele Sonderzeichen), sonst `None`.
    pub warning: Option<String>,
}

/// Grobe Qualitätsprüfung: wenig Text oder viel Müll deutet auf ein unscharfes Foto hin.
pub fn quality_warning(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return Some(
            "Es wurde kein Text erkannt. Ist das Foto scharf, gerade und gut beleuchtet?".into(),
        );
    }
    let chars = t.chars().filter(|c| !c.is_whitespace()).count();
    let letters = t.chars().filter(|c| c.is_alphanumeric()).count();
    if chars < 20 {
        return Some(
            "Nur sehr wenig Text erkannt. Prüfe den Text unten und ergänze, was fehlt.".into(),
        );
    }
    if (letters as f64) / (chars as f64) < 0.6 {
        return Some("Die Erkennung wirkt unsicher (viele Sonderzeichen). Bitte den Text unten prüfen und korrigieren.".into());
    }
    None
}

/// Liest ein Foto per OCR. Prüft Endung und Größe vorher mit verständlicher Meldung.
pub fn recognize(path: &Path, ocr: &dyn Ocr, max_bytes: u64) -> Result<Recognized> {
    let ext = extension(&path.to_string_lossy());
    if !LOCAL_IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        return Err(Error::InvalidInput(format!(
            "„{}“ ist kein unterstütztes Bild (erlaubt: {})",
            path.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default(),
            LOCAL_IMAGE_EXTENSIONS.join(", ")
        )));
    }
    let meta = std::fs::metadata(path)
        .map_err(|e| Error::InvalidInput(format!("{} nicht lesbar: {e}", path.display())))?;
    if meta.len() > max_bytes {
        return Err(Error::InvalidInput(format!(
            "Das Foto ist zu groß ({:.1} MB, erlaubt sind {} MB).",
            meta.len() as f64 / 1_048_576.0,
            max_bytes / 1_048_576
        )));
    }
    if !ocr.is_available() {
        return Err(Error::Parse(format!(
            "Texterkennung nicht möglich: {} ist nicht installiert oder die Sprachdatei „deu“ fehlt",
            ocr.name()
        )));
    }
    let text = ocr.recognize(&std::fs::read(path)?)?.trim().to_string();
    let warning = quality_warning(&text);
    Ok(Recognized { text, warning })
}

/// Speichert den (korrigierten) Text als Material des Fachs der Arbeit und ordnet es zu.
/// Gibt die ID des neuen Eintrags zurück.
pub fn save(db: &mut Db, assessment_id: &str, title: &str, text: &str) -> Result<String> {
    let a = db
        .assessment_get(assessment_id)?
        .ok_or_else(|| Error::NotFound("Arbeit".into()))?;
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::InvalidInput("Der Text ist leer.".into()));
    }
    let title = match title.trim() {
        "" => "Foto-Mitschrift",
        t => t,
    };
    db.upsert_source(&Source {
        id: LOCAL_SOURCE_ID.into(),
        source_type: SourceType::Upload,
        base_url: None,
        name: "Lokale Dateien".into(),
    })?;
    let hash: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let item = db.upsert_item(&NewItem {
        subject_id: a.subject_id,
        source_id: LOCAL_SOURCE_ID.into(),
        remote_id: format!("foto:{assessment_id}:{}", &hash[..16]),
        kind: ItemKind::File,
        title: format!("{title} (Foto)"),
        section: Some(a.title),
        mime: Some("text/plain".into()),
        content_hash: Some(hash),
        remote_modified: None,
        url: None,
    })?;
    let chunks = chunk_pages(&[Page {
        number: None,
        text: text.to_string(),
    }]);
    if chunks.is_empty() {
        return Err(Error::InvalidInput("Der Text ist leer.".into()));
    }
    db.replace_chunks(&item.id, &chunks)?;
    db.set_item_status(&item.id, ItemStatus::Parsed, None)?;
    db.assessment_add_item(assessment_id, &item.id)?;
    Ok(item.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assessment::AssessmentInput;

    /// SYNTHETISCH.
    struct FakeOcr(&'static str, bool);
    impl Ocr for FakeOcr {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn is_available(&self) -> bool {
            self.1
        }
        fn recognize(&self, _: &[u8]) -> Result<String> {
            Ok(self.0.into())
        }
    }

    fn tmp(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lb_photo_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    const GOOD: &str =
        "Das Ohmsche Gesetz beschreibt den Zusammenhang von Spannung, Strom und Widerstand.";

    #[test]
    fn recognizes_a_photo_and_trims() {
        let p = tmp("tafel.JPG", b"x");
        let r = recognize(&p, &FakeOcr("  Das Ohmsche Gesetz beschreibt den Zusammenhang von Spannung, Strom und Widerstand. \n", true), MAX_PHOTO_BYTES).unwrap();
        assert_eq!(r.text, GOOD);
        assert!(r.warning.is_none());
    }

    #[test]
    fn rejects_wrong_type_too_large_and_missing_engine() {
        let pdf = tmp("a.pdf", b"x");
        assert!(recognize(&pdf, &FakeOcr(GOOD, true), MAX_PHOTO_BYTES)
            .unwrap_err()
            .to_string()
            .contains("kein unterstütztes Bild"));
        let big = tmp("a.png", &[0u8; 11]);
        let e = recognize(&big, &FakeOcr(GOOD, true), 10)
            .unwrap_err()
            .to_string();
        assert!(e.contains("zu groß"), "{e}");
        let ok = tmp("a.png", b"x");
        assert!(recognize(&ok, &FakeOcr(GOOD, false), MAX_PHOTO_BYTES)
            .unwrap_err()
            .to_string()
            .contains("nicht installiert"));
    }

    #[test]
    fn warns_on_poor_recognition() {
        assert!(quality_warning("").unwrap().contains("kein Text"));
        assert!(quality_warning("ab c").unwrap().contains("wenig"));
        assert!(quality_warning("§$%&/()=?!§$%&/()=?!§$%&/()=?!§$ ab")
            .unwrap()
            .contains("unsicher"));
        assert!(quality_warning(GOOD).is_none());
    }

    #[test]
    fn saved_text_becomes_material_of_the_assessment_with_chunks() {
        let mut db = Db::open_in_memory().unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let a = db
            .assessment_create(&AssessmentInput {
                subject_id: s.id.clone(),
                title: "KA 2".into(),
                kind: "klassenarbeit".into(),
                ..AssessmentInput::default()
            })
            .unwrap();
        let id = save(&mut db, &a.id, " Tafelbild ", GOOD).unwrap();
        let items = db.assessment_items(&a.id).unwrap();
        assert_eq!(items, [(id.clone(), "Tafelbild (Foto)".to_string())]);
        assert_eq!(db.list_items(&s.id).unwrap().len(), 1);
        assert!(!db.list_chunks(&id).unwrap().is_empty());
        // Gleicher Text noch einmal: dasselbe Material, keine Doppelung.
        let again = save(&mut db, &a.id, "Tafelbild", GOOD).unwrap();
        assert_eq!(again, id);
        assert_eq!(db.assessment_items(&a.id).unwrap().len(), 1);
        assert!(save(&mut db, &a.id, "x", "   ").is_err());
        assert!(save(&mut db, "gibt-es-nicht", "x", GOOD).is_err());
        // Mit der Arbeit verschwindet nur die Zuordnung, nicht das Material.
        db.assessment_delete(&a.id).unwrap();
        assert_eq!(db.list_items(&s.id).unwrap().len(), 1);
    }
}
