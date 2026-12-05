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
//! Alle anderen Modularten (forum, page, book, ...) werden vorerst nur
//! im Bericht als „ignoriert“ aufgeführt (siehe #7).

use std::collections::HashMap;
use std::path::Path;

use super::{Listing, MaterialSource, RemoteEntry, RemoteFile, RemoteLink, RemoteText};
use crate::error::Result;
use crate::model::{ItemKind, Source, SourceType};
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

impl MaterialSource for MoodleSource<'_> {
    fn source(&self) -> Source {
        moodle_source(self.client)
    }

    fn list(&self) -> Result<Listing> {
        let mut listing = Listing::default();
        // cmid → Abschnittsname
        let mut assign_sections: HashMap<i64, Option<String>> = HashMap::new();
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
                    other => listing.ignored.push(format!("{other}: {name}")),
                }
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
