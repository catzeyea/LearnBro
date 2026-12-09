//! Moodle als [`MaterialSource`]: Dateien aus `resource`- und `folder`-Modulen,
//! Aufgabentexte aus `assign` (über `mod_assign_get_assignments`).
//!
//! Felder laut `core_course_get_contents` (https://docs.moodle.org/dev/Web_service_API_functions)
//! und unserer Instanz: `modules[].contents[]` mit `type = "file"`, `filename`,
//! `filepath`, `filesize`, `fileurl`, `timemodified`, `mimetype`.
//!
//! `url`-Module werden als Link gespeichert: `contents[]` mit `type = "url"`,
//! `fileurl` = externe Adresse, `filename` = Name, laut `url_export_contents`
//! (https://github.com/moodle/moodle/blob/main/mod/url/lib.php). Die Adresse
//! wird nie abgerufen und bekommt kein Token.
//!
//! `label`-Module (Text- und Medienfeld) haben ihren Text als HTML in
//! `modules[].description` (an LF7 bestätigt, #4) und kein `timemodified`.
//! Labels ohne Text (nur Trennlinien o.ä.) werden still ausgelassen.
//!
//! `folder`: Die Dateien stehen schon in `core_course_get_contents`
//! (`contents[]`), `mod_folder_get_folders_by_courses` wird deshalb nicht
//! gebraucht.
//!
//! `page`: Text über `mod_page_get_pages_by_courses` (`pages[].content` als
//! HTML, `coursemodule` = Modul-ID), gespeichert als `text`.
//!
//! `book`: `mod_book_get_books_by_courses` liefert keine Kapitel. Die Kapitel
//! stehen in `contents[]` des Moduls: ein Eintrag `type = "content"` mit dem
//! Inhaltsverzeichnis als JSON (`content`, Einträge mit `title` und `href`
//! `<kapitel-id>/index.html`) und je Kapitel eine Datei `index.html` mit
//! `filepath = "/<kapitel-id>/"` (Moodle-Quelltext `mod/book/lib.php`,
//! `book_export_contents`). Jedes Kapitel wird als `text` gespeichert.
//! Das Kapitel-HTML wird beim Auflisten geladen (kleine Dateien, gleicher
//! Host-Check wie sonst).
//!
//! Alle anderen Modularten (forum, ...) werden nur im Bericht als
//! „ignoriert“ aufgeführt.

use std::collections::HashMap;
use std::path::Path;

use super::{Listing, MaterialSource, RemoteEntry, RemoteFile, RemoteLink, RemoteText};
use crate::error::Result;
use crate::model::{ItemKind, Source, SourceType};
use crate::moodle::types::Module;
use crate::moodle::{Download, MoodleClient};
use crate::parse::html::html_to_text;

/// Ein Moodle-Kurs als Quelle.
pub struct MoodleSource<'a> {
    client: &'a MoodleClient,
    course_id: i64,
}

impl<'a> MoodleSource<'a> {
    pub fn new(client: &'a MoodleClient, course_id: i64) -> Self {
        Self { client, course_id }
    }
}

/// Quell-Datensatz für eine Moodle-Instanz. Die ID hängt nur am Host, damit
/// alle Kurse derselben Instanz eine Quelle teilen.
pub fn moodle_source(client: &MoodleClient) -> Source {
    let host = client.base_url().host_str().unwrap_or("unbekannt");
    Source {
        id: format!("src_moodle_{host}"),
        source_type: SourceType::Moodle,
        base_url: Some(client.base_url().to_string()),
        name: format!("Moodle {host}"),
    }
}

/// Obergrenze für ein Buchkapitel (HTML).
const MAX_CHAPTER_BYTES: u64 = 2 * 1024 * 1024;

impl MoodleSource<'_> {
    /// Bucht die Kapitel eines `book`-Moduls als Texte ein.
    fn book_chapters(&self, m: &Module, section: Option<String>, listing: &mut Listing) {
        let book = m.name.clone().unwrap_or_default();
        let titles = chapter_titles(m);
        let mut found = false;
        for c in m
            .contents
            .iter()
            .filter(|c| c.content_type == "file" && c.filename.as_deref() == Some("index.html"))
        {
            let (Some(path), Some(url)) = (&c.filepath, &c.fileurl) else {
                continue;
            };
            let chapter_id = path.trim_matches('/').to_string();
            found = true;
            let title = titles
                .get(&chapter_id)
                .cloned()
                .unwrap_or_else(|| format!("Kapitel {chapter_id}"));
            match self.client.fetch_text(url, MAX_CHAPTER_BYTES) {
                Ok(html) if !html_to_text(&html).trim().is_empty() => {
                    listing.entries.push(RemoteEntry::Text(RemoteText {
                        remote_id: format!("cm{}:chapter{chapter_id}", m.id),
                        title: format!("{book}: {title}"),
                        section: section.clone(),
                        kind: ItemKind::Text,
                        html,
                        modified: c.timemodified,
                    }));
                }
                Ok(_) => {}
                Err(e) => listing
                    .ignored
                    .push(format!("book: {book}, {title} nicht abrufbar: {e}")),
            }
        }
        if !found {
            listing
                .ignored
                .push(format!("book: {book} (keine Kapitel)"));
        }
    }
}

