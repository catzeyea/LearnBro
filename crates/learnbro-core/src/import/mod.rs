//! Importer: Material aus einer Quelle holen, als Items speichern und den
//! Text als Chunks in die Datenbank legen.
//!
//! Ablauf je Eintrag der Quelle ([`MaterialSource::list`]):
//! 1. Dateityp und Größe prüfen (Whitelist aus docs/DESIGN.md). Alles andere
//!    wird als `skipped` mit Grund gespeichert und **nicht** heruntergeladen.
//! 2. Unverändert (gleiches `remote_modified`, Datei liegt schon lokal)?
//!    Dann kein Download. Sonst herunterladen und den SHA-256 vergleichen.
//! 3. Datei unter `files/<fach-id>/<sha256>.<endung>` ablegen.
//! 4. Text extrahieren ([`crate::parse`]), in Chunks schneiden und die Chunks
//!    des Items ersetzen. Status `parsed`; ohne Text `error` mit Grund.
//!
//! Ein kaputter Eintrag stoppt nicht den Rest: er bekommt Status `error`
//! und landet im Bericht.

pub mod local;
pub mod moodle;
pub mod photo;
pub mod preview;
pub mod sync;

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::db::{Db, NewItem};
use crate::error::{Error, Result};
use crate::ids;
use crate::model::{Item, ItemKind, ItemStatus, Source, Subject};
use crate::moodle::Download;
use crate::parse::{self, chunk::chunk_pages, html::html_to_text, Page, Parser};

pub use crate::teams::TeamsSource;
pub use local::{import_path, LocalFileSource};
pub use moodle::MoodleSource;
pub use preview::{preview, Preview};

/// Erlaubte Dateiendungen (docs/DESIGN.md, Importer-Regeln).
pub const DEFAULT_EXTENSIONS: &[&str] = &["pdf", "docx", "pptx", "txt", "md", "odt"];

/// Zusätzliche Endungen beim Import eigener Dateien: Fotos und Scans per OCR (#122).
/// Nicht für Moodle-Kurse (dort sind Bilder meist Symbole, kein Lernmaterial).
pub const LOCAL_IMAGE_EXTENSIONS: &[&str] = crate::parse::image::IMAGE_EXTENSIONS;

/// Datei in einer Quelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteFile {
    /// Stabile ID innerhalb der Quelle (wird Teil der Item-ID).
    pub remote_id: String,
    pub filename: String,
    /// `file` oder `exam` (hochgeladene Prüfung).
    pub kind: ItemKind,
    pub section: Option<String>,
    pub size: Option<u64>,
    pub modified: Option<i64>,
    pub mime: Option<String>,
    /// Download-Adresse (ohne Token).
    pub url: String,
}

/// Text, den die Quelle direkt liefert (z.B. Aufgabenbeschreibung als HTML).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteText {
    pub remote_id: String,
    pub title: String,
    pub section: Option<String>,
    pub kind: ItemKind,
    pub html: String,
    pub modified: Option<i64>,
}

/// Link auf eine externe Seite (z.B. Moodle-Modul `url`). Wird nur
/// gespeichert, nicht abgerufen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteLink {
    pub remote_id: String,
    pub title: String,
    pub section: Option<String>,
    pub url: String,
    pub modified: Option<i64>,
}

/// Ein Eintrag der Quelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteEntry {
    File(RemoteFile),
    Text(RemoteText),
    Link(RemoteLink),
}

/// Inhalt einer Quelle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<RemoteEntry>,
    /// Was bewusst (noch) nicht importiert wird, z.B. `forum: Ankündigungen`.
    pub ignored: Vec<String>,
}

/// Woher Material kommt (Moodle, später Datei-Import usw.).
pub trait MaterialSource {
    /// Die Quelle als Datensatz (ohne Zugangsdaten).
    fn source(&self) -> Source;
    /// Listet alle Einträge.
    fn list(&self) -> Result<Listing>;
    /// Lädt eine Datei nach `dest` (mit Größenlimit).
    fn fetch(&self, file: &RemoteFile, dest: &Path, max_bytes: u64) -> Result<Download>;
}

