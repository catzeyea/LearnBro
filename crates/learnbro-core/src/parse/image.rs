//! Bilder (Fotos, Scans) als Material (#122, #143): Text per OCR, austauschbar hinter [`Ocr`].

use super::ocr::{Ocr, TesseractCli};
use super::{Page, Parser};
use crate::error::{Error, Result};

/// Endungen, die Tesseract über Leptonica lesen kann.
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "tif", "tiff", "bmp"];

/// Bild → Text über eine OCR-Engine. Ein Bild ist eine Seite.
pub struct ImageParser<O: Ocr = TesseractCli> {
    ocr: O,
}

impl ImageParser<TesseractCli> {
    /// Mit Tesseract (Deutsch, `deu`).
    pub fn tesseract() -> Self {
        Self::new(TesseractCli::default())
    }
}

impl<O: Ocr> ImageParser<O> {
    pub fn new(ocr: O) -> Self {
        Self { ocr }
    }
}

impl<O: Ocr> Parser for ImageParser<O> {
    fn name(&self) -> &'static str {
        "image"
    }

    fn extensions(&self) -> &'static [&'static str] {
        IMAGE_EXTENSIONS
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<Page>> {
        if !self.ocr.is_available() {
            return Err(Error::Parse(format!(
                "Texterkennung nicht möglich: {} ist nicht installiert oder die Sprachdatei „deu“ fehlt",
                self.ocr.name()
            )));
        }
        let text = self.ocr.recognize(bytes)?;
        Ok(vec![Page {
            number: Some(1),
            text: text.trim().to_string(),
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SYNTHETISCH: feste Antwort statt echter Texterkennung.
    struct FakeOcr {
        available: bool,
    }

    impl Ocr for FakeOcr {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn is_available(&self) -> bool {
            self.available
        }
        fn recognize(&self, _image: &[u8]) -> Result<String> {
            Ok("  Ohmsches Gesetz: U = R * I \n".into())
        }
    }

    #[test]
    fn recognizes_text_as_one_page() {
        let p = ImageParser::new(FakeOcr { available: true });
        let pages = p.parse(b"bild").unwrap();
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].number, Some(1));
        assert_eq!(pages[0].text, "Ohmsches Gesetz: U = R * I");
    }

    #[test]
    fn missing_engine_gives_clear_error() {
        let p = ImageParser::new(FakeOcr { available: false });
        let err = p.parse(b"bild").unwrap_err().to_string();
        assert!(err.contains("nicht installiert"), "{err}");
    }

    #[test]
    fn handles_common_image_extensions() {
        let p = ImageParser::new(FakeOcr { available: true });
        for e in ["png", "jpg", "jpeg"] {
            assert!(p.extensions().contains(&e));
        }
    }
}
