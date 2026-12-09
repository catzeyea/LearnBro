//! Auto-Sync (#10): prüfen, ob es im Kurs Neues gibt, **ohne** etwas
//! herunterzuladen oder zu ändern.
//!
//! Verglichen wird die Auflistung der Quelle (eine einzige Anfrage je Kurs,
//! bei Büchern zusätzlich je Kapitel) mit den gespeicherten Einträgen:
//! - Datei: neu, wenn es sie noch nicht gibt (oder sie bisher wegen Typ/Größe
//!   übersprungen war und jetzt passt); geändert, wenn `timemodified` abweicht.
//!   Fehlt `timemodified` auf einer Seite, lässt sich nichts sagen → unverändert.
//!   Der Inhalts-Hash wird erst beim Import verglichen (dann steht „geändert“
//!   im Bericht, und abgeleitete Inhalte werden dabei als `stale` markiert).
//! - Text (Label, Aufgabe, Seite, Kapitel): Hash des HTML.
//! - Link: Adresse oder Titel.

use super::{extension, ImportOptions, Listing, MaterialSource, RemoteEntry};
use crate::db::Db;
use crate::error::Result;
use crate::ids;
use crate::model::{ItemKind, ItemStatus, Subject};
use crate::parse::html::html_to_text;

use sha2::{Digest, Sha256};

/// Ein Eintrag, der neu oder geändert ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub title: String,
    pub kind: ItemKind,
}

/// Ergebnis der Prüfung.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub new: Vec<Change>,
    pub changed: Vec<Change>,
    pub unchanged: usize,
    /// Einträge, die der Import ohnehin überspringt (Dateityp, Größe, ohne Text).
    pub not_importable: usize,
}

impl SyncReport {
    /// Gibt es etwas zu importieren?
    pub fn has_updates(&self) -> bool {
        !self.new.is_empty() || !self.changed.is_empty()
    }
}

/// Listet die Quelle und vergleicht mit der Datenbank. Schreibt nichts.
pub fn check_updates(
    db: &Db,
    src: &dyn MaterialSource,
    subject: &Subject,
    opts: &ImportOptions,
) -> Result<SyncReport> {
    let source = src.source();
    let listing = src.list()?;
    classify(db, &source.id, subject, &listing, opts)
}

/// Vergleich ohne Netz (getrennt, damit testbar).
pub fn classify(
    db: &Db,
    source_id: &str,
    subject: &Subject,
    listing: &Listing,
    opts: &ImportOptions,
) -> Result<SyncReport> {
    let mut r = SyncReport::default();
    for entry in &listing.entries {
        let (remote_id, title, kind) = match entry {
            RemoteEntry::File(f) => (&f.remote_id, &f.filename, f.kind),
            RemoteEntry::Text(t) => (&t.remote_id, &t.title, t.kind),
            RemoteEntry::Link(l) => (&l.remote_id, &l.title, ItemKind::Link),
        };
        let old = db
            .get_item(&ids::item_id(source_id, remote_id))?
            .filter(|o| o.subject_id == subject.id);
        let change = Change {
            title: title.clone(),
            kind,
        };
        enum Verdict {
            New,
            Changed,
            Same,
            Skip,
        }
        let verdict = match entry {
            RemoteEntry::File(f) => {
                let importable = opts.extensions.contains(&extension(&f.filename))
                    && f.size.is_none_or(|s| s <= opts.max_bytes);
                match &old {
                    _ if !importable => Verdict::Skip,
                    None => Verdict::New,
                    Some(o) if o.status == ItemStatus::Skipped => Verdict::New,
                    Some(o) => match (o.remote_modified, f.modified) {
                        (Some(a), Some(b)) if a != b => Verdict::Changed,
                        _ => Verdict::Same,
                    },
                }
            }
            RemoteEntry::Text(t) => {
                if html_to_text(&t.html).trim().is_empty() {
                    Verdict::Skip
                } else {
                    let hash: String = Sha256::digest(t.html.as_bytes())
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    match &old {
                        None => Verdict::New,
                        Some(o) if o.content_hash.as_deref() == Some(hash.as_str()) => {
                            Verdict::Same
                        }
                        Some(_) => Verdict::Changed,
                    }
                }
            }
            RemoteEntry::Link(l) => match &old {
                None => Verdict::New,
                Some(o) if o.url.as_deref() == Some(l.url.as_str()) && o.title == l.title => {
                    Verdict::Same
                }
                Some(_) => Verdict::Changed,
            },
        };
        match verdict {
            Verdict::New => r.new.push(change),
            Verdict::Changed => r.changed.push(change),
            Verdict::Same => r.unchanged += 1,
            Verdict::Skip => r.not_importable += 1,
        }
    }
    Ok(r)
}
