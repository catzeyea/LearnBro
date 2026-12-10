//! Druckansicht des Lernzettels (#20): eine eigenständige HTML-Datei, A4,
//! Quellen als Fußnoten am Ende. „Als PDF“ geht über Drucken im Browser
//! („Als PDF speichern“) – so braucht LearnBro keine PDF-Bibliothek.
//!
//! Der Text der Abschnitte ist Markdown. Unterstützt wird nur, was die
//! Generatoren erzeugen: Absätze, Listen (`-`, `*`, `1.`), `**fett**`,
//! `*kursiv*`, `` `code` ``. Alles andere erscheint als Text, HTML im Inhalt
//! wird immer maskiert (keine Skripte aus Modellausgaben).

use super::describe_chunk;
use crate::db::Db;
use crate::error::Result;
use crate::model::StudySheet;

const CSS: &str = "@page{size:A4;margin:18mm}\
body{font-family:Georgia,'Times New Roman',serif;font-size:11pt;line-height:1.4;max-width:170mm;margin:0 auto;color:#111}\
h1{font-size:20pt;margin:0 0 6mm}h2{font-size:13pt;margin:6mm 0 2mm;break-after:avoid}\
sup{font-size:8pt}ul,ol{margin:2mm 0 2mm 6mm;padding-left:4mm}p{margin:2mm 0}\
code{font-family:monospace;font-size:10pt}\
.notes{margin-top:8mm;border-top:1px solid #888;padding-top:3mm;font-size:9pt}\
.notes li{margin:0}.model{margin-top:6mm;font-size:8.5pt;color:#555;font-style:italic}\
section{break-inside:avoid-page}";

/// Maskiert HTML-Sonderzeichen.
pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

/// Inline-Markdown (fett, kursiv, Code) auf bereits maskiertem Text.
fn inline(text: &str) -> String {
    let t = escape(text);
    let mut out = String::new();
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let marker = if rest.starts_with("**") {
            Some(("**", "strong"))
        } else if rest.starts_with('*') {
            Some(("*", "em"))
        } else if rest.starts_with('`') {
            Some(("`", "code"))
        } else {
            None
        };
        if let Some((m, tag)) = marker {
            let after = &rest[m.len()..];
            if let Some(end) = after.find(m) {
                if end > 0 && !after[..end].starts_with(' ') {
                    out.push_str(&format!("<{tag}>{}</{tag}>", &after[..end]));
                    i += m.chars().count() * 2 + after[..end].chars().count();
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Einfaches Markdown (Absätze, Listen, Inline) → HTML.
pub fn md_to_html(md: &str) -> String {
    let mut out = String::new();
    let mut list: Option<&str> = None; // "ul" | "ol"
    let mut para: Vec<String> = Vec::new();
    fn flush(out: &mut String, para: &mut Vec<String>) {
        if !para.is_empty() {
            out.push_str(&format!("<p>{}</p>\n", para.join("<br>")));
            para.clear();
        }
    }
    fn close(out: &mut String, list: &mut Option<&str>) {
        if let Some(t) = list.take() {
            out.push_str(&format!("</{t}>\n"));
        }
    }
    for line in md.lines() {
        let l = line.trim();
        let bullet = l
            .strip_prefix("- ")
            .or_else(|| l.strip_prefix("* "))
            .map(|r| ("ul", r));
        let numbered = l.split_once(". ").and_then(|(n, r)| {
            (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).then_some(("ol", r))
        });
        if let Some((kind, item)) = bullet.or(numbered) {
            flush(&mut out, &mut para);
            if list != Some(kind) {
                close(&mut out, &mut list);
                out.push_str(&format!("<{kind}>\n"));
                list = Some(kind);
            }
            out.push_str(&format!("<li>{}</li>\n", inline(item)));
        } else if l.is_empty() {
            flush(&mut out, &mut para);
            close(&mut out, &mut list);
        } else {
            close(&mut out, &mut list);
            para.push(inline(l));
        }
    }
    flush(&mut out, &mut para);
    close(&mut out, &mut list);
    out
}

/// Lernzettel als druckfertige HTML-Seite (A4, Quellen als Fußnoten).
pub fn to_html(db: &Db, sheet: &StudySheet) -> Result<String> {
    let mut body = format!("<h1>{}</h1>\n", escape(&sheet.title));
    let mut notes: Vec<(String, String)> = Vec::new();
    for s in &sheet.sections {
        let mut refs = Vec::new();
        for cid in &s.source_chunk_ids {
            let n = match notes.iter().position(|(id, _)| id == cid) {
                Some(i) => i + 1,
                None => {
                    notes.push((cid.clone(), describe_chunk(db, cid)?));
                    notes.len()
                }
            };
            refs.push(format!("<sup><a href=\"#fn{n}\">{n}</a></sup>"));
        }
        body.push_str(&format!(
            "<section>\n<h2>{} {}</h2>\n{}</section>\n",
            escape(&s.heading),
            refs.join(""),
            md_to_html(&s.body)
        ));
    }
    body.push_str("<ol class=\"notes\">\n");
    for (i, (_, text)) in notes.iter().enumerate() {
        body.push_str(&format!("<li id=\"fn{}\">{}</li>\n", i + 1, escape(text)));
    }
    body.push_str("</ol>\n");
    if let Some(m) = &sheet.generator_model {
        body.push_str(&format!(
            "<p class=\"model\">Erstellt mit {}. Inhalte immer mit dem Material abgleichen.</p>\n",
            escape(m)
        ));
    }
    Ok(format!(
        "<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<style>{CSS}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        escape(&sheet.title)
    ))
}
