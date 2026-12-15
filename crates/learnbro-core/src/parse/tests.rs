//! Parser-Tests. Alle Dokumente sind SYNTHETISCH und werden hier erzeugt.

use std::io::Write;

use super::chunk::{chunk_pages, normalize, MAX_CHARS};
use super::docx::document_xml_to_text;
use super::html::html_to_text;
use super::*;

/// Baut ein minimales, gültiges PDF mit einer Textzeile pro Seite
/// (Standardschrift Helvetica, WinAnsi). Nur ASCII-Text übergeben.
pub(crate) fn synthetic_pdf(pages: &[&str]) -> Vec<u8> {
    let n = pages.len();
    // Objekte: 1 Catalog, 2 Pages, 3 Font, dann je Seite Page + Content
    let mut objs: Vec<String> = Vec::new();
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objs.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {n} >>",
        kids.join(" ")
    ));
    objs.push(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    );
    for (i, text) in pages.iter().enumerate() {
        let content_id = 5 + 2 * i;
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>"
        ));
        let stream = format!("BT /F1 12 Tf 72 720 Td ({text}) Tj ET");
        objs.push(format!(
            "<< /Length {} >>\nstream\n{stream}\nendstream",
            stream.len()
        ));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        write!(out, "{} 0 obj\n{o}\nendobj\n", i + 1).unwrap();
    }
    let xref = out.len();
    write!(out, "xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).unwrap();
    for off in offsets {
        writeln!(out, "{off:010} 00000 n ").unwrap();
    }
    write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len() + 1
    )
    .unwrap();
    out
}

/// Baut ein minimales DOCX (ZIP mit `word/document.xml`) aus dem Inhalt von `<w:body>`.
pub(crate) fn synthetic_docx(body_xml: &str) -> Vec<u8> {
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body_xml}</w:body></w:document>"#
    );
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    buf.into_inner()
}

fn para(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

// ---------- PDF ----------

#[test]
fn pdf_text_per_page() {
    let pdf = synthetic_pdf(&[
        "Synthetisch: OPC UA Grundlagen",
        "Seite zwei: Client und Server",
    ]);
    let pages = pdf::PdfParser.parse(&pdf).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].number, Some(1));
    assert_eq!(pages[1].number, Some(2));
    assert!(
        pages[0].text.contains("OPC UA Grundlagen"),
        "{:?}",
        pages[0].text
    );
    assert!(
        pages[1].text.contains("Client und Server"),
        "{:?}",
        pages[1].text
    );
}

#[test]
fn broken_pdf_is_error_not_panic() {
    assert!(pdf::PdfParser.parse(b"%PDF-1.4\nkaputt").is_err());
    assert!(pdf::PdfParser.parse(b"gar kein pdf").is_err());
}

// ---------- DOCX ----------

#[test]
fn docx_paragraphs_tabs_and_entities() {
    let body = format!(
        "{}{}<w:p><w:r><w:t xml:space=\"preserve\">A </w:t><w:tab/><w:t>B &amp; C &lt;D&gt; &#228;</w:t></w:r></w:p>",
        para("Überschrift: Netzwerke"),
        para("Zweiter Absatz mit Umlauten äöüß")
    );
    let pages = docx::DocxParser.parse(&synthetic_docx(&body)).unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].number, None);
    let t = &pages[0].text;
    assert!(
        t.contains("Überschrift: Netzwerke\nZweiter Absatz mit Umlauten äöüß\n"),
        "{t:?}"
    );
    assert!(t.contains("A \tB & C <D> ä"), "{t:?}");
}

#[test]
fn docx_table_cells_are_separated() {
    let xml = r#"<w:document xmlns:w="x"><w:body><w:tbl>
        <w:tr><w:tc><w:p><w:r><w:t>Port</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Dienst</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:tc><w:p><w:r><w:t>4840</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>OPC UA</w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl></w:body></w:document>"#;
    let t = document_xml_to_text(xml).unwrap();
    assert!(t.contains("Port | Dienst\n"), "{t:?}");
    assert!(t.contains("4840 | OPC UA\n"), "{t:?}");
}

