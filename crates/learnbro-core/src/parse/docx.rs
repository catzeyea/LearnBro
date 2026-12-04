//! DOCX-Parser.
//!
//! Eine DOCX-Datei ist ein ZIP-Archiv; der Haupttext steht in
//! `word/document.xml` (Office Open XML, ECMA-376). Absätze sind `<w:p>`,
//! Text steht in `<w:t>`, Tabulatoren `<w:tab/>`, Zeilenumbrüche `<w:br/>`.
//! Tabellenzellen (`<w:tc>`) werden mit ` | ` getrennt, damit Tabellen
//! lesbar bleiben.

use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;

use super::{Page, Parser};
use crate::error::{Error, Result};

/// Obergrenze für entpacktes `document.xml` (Schutz vor ZIP-Bomben).
const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;

/// DOCX → ein Text ohne Seiten.
pub struct DocxParser;

impl Parser for DocxParser {
    fn name(&self) -> &'static str {
        "docx"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["docx"]
    }

    fn parse(&self, bytes: &[u8]) -> Result<Vec<Page>> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| Error::Parse(format!("DOCX ist kein gültiges ZIP: {e}")))?;
        let entry = zip
            .by_name("word/document.xml")
            .map_err(|_| Error::Parse("DOCX ohne word/document.xml".into()))?;
        let mut xml = String::new();
        entry
            .take(MAX_XML_BYTES + 1)
            .read_to_string(&mut xml)
            .map_err(|e| Error::Parse(format!("DOCX nicht lesbar: {e}")))?;
        if xml.len() as u64 > MAX_XML_BYTES {
            return Err(Error::Parse("DOCX-Inhalt ist zu groß".into()));
        }
        Ok(vec![Page {
            number: None,
            text: document_xml_to_text(&xml)?,
        }])
    }
}

fn entity(name: &str) -> Option<char> {
    match name {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    }
}

/// Wandelt `word/document.xml` in Text um (ein Absatz pro Zeile).
pub fn document_xml_to_text(xml: &str) -> Result<String> {
    let mut reader = Reader::from_str(xml);
    let mut out = String::new();
    let mut in_text = false;
    let mut cell_has_text = false;
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| Error::Parse(format!("DOCX-XML fehlerhaft: {e}")))?;
        match ev {
            Event::Start(e) => match e.local_name().as_ref() {
                "t" => in_text = true,
                "tc" => cell_has_text = false,
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_text = false,
                "p" => out.push('\n'),
                "tc" => {
                    // Zellen-Trenner statt Absatz pro Zelle
                    while out.ends_with('\n') {
                        out.pop();
                    }
                    if cell_has_text {
                        out.push_str(" | ");
                    }
                }
                "tr" => {
                    let trimmed = out.trim_end_matches([' ', '|']).len();
                    out.truncate(trimmed);
                    out.push('\n');
                }
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => out.push('\t'),
                "br" | "cr" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) if in_text => {
                let s = t.xml10_content();
                cell_has_text |= !s.trim().is_empty();
                out.push_str(&s);
            }
            Event::GeneralRef(r) if in_text => {
                let c = match r.resolve_char_ref() {
                    Ok(Some(c)) => Some(c),
                    _ => entity(&r),
                };
                if let Some(c) = c {
                    out.push(c);
                    cell_has_text = true;
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}
