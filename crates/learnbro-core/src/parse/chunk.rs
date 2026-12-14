//! Chunking: Seiten → Textstücke für Suche und Quellenangaben.
//!
//! Strategie (#12):
//! - Text normalisieren (Leerraum, Silbentrennung am Zeilenende).
//! - Layout-Zeilenumbrüche innerhalb eines Absatzes werden zu Fließtext
//!   zusammengefügt; Überschriften und Aufzählungspunkte bleiben eigene Zeilen.
//! - Überschriften (`# Titel`, `1.2 Titel`, GROSSBUCHSTABEN-Zeilen) beginnen
//!   einen neuen Chunk, sobald der aktuelle mindestens [`MIN_CHARS`] hat
//!   (sonst wandert die Überschrift in den laufenden Chunk, es entstehen
//!   keine Mini-Chunks).
//! - Innerhalb eines Abschnitts werden Absätze bis etwa [`TARGET_CHARS`]
//!   gesammelt. Wird ein Abschnitt geteilt, beginnt jeder Folge-Chunk wieder
//!   mit der Überschrift. Absätze über [`MAX_CHARS`] werden an Satz- bzw.
//!   Wortgrenzen geteilt.
//! - `page_from`/`page_to` halten den Seitenbereich fest (Chunks dürfen über
//!   Seitengrenzen gehen).
//! - Ausgefiltert werden leere Seiten (Scans), Inhaltsverzeichnisse (Punkt-
//!   linien mit Seitenzahl) und Deckblätter (erste Seite eines Dokuments ab 3 Seiten
//!   Dokuments, kaum Text, kein Satz). Ein zu kurzer Rest am Ende wird an den
//!   letzten Chunk gehängt. Text ohne Seitenzahl (Labels, Aufgaben) bleibt
//!   immer erhalten, auch wenn er kurz ist.
//!
//! Größe: `MAX_CHARS` = 2000 Zeichen sind bei deutschem Text grob 500–700
//! Token. Das passt in die Kontextlänge gängiger Embedding-Modelle; Qwen3-
//! Embedding nennt laut [Ollama](https://ollama.com/library/qwen3-embedding)
//! 32K–40K Token. Bei einem Modell mit kleinerem Fenster (z. B. 2K Token)
//! die Konstanten prüfen.

use crate::db::NewChunk;

use super::Page;

/// Zielgröße eines Chunks in Zeichen.
pub const TARGET_CHARS: usize = 1200;
/// Harte Obergrenze eines Chunks in Zeichen.
pub const MAX_CHARS: usize = 2000;
/// Untergrenze: kleinere Chunks werden mit dem Nachbarn zusammengelegt.
pub const MIN_CHARS: usize = 200;
/// Deckblatt-Schwelle: erste Seite mit weniger Zeichen (ohne Satz) fällt weg.
const COVER_CHARS: usize = 200;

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

/// Eine Zeile als Überschrift erkannt?
fn is_heading(line: &str) -> bool {
    let line = line.trim();
    let n = line.chars().count();
    if n == 0 || n > 80 {
        return false;
    }
    if let Some(rest) = line.strip_prefix('#') {
        return !rest.trim_start_matches('#').trim().is_empty();
    }
    if line.ends_with(['.', ',', ';', ':', '!', '?']) {
        return false;
    }
    // „1 Titel“, „2.3 Titel“, „2.3.1. Titel“ (Großbuchstabe nach der Nummer)
    let mut it = line.split_whitespace();
    let num = it.next().unwrap_or("");
    let rest = it.next().and_then(|w| w.chars().next());
    let numbered = !num.is_empty()
        && num
            .trim_end_matches('.')
            .split('.')
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
        && rest.is_some_and(char::is_uppercase);
    if numbered {
        return true;
    }
    // GROSSBUCHSTABEN-Zeile mit mindestens 3 Buchstaben
    let letters: Vec<char> = line.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 3 && letters.iter().all(|c| c.is_uppercase())
}

fn is_list_item(line: &str) -> bool {
    let l = line.trim_start();
    l.starts_with(['•', '–', '▪', '·', '*']) || l.starts_with("- ") || {
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        digits > 0
            && digits <= 2
            && l[digits..].starts_with([')', '.'])
            && l[digits + 1..].starts_with(' ')
    }
}

/// Überschriften im Text eines Chunks, ohne Gliederungsnummer. Weil beim
/// Chunking die `#` von Markdown-Überschriften wegfallen, zählt auch eine kurze
/// erste Zeile ohne Satzzeichen, die durch eine Leerzeile abgesetzt ist.
pub(crate) fn headings(text: &str) -> Vec<String> {
    let first = text
        .split_once("\n\n")
        .map(|(head, _)| head)
        .filter(|h| {
            !h.contains('\n')
                && h.chars().count() <= 80
                && !h.ends_with(['.', ',', ';', ':', '!', '?'])
                && !is_list_item(h)
        });
    first
        .into_iter()
        .chain(text.lines().filter(|l| is_heading(l)))
        .map(|line| {
            let line = line.trim().trim_start_matches('#').trim();
            match line.split_once(' ') {
                Some((num, rest)) if num.chars().all(|c| c.is_ascii_digit() || c == '.') => {
                    rest.trim().to_string()
                }
                _ => line.to_string(),
            }
        })
        .filter(|h| h.chars().filter(|c| c.is_alphabetic()).count() >= 3)
        .collect()
}

