//! Chunking: Seiten → Textstücke für Suche und Quellenangaben.
//!
//! Vorläufige, einfache Strategie (die richtige kommt mit #12):
//! - Text normalisieren (Leerraum, Silbentrennung am Zeilenende).
//! - Absätze (Leerzeile) sammeln, bis ein Chunk etwa [`TARGET_CHARS`] hat.
//!   Ein Chunk darf über Seitengrenzen gehen, `page_from`/`page_to` halten
//!   den Bereich fest.
//! - Absätze über [`MAX_CHARS`] werden an Satz- bzw. Wortgrenzen geteilt.
//! - Leere Seiten (Scans ohne Text) ergeben keine Chunks.

use crate::db::NewChunk;

use super::Page;

/// Zielgröße eines Chunks in Zeichen.
pub const TARGET_CHARS: usize = 1200;
/// Harte Obergrenze eines Chunks in Zeichen.
pub const MAX_CHARS: usize = 2000;

/// Normalisiert Text: einheitliche Zeilenenden, Leerzeichen zusammengefasst,
/// am Zeilenende getrennte Wörter („Netz-\nwerk“) wieder zusammengefügt,
/// höchstens eine Leerzeile zwischen Absätzen.
pub fn normalize(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n");
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            if blank > 0 {
                out.push_str("\n\n");
            } else if out.ends_with('-')
                && out[..out.len() - 1]
                    .chars()
                    .last()
                    .is_some_and(char::is_alphabetic)
                && line.chars().next().is_some_and(char::is_lowercase)
            {
                // Silbentrennung: Bindestrich entfernen, direkt anschließen
                out.pop();
            } else {
                out.push('\n');
            }
        }
        blank = 0;
        out.push_str(&line);
    }
    out
}

/// Teilt einen zu langen Absatz an Satz- oder Wortgrenzen.
fn split_long(par: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = par;
    while rest.chars().count() > MAX_CHARS {
        let limit = rest
            .char_indices()
            .nth(TARGET_CHARS)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let window = &rest[..limit];
        let cut = window
            .rfind(". ")
            .map(|i| i + 1)
            .or_else(|| window.rfind(char::is_whitespace))
            .filter(|&i| i > 0)
            .unwrap_or(limit);
        parts.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim_start();
    }
    if !rest.trim().is_empty() {
        parts.push(rest.trim().to_string());
    }
    parts
}

/// Macht aus Seiten Chunks (in Reihenfolge).
pub fn chunk_pages(pages: &[Page]) -> Vec<NewChunk> {
    let mut chunks = Vec::new();
    let mut buf = String::new();
    let mut from: Option<i64> = None;
    let mut to: Option<i64> = None;

    let flush = |buf: &mut String,
                 from: &mut Option<i64>,
                 to: &mut Option<i64>,
                 chunks: &mut Vec<NewChunk>| {
        if !buf.trim().is_empty() {
            chunks.push(NewChunk {
                text: std::mem::take(buf),
                page_from: *from,
                page_to: *to,
            });
        }
        buf.clear();
        *from = None;
        *to = None;
    };

    for page in pages {
        let text = normalize(&page.text);
        for par in text.split("\n\n").flat_map(split_long) {
            let len = buf.chars().count();
            if len > 0 && len + par.chars().count() + 2 > TARGET_CHARS {
                flush(&mut buf, &mut from, &mut to, &mut chunks);
            }
            if !buf.is_empty() {
                buf.push_str("\n\n");
            }
            buf.push_str(&par);
            if from.is_none() {
                from = page.number;
            }
            to = page.number;
        }
    }
    flush(&mut buf, &mut from, &mut to, &mut chunks);
    chunks
}
