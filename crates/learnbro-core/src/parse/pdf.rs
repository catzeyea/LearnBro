//! PDF-Parser über `pdf-extract` (https://docs.rs/pdf-extract/0.12).

use super::{Page, Parser};
use crate::error::{Error, Result};

/// PDF → Text pro Seite.
pub struct PdfParser;

impl Parser for PdfParser {
    fn name(&self) -> &'static str {
        "pdf"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["pdf"]
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<Page>> {
        // pdf-extract kann bei kaputten oder exotischen PDFs paniken statt
        // einen Fehler zu liefern. Eine Datei darf nie den ganzen Import
        // abbrechen, deshalb wird die Panik hier in einen Fehler umgewandelt.
        let result =
            std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes));
        let pages = match result {
            Ok(Ok(pages)) => pages,
            Ok(Err(e)) => return Err(Error::Parse(format!("PDF nicht lesbar: {e}"))),
            Err(_) => return Err(Error::Parse("PDF nicht lesbar (Parser abgestürzt)".into())),
        };
        Ok(pages
            .into_iter()
            .enumerate()
            .map(|(i, text)| Page {
                number: Some(i as i64 + 1),
                text,
            })
            .collect())
    }
}
