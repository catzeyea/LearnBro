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
//! - Bilder (PNG, JPEG, TIFF, BMP): Text per OCR (Tesseract als externes Programm, #122).
//!
//! PPTX und ODT werden schon heruntergeladen, haben aber noch keinen Parser.

pub mod chunk;
pub mod docx;
pub mod html;
pub mod image;
pub mod ocr;
pub mod pdf;
pub mod text;

use crate::error::Result;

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
        Box::new(image::ImageParser::tesseract()),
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

#[cfg(test)]
pub(crate) mod tests;
