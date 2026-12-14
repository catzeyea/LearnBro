//! Parser: Datei → Text mit Seitenangaben, danach [`chunk`] → Chunks.
//!
//! Austauschbar hinter dem Trait [`Parser`] (siehe CLAUDE.md, Architektur).
//! Erste Auswahl, bis der Parser-Vergleich an echten PDFs (#11) steht:
//! - PDF: `pdf-extract` (https://docs.rs/pdf-extract), seitenweise über
//!   `extract_text_from_mem_by_pages`. Reiner Rust-Code, keine externe Software.
//! - DOCX: ZIP öffnen (`zip`, https://docs.rs/zip) und `word/document.xml`
//!   mit `quick-xml` (https://docs.rs/quick-xml) lesen. DOCX kennt keine
//!   festen Seiten, deshalb ohne Seitenzahl.
//! - TXT/MD: direkt als UTF-8.
//!
//! PPTX und ODT werden schon heruntergeladen, haben aber noch keinen Parser.

pub mod chunk;
pub mod docx;
pub mod html;
pub mod ocr;
pub mod pdf;
pub mod text;

use crate::error::{Error, Result};

/// Text einer Seite (bzw. des ganzen Dokuments, wenn es keine Seiten kennt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Seitennummer ab 1, `None` bei Formaten ohne feste Seiten.
    pub number: Option<i64>,
    pub text: String,
}

/// Holt Text aus einem Dateiformat.
pub trait Parser {
    /// Kurzname für Ausgaben, z.B. `pdf`.
    fn name(&self) -> &'static str;
    /// Dateiendungen (klein, ohne Punkt), die dieser Parser versteht.
    fn extensions(&self) -> &'static [&'static str];
    /// Liest den Text. Darf leere Seiten liefern (z.B. bei Scans).
    fn parse(&self, bytes: &[u8]) -> Result<Vec<Page>>;
}

/// Alle eingebauten Parser.
pub fn default_parsers() -> Vec<Box<dyn Parser>> {
    vec![
        Box::new(pdf::PdfParser),
        Box::new(docx::DocxParser),
        Box::new(text::TextParser),
    ]
}

/// Sucht den Parser für eine Dateiendung (Groß-/Kleinschreibung egal).
pub fn parser_for<'a>(parsers: &'a [Box<dyn Parser>], ext: &str) -> Option<&'a dyn Parser> {
    let ext = ext.to_ascii_lowercase();
    parsers
        .iter()
        .find(|p| p.extensions().contains(&ext.as_str()))
        .map(|b| b.as_ref())
}

/// Größte Datei, die [`read_text`] annimmt.
const READ_LIMIT: u64 = 50 * 1024 * 1024;

/// Liest nur den Text einer Datei, ohne etwas zu speichern (z. B. ein
/// Themenzettel, #128). Bilder gehen durch die Texterkennung.
pub fn read_text(path: &std::path::Path, ocr: &dyn ocr::Ocr) -> Result<String> {
    if std::fs::metadata(path)?.len() > READ_LIMIT {
        return Err(Error::TooLarge { limit: READ_LIMIT });
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes = std::fs::read(path)?;
    let text = if ["png", "jpg", "jpeg"].contains(&ext.as_str()) {
        ocr.recognize(&bytes)?
    } else {
        let parsers = default_parsers();
        let parser = parser_for(&parsers, &ext).ok_or_else(|| {
            Error::InvalidInput("Bitte eine Text-, Word-, PDF- oder Bilddatei wählen".into())
        })?;
        let pages = parser.parse(&bytes)?;
        pages
            .into_iter()
            .map(|p| p.text)
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    let text = chunk::normalize(&text);
    if text.is_empty() {
        return Err(Error::Parse(
            "Kein Text gefunden. Einen Scan bitte als Bild (PNG oder JPG) wählen".into(),
        ));
    }
    Ok(text)
}

#[cfg(test)]
pub(crate) mod tests;