#[test]
fn docx_garbage_is_error() {
    assert!(docx::DocxParser.parse(b"kein zip").is_err());
}

// ---------- Text, HTML ----------

#[test]
fn text_parser_strips_bom_and_tolerates_bad_utf8() {
    let pages = text::TextParser
        .parse(b"\xef\xbb\xbfHallo \xff Welt")
        .unwrap();
    assert!(pages[0].text.starts_with("Hallo"));
}

#[test]
fn parser_lookup_by_extension() {
    let ps = default_parsers();
    assert_eq!(parser_for(&ps, "PDF").unwrap().name(), "pdf");
    assert_eq!(parser_for(&ps, "docx").unwrap().name(), "docx");
    assert_eq!(parser_for(&ps, "md").unwrap().name(), "text");
    assert_eq!(parser_for(&ps, "JPG").unwrap().name(), "image");
    assert!(parser_for(&ps, "pptx").is_none());
}

#[test]
fn html_is_converted_to_text() {
    let html = "<p>Erstellen Sie ein <b>Protokoll</b> zu&nbsp;OPC&#160;UA.</p>\
                <ul><li>Teil 1</li><li>Teil 2 &amp; 3</li></ul><script>alert(1)</script>\
                <p>Abgabe: Fr&uuml;h</p>";
    assert_eq!(
        html_to_text(html),
        "Erstellen Sie ein Protokoll zu OPC UA.\n- Teil 1\n- Teil 2 & 3\nAbgabe: Früh"
    );
    assert_eq!(html_to_text(""), "");
}

// ---------- Chunking ----------

#[test]
fn normalize_joins_hyphenation_and_whitespace() {
    let t = normalize("Das Netz-\nwerk  hat\r\n\r\n\r\nzwei   Teile.\nOPC-\nUA bleibt");
    assert_eq!(t, "Das Netzwerk hat\n\nzwei Teile.\nOPC-\nUA bleibt");
}

#[test]
fn chunks_keep_page_ranges_and_skip_empty_pages() {
    let p = |n, t: &str| Page {
        number: Some(n),
        text: t.to_string(),
    };
    let pages = vec![p(1, "Kurz eins."), p(2, "   \n "), p(3, "Kurz drei.")];
    let chunks = chunk_pages(&pages);
    // Seite 1 ist kurz, aber ein Satz → kein Deckblatt
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].text, "Kurz eins.\n\nKurz drei.");
    assert_eq!((chunks[0].page_from, chunks[0].page_to), (Some(1), Some(3)));

    // Nur leere Seiten (Scan) → keine Chunks
    assert!(chunk_pages(&[p(1, ""), p(2, "  ")]).is_empty());
}

#[test]
fn long_text_is_split_within_limits() {
    let sentence = "Dies ist ein synthetischer Satz über Protokolle. ";
    let long = sentence.repeat(200); // ~10 000 Zeichen in einem Absatz
    let chunks = chunk_pages(&[Page {
        number: Some(1),
        text: long.clone(),
    }]);
    assert!(chunks.len() > 4);
    for c in &chunks {
        assert!(c.text.chars().count() <= MAX_CHARS, "{}", c.text.len());
        assert!(!c.text.trim().is_empty());
    }
    let joined: String = chunks
        .iter()
        .map(|c| c.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        joined.split_whitespace().count(),
        long.split_whitespace().count(),
        "kein Wort darf verloren gehen"
    );
}

// Synthetische Testdokumente (keine echten Kursdaten).

fn pg(n: i64, t: &str) -> Page {
    Page {
        number: Some(n),
        text: t.to_string(),
    }
}