/// Fügt Layout-Zeilenumbrüche innerhalb eines Absatzes zu Fließtext zusammen.
/// Überschriften und Aufzählungspunkte bleiben eigene Zeilen. Eine Zeile, die
/// mit einem Satzzeichen endet, bleibt eine eigene Zeile, wenn die nächste mit
/// Großbuchstaben beginnt.
fn reflow(par: &str) -> String {
    let mut out = String::new();
    let mut prev_breakable = false; // darf die nächste Zeile angehängt werden?
    for line in par.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let special = is_heading(line) || is_list_item(line);
        if out.is_empty() {
            out.push_str(line);
        } else {
            let starts_lower = line.chars().next().is_some_and(char::is_lowercase);
            let prev_ends_sentence = out.ends_with(['.', '!', '?', ':']);
            if prev_breakable && !special && (starts_lower || !prev_ends_sentence) {
                out.push(' ');
            } else {
                out.push('\n');
            }
            out.push_str(line);
        }
        prev_breakable = !is_heading(line);
    }
    out
}

/// Zeile eines Inhaltsverzeichnisses: Punktlinie oder Titel + Seitenzahl.
fn is_toc_line(line: &str) -> bool {
    let l = line.trim();
    if l.contains("....") || l.contains(". . .") {
        return true;
    }
    let last = l.split_whitespace().last().unwrap_or("");
    l.chars().count() > 3
        && !last.is_empty()
        && last.len() <= 3
        && last.chars().all(|c| c.is_ascii_digit())
        && l.chars().filter(|c| c.is_alphabetic()).count() >= 3
        && !l.ends_with(['.', '!', '?'])
}

/// Mehr als die Hälfte der Zeilen sind Verzeichniseinträge (mind. 3 Zeilen).
fn is_toc_page(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.len() >= 3 && lines.iter().filter(|l| is_toc_line(l)).count() * 2 > lines.len()
}

fn is_cover_page(text: &str) -> bool {
    text.chars().count() < COVER_CHARS
        && !text
            .lines()
            .any(|l| l.trim_end().ends_with(['.', '!', '?']))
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
    let multi_page = pages.len() > 2; // Deckblatt nur bei mind. 3 Seiten
    let mut chunks: Vec<NewChunk> = Vec::new();
    let mut buf = String::new();
    let mut from: Option<i64> = None;
    let mut to: Option<i64> = None;
    let mut heading: Option<String> = None;

    fn flush(
        buf: &mut String,
        from: &mut Option<i64>,
        to: &mut Option<i64>,
        chunks: &mut Vec<NewChunk>,
    ) {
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
    }

    for (i, page) in pages.iter().enumerate() {
        let text = normalize(&page.text);
        if page.number.is_some()
            && (is_toc_page(&text) || (multi_page && i == 0 && is_cover_page(&text)))
        {
            continue;
        }
        for par in text.split("\n\n") {
            let par = reflow(par);
            // Absatz in Zeilen-Blöcke: Überschrift startet jeweils einen neuen Block
            let mut blocks: Vec<(bool, String)> = Vec::new();
            for line in par.lines() {
                if is_heading(line) {
                    blocks.push((true, line.trim_start_matches('#').trim().to_string()));
                } else if let Some((false, b)) = blocks.last_mut() {
                    b.push('\n');
                    b.push_str(line);
                } else {
                    blocks.push((false, line.to_string()));
                }
            }
            for (is_head, block) in blocks {
                if is_head {
                    if buf.chars().count() >= MIN_CHARS {
                        flush(&mut buf, &mut from, &mut to, &mut chunks);
                    }
                    heading = Some(block.clone());
                    if !buf.is_empty() {
                        buf.push_str("\n\n");
                    }
                    buf.push_str(&block);
                    if from.is_none() {
                        from = page.number;
                    }
                    to = page.number;
                    continue;
                }
                for part in split_long(&block) {
                    let len = buf.chars().count();
                    if len > 0 && len + part.chars().count() + 2 > TARGET_CHARS {
                        flush(&mut buf, &mut from, &mut to, &mut chunks);
                        if let Some(h) = &heading {
                            // Folge-Chunk eines geteilten Abschnitts: Überschrift wiederholen
                            if part.chars().count() + h.chars().count() + 2 <= MAX_CHARS {
                                buf.push_str(h);
                                from = page.number;
                            }
                        }
                    }
                    if !buf.is_empty() {
                        buf.push_str("\n\n");
                    }
                    buf.push_str(&part);
                    if from.is_none() {
                        from = page.number;
                    }
                    to = page.number;
                }
            }
        }
    }
    flush(&mut buf, &mut from, &mut to, &mut chunks);

    // Zu kurzen Rest (nur bei Seiten-Dokumenten) an den Vorgänger hängen
    if chunks.len() > 1 {
        let last = chunks.last().expect("nicht leer");
        if last.page_from.is_some() && last.text.chars().count() < MIN_CHARS {
            let prev_len = chunks[chunks.len() - 2].text.chars().count();
            if prev_len + last.text.chars().count() + 2 <= MAX_CHARS {
                let last = chunks.pop().expect("nicht leer");
                let prev = chunks.last_mut().expect("nicht leer");
                prev.text.push_str("\n\n");
                prev.text.push_str(&last.text);
                prev.page_to = last.page_to.or(prev.page_to);
            }
        }
    }
    chunks
}
