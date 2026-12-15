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

const CSS: &str = "@page{size:A4;margin:16mm}\
:root{--accent:#2f5fd0;--soft:#e8eefc;--line:#d9dde6;--muted:#586073}\
*{box-sizing:border-box}\
body{font-family:system-ui,-apple-system,'Segoe UI',Roboto,sans-serif;font-size:11pt;line-height:1.6;max-width:760px;margin:0 auto;padding:24px 16px;color:#16181d;background:#fff}\
header{border-bottom:1px solid var(--line);padding-bottom:10px;margin-bottom:16px}\
.eyebrow{margin:0 0 4px;font-size:8.5pt;text-transform:uppercase;letter-spacing:.08em;color:var(--accent);font-weight:700}\
h1{font-size:22pt;line-height:1.2;margin:0 0 4px}.meta{margin:0;color:var(--muted);font-size:9.5pt}\
h2{font-size:13pt;margin:0 0 6px;break-after:avoid}\
nav.toc{background:var(--soft);border-radius:10px;padding:10px 16px;margin-bottom:16px}\
nav.toc b{font-size:10pt}nav.toc ol{margin:4px 0 0;padding-left:22px;columns:2 220px}nav.toc a{color:inherit}\
section{border:1px solid var(--line);border-radius:10px;padding:12px 16px;margin:12px 0;break-inside:avoid-page}\
sup{font-size:8pt}sup a{color:var(--accent);text-decoration:none}\
ul,ol{margin:4px 0;padding-left:22px}p{margin:6px 0}\
strong{background:var(--soft);border-radius:3px;padding:0 3px}\
code{font-family:ui-monospace,Menlo,Consolas,monospace;font-size:10pt;background:var(--soft);border-radius:3px;padding:0 3px}\
.notes{margin-top:20px;border-top:1px solid var(--line);padding-top:8px;font-size:9pt;color:var(--muted)}\
.notes li{margin:0}.model{margin-top:14px;font-size:8.5pt;color:var(--muted);font-style:italic}\
@media (max-width:560px){body{padding:14px 10px}nav.toc ol{columns:1}section{padding:10px 12px}}\
@media print{body{padding:0;max-width:none}nav.toc{background:none;border:1px solid var(--line)}}";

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
    let minutes = {
        let words: usize = sheet
            .sections
            .iter()
            .map(|s| s.body.split_whitespace().count())
            .sum();
        (words / 200).max(1)
    };
    let n = sheet.sections.len();
    let mut body = format!(
        "<header>\n<p class=\"eyebrow\">Lernzettel</p>\n<h1>{}</h1>\n<p class=\"meta\">{n} {} · etwa {minutes} Min. Lesezeit</p>\n</header>\n",
        escape(&sheet.title),
        if n == 1 { "Abschnitt" } else { "Abschnitte" }
    );
    if n > 1 {
        body.push_str("<nav class=\"toc\" aria-label=\"Inhalt\">\n<b>Auf einen Blick</b>\n<ol>\n");
        for (i, s) in sheet.sections.iter().enumerate() {
            body.push_str(&format!(
                "<li><a href=\"#s{}\">{}</a></li>\n",
                i + 1,
                escape(&s.heading)
            ));
        }
        body.push_str("</ol>\n</nav>\n");
    }
    let mut notes: Vec<(String, String)> = Vec::new();
    for (si, s) in sheet.sections.iter().enumerate() {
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
            "<section id=\"s{}\">\n<h2>{}. {} {}</h2>\n{}</section>\n",
            si + 1,
            si + 1,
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