/// Kapitel-ID → Titel aus dem Inhaltsverzeichnis (JSON in `contents[].content`).
fn chapter_titles(m: &Module) -> HashMap<String, String> {
    fn walk(v: &serde_json::Value, out: &mut HashMap<String, String>) {
        let Some(items) = v.as_array() else { return };
        for it in items {
            let id = it
                .get("href")
                .and_then(|h| h.as_str())
                .and_then(|h| h.split('/').next());
            if let (Some(id), Some(title)) = (id, it.get("title").and_then(|t| t.as_str())) {
                out.insert(id.to_string(), title.to_string());
            }
            if let Some(sub) = it.get("subitems") {
                walk(sub, out);
            }
        }
    }
    let mut out = HashMap::new();
    for c in m.contents.iter().filter(|c| c.content_type == "content") {
        if let Some(v) = c
            .content
            .as_deref()
            .and_then(|t| serde_json::from_str(t).ok())
        {
            walk(&v, &mut out);
        }
    }
    out
}

impl MaterialSource for MoodleSource<'_> {
    fn source(&self) -> Source {
        moodle_source(self.client)
    }

    fn list(&self) -> Result<Listing> {
        let mut listing = Listing::default();
        // cmid → Abschnittsname
        let mut assign_sections: HashMap<i64, Option<String>> = HashMap::new();
        let mut page_sections: HashMap<i64, Option<String>> = HashMap::new();
        for s in self.client.course_contents(self.course_id)? {
            for m in s.modules {
                let name = m.name.clone().unwrap_or_default();
                match m.modname.as_str() {
                    "resource" | "folder" => {
                        for c in m.contents.iter().filter(|c| c.content_type == "file") {
                            let (Some(filename), Some(url)) = (&c.filename, &c.fileurl) else {
                                continue;
                            };
                            let filepath = c.filepath.as_deref().unwrap_or("/");
                            listing.entries.push(RemoteEntry::File(RemoteFile {
                                remote_id: format!("cm{}:{filepath}{filename}", m.id),
                                filename: filename.clone(),
                                kind: ItemKind::File,
                                section: s.name.clone(),
                                size: c.filesize,
                                modified: c.timemodified,
                                mime: c.mimetype.clone(),
                                url: url.clone(),
                            }));
                        }
                    }
                    "url" => {
                        let link = m
                            .contents
                            .iter()
                            .find(|c| c.content_type == "url")
                            .and_then(|c| c.fileurl.as_ref().map(|u| (u, c.timemodified)));
                        match link {
                            Some((url, modified)) => {
                                listing.entries.push(RemoteEntry::Link(RemoteLink {
                                    remote_id: format!("cm{}", m.id),
                                    title: if name.is_empty() { url.clone() } else { name },
                                    section: s.name.clone(),
                                    url: url.clone(),
                                    modified,
                                }))
                            }
                            None => listing.ignored.push(format!("url: {name} (keine Adresse)")),
                        }
                    }
                    "label" => {
                        let html = m.description.clone().unwrap_or_default();
                        let text = html_to_text(&html);
                        let text = text.trim();
                        if text.is_empty() {
                            continue;
                        }
                        let title = match name.trim() {
                            "" | "Textfeld" => text.lines().next().unwrap_or(text).trim(),
                            t => t,
                        };
                        listing.entries.push(RemoteEntry::Text(RemoteText {
                            remote_id: format!("cm{}", m.id),
                            title: title.chars().take(80).collect(),
                            section: s.name.clone(),
                            kind: ItemKind::Text,
                            html,
                            modified: None,
                        }));
                    }
                    "assign" => {
                        assign_sections.insert(m.id, s.name.clone());
                    }
                    "page" => {
                        page_sections.insert(m.id, s.name.clone());
                    }
                    "book" => self.book_chapters(&m, s.name.clone(), &mut listing),
                    other => listing.ignored.push(format!("{other}: {name}")),
                }
            }
        }
        if !page_sections.is_empty() {
            // Wie bei den Aufgaben: scheitert das, bleibt der Rest erhalten.
            match self.client.pages(&[self.course_id]) {
                Ok(resp) => {
                    for p in resp.pages {
                        let Some(section) = p.coursemodule.and_then(|id| page_sections.get(&id))
                        else {
                            continue;
                        };
                        let html = p.content.unwrap_or_default();
                        if html_to_text(&html).trim().is_empty() {
                            continue;
                        }
                        listing.entries.push(RemoteEntry::Text(RemoteText {
                            remote_id: format!("page{}", p.id),
                            title: p.name,
                            section: section.clone(),
                            kind: ItemKind::Text,
                            html,
                            modified: p.timemodified,
                        }));
                    }
                }
                Err(e) => listing.ignored.push(format!("Seiten nicht abrufbar: {e}")),
            }
        }
        if assign_sections.is_empty() {
            return Ok(listing);
        }
        // Aufgaben sind ein Extra: wenn das scheitert, trotzdem die Dateien importieren.
        match self.client.assignments(&[self.course_id]) {
            Ok(resp) => {
                for a in resp
                    .courses
                    .into_iter()
                    .filter(|c| c.id == self.course_id)
                    .flat_map(|c| c.assignments)
                {
                    let Some(section) = a.cmid.and_then(|id| assign_sections.get(&id)) else {
                        continue;
                    };
                    listing.entries.push(RemoteEntry::Text(RemoteText {
                        remote_id: format!("assign{}", a.id),
                        title: a.name,
                        section: section.clone(),
                        kind: ItemKind::Assignment,
                        html: a.intro.unwrap_or_default(),
                        modified: a.timemodified,
                    }));
                }
            }
            Err(e) => listing
                .ignored
                .push(format!("Aufgabentexte nicht abrufbar: {e}")),
        }
        Ok(listing)
    }

    fn fetch(&self, file: &RemoteFile, dest: &Path, max_bytes: u64) -> Result<Download> {
        self.client.download_file(&file.url, dest, max_bytes)
    }
}
