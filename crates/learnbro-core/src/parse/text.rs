//! Reine Textdateien (TXT, Markdown).

use super::{Page, Parser};
use crate::error::Result;

/// TXT/MD → ein Text ohne Seiten. Ungültiges UTF-8 wird ersetzt statt abgelehnt.
pub struct TextParser;

impl Parser for TextParser {
    fn name(&self) -> &'static str {
        "text"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["txt", "md"]
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<Page>> {
        let text = String::from_utf8_lossy(bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        Ok(vec![Page {
            number: None,
            text: text.to_string(),
        }])
    }
}