fn prose(topic: &str, sentences: usize) -> String {
    (0..sentences)
        .map(|i| format!("Satz {i} erklärt {topic} im synthetischen Beispiel."))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn headings_start_new_chunks_with_page_ranges() {
    let a = prose("Netzwerke", 8);
    let b = prose("Protokolle", 8);
    let pages = vec![
        pg(1, &format!("1 Netzwerke\n{a}")),
        pg(2, &format!("2 Protokolle\n{b}")),
    ];
    let chunks = chunk_pages(&pages);
    assert_eq!(chunks.len(), 2, "{chunks:?}");
    assert!(chunks[0].text.starts_with("1 Netzwerke"));
    assert!(chunks[1].text.starts_with("2 Protokolle"));
    assert_eq!((chunks[0].page_from, chunks[0].page_to), (Some(1), Some(1)));
    assert_eq!((chunks[1].page_from, chunks[1].page_to), (Some(2), Some(2)));
}

#[test]
fn short_section_does_not_become_tiny_chunk() {
    let pages = vec![pg(
        1,
        &format!("# A\nKurz.\n\n# B\n{}", prose("Routing", 8)),
    )];
    let chunks = chunk_pages(&pages);
    assert_eq!(chunks.len(), 1);
    assert!(chunks[0].text.contains("Kurz."));
    assert!(chunks[0].text.contains("# B") || chunks[0].text.contains("\nB\n"));
}

#[test]
fn split_section_repeats_heading() {
    let paras: Vec<String> = (0..12).map(|i| prose(&format!("Thema{i}"), 8)).collect();
    let pages = vec![pg(
        4,
        &format!("3.1 Großer Abschnitt\n{}", paras.join("\n\n")),
    )];
    let chunks = chunk_pages(&pages);
    assert!(chunks.len() > 2);
    for c in &chunks {
        assert!(c.text.starts_with("3.1 Großer Abschnitt"), "{}", c.text);
        assert!(c.text.chars().count() <= MAX_CHARS);
        assert_eq!(c.page_from, Some(4));
    }
}

#[test]
fn layout_line_breaks_are_joined_but_lists_and_headings_stay() {
    let t = normalize("Ein Satz, der mitten\nim Layout umbricht\nund weitergeht.\n- Punkt eins\n- Punkt zwei\nNEUES KAPITEL\nText danach.");
    let r = super::chunk::chunk_pages(&[pg(1, &t)]);
    let text = &r[0].text;
    assert!(text.contains("Ein Satz, der mitten im Layout umbricht und weitergeht."));
    assert!(text.contains("\n- Punkt eins\n- Punkt zwei\n"));
    assert!(text.contains("\nNEUES KAPITEL\n"));
}

#[test]
fn toc_and_cover_pages_are_dropped() {
    let toc = "Inhaltsverzeichnis\n1 Einleitung ........ 3\n2 Netzwerke ........ 5\n3 Protokolle ........ 9";
    let body = prose("Netzwerke", 10);
    let pages = vec![
        pg(1, "Lernfeld 7\nSynthetisches Skript\nStand 2026"),
        pg(2, toc),
        pg(3, &format!("1 Einleitung\n{body}")),
    ];
    let chunks = chunk_pages(&pages);
    assert_eq!(chunks.len(), 1, "{chunks:?}");
    assert!(chunks[0].text.starts_with("1 Einleitung"));
    assert_eq!(chunks[0].page_from, Some(3));
}

#[test]
fn short_tail_is_merged_but_unpaged_short_text_is_kept() {
    let pages = vec![
        pg(1, &format!("1 Teil\n{}", prose("A", 12))),
        pg(2, "Ende."),
    ];
    let chunks = chunk_pages(&pages);
    assert!(chunks.last().unwrap().text.ends_with("Ende."));
    assert_eq!(chunks.last().unwrap().page_to, Some(2));

    let label = chunk_pages(&[Page {
        number: None,
        text: "Abgabe bis Freitag.".into(),
    }]);
    assert_eq!(label.len(), 1);
}