/// Einstellungen für einen Import.
#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// Größenlimit pro Datei.
    pub max_bytes: u64,
    /// Erlaubte Endungen (klein, ohne Punkt).
    pub extensions: Vec<String>,
    /// Alles neu herunterladen, auch wenn `remote_modified` gleich ist.
    pub force: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            max_bytes: 50 * 1024 * 1024,
            extensions: DEFAULT_EXTENSIONS.iter().map(|s| s.to_string()).collect(),
            force: false,
        }
    }
}

impl ImportOptions {
    /// Für eigene Dateien: wie [`Default`], dazu Fotos und Scans (OCR, #122).
    pub fn local() -> Self {
        let mut o = Self::default();
        o.extensions
            .extend(LOCAL_IMAGE_EXTENSIONS.iter().map(|s| s.to_string()));
        o
    }
}

/// Was mit einem Eintrag passiert ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    New,
    Changed,
    Unchanged,
    Skipped(String),
    Failed(String),
}

/// Bericht zu einem Eintrag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryReport {
    pub title: String,
    pub kind: ItemKind,
    pub outcome: Outcome,
    /// Anzahl Chunks nach diesem Lauf (0, wenn nicht ausgelesen).
    pub chunks: usize,
    /// Hinweis, z.B. „noch kein Parser für .pptx“ oder „kein Text gefunden“.
    pub note: Option<String>,
}

/// Bericht über einen Import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub entries: Vec<EntryReport>,
    pub ignored: Vec<String>,
}

impl ImportReport {
    /// Zählt Einträge mit passendem Ergebnis.
    pub fn count(&self, f: impl Fn(&Outcome) -> bool) -> usize {
        self.entries.iter().filter(|e| f(&e.outcome)).count()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Endung einer Datei (klein, ohne Punkt), leer wenn keine.
pub fn extension(filename: &str) -> String {
    Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn human_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

/// Importiert alle Einträge einer Quelle in ein Fach.
pub fn import(
    db: &mut Db,
    src: &dyn MaterialSource,
    subject: &Subject,
    files_dir: &Path,
    opts: &ImportOptions,
) -> Result<ImportReport> {
    let source = src.source();
    db.upsert_source(&source)?;
    let listing = src.list()?;
    let mut ctx = Ctx {
        db,
        src,
        source: &source,
        subject,
        files_dir,
        opts,
        parsers: parse::default_parsers(),
    };
    let mut report = ImportReport {
        entries: Vec::with_capacity(listing.entries.len()),
        ignored: listing.ignored,
    };
    for entry in &listing.entries {
        let (title, kind, remote_id) = match entry {
            RemoteEntry::File(f) => (&f.filename, f.kind, &f.remote_id),
            RemoteEntry::Text(t) => (&t.title, t.kind, &t.remote_id),
            RemoteEntry::Link(l) => (&l.title, ItemKind::Link, &l.remote_id),
        };
        tracing::debug!(title = %title, "importiere");
        let result = match entry {
            RemoteEntry::File(f) => ctx.import_file(f),
            RemoteEntry::Text(t) => ctx.import_text(t),
            RemoteEntry::Link(l) => ctx.import_link(l),
        };
        let r = match result {
            Ok(r) => r,
            Err(e) => {
                let msg = e.to_string();
                tracing::warn!(title = %title, error = %msg, "Eintrag fehlgeschlagen");
                let id = ids::item_id(&source.id, remote_id);
                if ctx.db.get_item(&id)?.is_some() {
                    ctx.db.set_item_status(&id, ItemStatus::Error, Some(&msg))?;
                }
                EntryReport {
                    title: title.clone(),
                    kind,
                    outcome: Outcome::Failed(msg),
                    chunks: 0,
                    note: None,
                }
            }
        };
        report.entries.push(r);
    }
    Ok(report)
}

struct Ctx<'a> {
    db: &'a mut Db,
    src: &'a dyn MaterialSource,
    source: &'a Source,
    subject: &'a Subject,
    files_dir: &'a Path,
    opts: &'a ImportOptions,
    parsers: Vec<Box<dyn Parser>>,
}

/// Ergebnis des Auslesens: Anzahl Chunks und ggf. Hinweis.
type ParseResult = (usize, Option<String>);

impl Ctx<'_> {
    fn new_item(&self, remote_id: &str, kind: ItemKind, title: &str) -> NewItem {
        NewItem {
            subject_id: self.subject.id.clone(),
            source_id: self.source.id.clone(),
            remote_id: remote_id.to_string(),
            kind,
            title: title.to_string(),
            section: None,
            mime: None,
            content_hash: None,
            remote_modified: None,
            url: None,
        }
    }

    /// Ablageort einer Datei: `files/<fach-id>/<sha256>.<endung>`.
    pub fn local_path(&self, sha256: &str, ext: &str) -> PathBuf {
        let name = if ext.is_empty() {
            sha256.to_string()
        } else {
            format!("{sha256}.{ext}")
        };
        self.files_dir.join(&self.subject.id).join(name)
    }

    fn skip(&self, n: &NewItem, reason: &str) -> Result<EntryReport> {
        let item = self.db.upsert_item(n)?;
        self.db
            .set_item_status(&item.id, ItemStatus::Skipped, Some(reason))?;
        Ok(EntryReport {
            title: n.title.clone(),
            kind: n.kind,
            outcome: Outcome::Skipped(reason.to_string()),
            chunks: 0,
            note: None,
        })
    }

    fn import_file(&mut self, f: &RemoteFile) -> Result<EntryReport> {
        let id = ids::item_id(&self.source.id, &f.remote_id);
        let old = self.db.get_item(&id)?;
        let ext = extension(&f.filename);
        let mut n = self.new_item(&f.remote_id, f.kind, &f.filename);
        n.section = f.section.clone();
        n.mime = f.mime.clone();
        n.remote_modified = f.modified;
        n.content_hash = old.as_ref().and_then(|o| o.content_hash.clone());

        if !self.opts.extensions.contains(&ext) {
            let what = if ext.is_empty() {
                "ohne Endung".to_string()
            } else {
                format!(".{ext}")
            };
            return self.skip(&n, &format!("Dateityp {what} wird nicht importiert"));
        }
        if let Some(size) = f.size.filter(|&s| s > self.opts.max_bytes) {
            return self.skip(
                &n,
                &format!(
                    "zu groß ({} > {})",
                    human_mb(size),
                    human_mb(self.opts.max_bytes)
                ),
            );
        }

        // Schneller Weg: nichts geändert, Datei liegt schon da.
        if let Some(o) = &old {
            if let Some(hash) = &o.content_hash {
                let local = self.local_path(hash, &ext);
                let same_remote = o.remote_modified.is_some() && o.remote_modified == f.modified;
                if !self.opts.force
                    && same_remote
                    && o.kind == f.kind
                    && local.exists()
                    && o.status != ItemStatus::Skipped
                {
                    let (chunks, note) = if o.status == ItemStatus::Parsed {
                        (self.db.list_chunks(&id)?.len(), None)
                    } else {
                        // z.B. inzwischen gibt es einen Parser, oder letzter Versuch schlug fehl
                        self.parse_file(o, &local, &ext)?
                    };
                    return Ok(EntryReport {
                        title: f.filename.clone(),
                        kind: f.kind,
                        outcome: Outcome::Unchanged,
                        chunks,
                        note,
                    });
                }
            }
        }

        let incoming = self
            .files_dir
            .join(".incoming")
            .join(format!("{id}.part-dl"));
        let dl = self.src.fetch(f, &incoming, self.opts.max_bytes)?;
        let dest = self.local_path(&dl.sha256, &ext);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if dest.exists() {
            std::fs::remove_file(&incoming)?;
        } else {
            std::fs::rename(&incoming, &dest)?;
        }

        let outcome = match old.as_ref().and_then(|o| o.content_hash.as_deref()) {
            None => Outcome::New,
            Some(h) if h == dl.sha256 => Outcome::Unchanged,
            Some(_) => Outcome::Changed,
        };
        n.content_hash = Some(dl.sha256.clone());
        if n.mime.is_none() {
            n.mime = dl.content_type.clone();
        }
        let item = self.db.upsert_item(&n)?;
        let (chunks, note) = if outcome == Outcome::Unchanged && item.status == ItemStatus::Parsed {
            (self.db.list_chunks(&id)?.len(), None)
        } else {
            self.parse_file(&item, &dest, &ext)?
        };
        Ok(EntryReport {
            title: f.filename.clone(),
            kind: f.kind,
            outcome,
            chunks,
            note,
        })
    }

    fn parse_file(&mut self, item: &Item, path: &Path, ext: &str) -> Result<ParseResult> {
        let Some(parser) = parse::parser_for(&self.parsers, ext) else {
            self.db.set_item_status(&item.id, ItemStatus::New, None)?;
            return Ok((
                0,
                Some(format!("heruntergeladen, noch kein Parser für .{ext}")),
            ));
        };
        let bytes = std::fs::read(path)?;
        let pages = parser.parse(&bytes)?;
        self.store_pages(item, &pages)
    }

    fn store_pages(&mut self, item: &Item, pages: &[Page]) -> Result<ParseResult> {
        let chunks = chunk_pages(pages);
        let (_, stale) = self.db.replace_chunks(&item.id, &chunks)?;
        let stale_note = (stale > 0)
            .then(|| format!("{stale} Fragen/Karten/Lernzettel dazu als veraltet markiert"));
        if chunks.is_empty() {
            let reason = "kein Text gefunden (Scan ohne erkennbaren Text?)";
            self.db
                .set_item_status(&item.id, ItemStatus::Error, Some(reason))?;
            let note = match stale_note {
                Some(n) => format!("{reason}; {n}"),
                None => reason.to_string(),
            };
            return Ok((0, Some(note)));
        }
        self.db
            .set_item_status(&item.id, ItemStatus::Parsed, None)?;
        Ok((chunks.len(), stale_note))
    }

    fn import_text(&mut self, t: &RemoteText) -> Result<EntryReport> {
        let id = ids::item_id(&self.source.id, &t.remote_id);
        let old = self.db.get_item(&id)?;
        let hash = sha256_hex(t.html.as_bytes());
        let mut n = self.new_item(&t.remote_id, t.kind, &t.title);
        n.section = t.section.clone();
        n.mime = Some("text/html".into());
        n.remote_modified = t.modified;
        n.content_hash = Some(hash.clone());

        let report = |outcome, chunks, note| EntryReport {
            title: t.title.clone(),
            kind: t.kind,
            outcome,
            chunks,
            note,
        };
        if let Some(o) = &old {
            if o.content_hash.as_deref() == Some(hash.as_str()) && o.status == ItemStatus::Parsed {
                return Ok(report(
                    Outcome::Unchanged,
                    self.db.list_chunks(&id)?.len(),
                    None,
                ));
            }
        }
        let text = html_to_text(&t.html);
        if text.trim().is_empty() {
            return self.skip(&n, "kein Text vorhanden");
        }
        let outcome = match &old {
            None => Outcome::New,
            Some(o) if o.content_hash.as_deref() == Some(hash.as_str()) => Outcome::Unchanged,
            Some(_) => Outcome::Changed,
        };
        let item = self.db.upsert_item(&n)?;
        let (chunks, note) = self.store_pages(&item, &[Page { number: None, text }])?;
        Ok(report(outcome, chunks, note))
    }
}

impl Ctx<'_> {
    /// Link speichern (Titel + Adresse), ohne ihn abzurufen.
    fn import_link(&mut self, l: &RemoteLink) -> Result<EntryReport> {
        let id = ids::item_id(&self.source.id, &l.remote_id);
        let old = self.db.get_item(&id)?;
        let outcome = match &old {
            None => Outcome::New,
            Some(o) if o.url.as_deref() == Some(l.url.as_str()) && o.title == l.title => {
                Outcome::Unchanged
            }
            Some(_) => Outcome::Changed,
        };
        let mut n = self.new_item(&l.remote_id, ItemKind::Link, &l.title);
        n.section = l.section.clone();
        n.remote_modified = l.modified;
        n.url = Some(l.url.clone());
        let item = self.db.upsert_item(&n)?;
        // Ein Link hat nichts auszulesen: er ist mit dem Speichern fertig.
        self.db
            .set_item_status(&item.id, ItemStatus::Parsed, None)?;
        Ok(EntryReport {
            title: l.title.clone(),
            kind: ItemKind::Link,
            outcome,
            chunks: 0,
            note: None,
        })
    }
}

/// Liest Text aus einer lokalen Datei (ohne Datenbank), z.B. zum Ausprobieren.
pub fn extract_file(path: &Path) -> Result<Vec<Page>> {
    let ext = extension(&path.to_string_lossy());
    let parsers = parse::default_parsers();
    let parser = parse::parser_for(&parsers, &ext)
        .ok_or_else(|| Error::Parse(format!("kein Parser für .{ext}")))?;
    parser.parse(&std::fs::read(path)?)
}

#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tests;
