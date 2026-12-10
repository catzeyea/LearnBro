//! Lokale Dateien als [`MaterialSource`]: eine Datei oder ein ganzer Ordner
//! (mit Unterordnern), z.B. Teams-Exporte, eigene Mitschriften oder eine
//! hochgeladene IHK-Prüfung (#6).
//!
//! Kennung (`remote_id`) ist der absolute Pfad. Dieselbe Datei an zwei Orten
//! ergibt also zwei Items; dafür bleibt eine geänderte Datei dasselbe Item
//! (neue Version statt neuer Eintrag).
//!
//! Versteckte Dateien und Ordner (Name beginnt mit `.`) und symbolische Links
//! werden übersprungen (keine Schleifen, nichts außerhalb des gewählten Ordners).

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use super::{Listing, MaterialSource, RemoteEntry, RemoteFile};
use crate::error::{Error, Result};
use crate::model::{ItemKind, Source, SourceType};
use crate::moodle::Download;

/// ID der Quelle für alle lokal importierten Dateien.
pub const LOCAL_SOURCE_ID: &str = "src_upload_local";

/// Eine Datei oder ein Ordner vom Rechner.
pub struct LocalFileSource {
    root: PathBuf,
    kind: ItemKind,
}

impl LocalFileSource {
    /// `kind` ist `file` oder `exam` (für alle gefundenen Dateien).
    pub fn new(path: &Path, kind: ItemKind) -> Result<Self> {
        if !matches!(kind, ItemKind::File | ItemKind::Exam) {
            return Err(Error::InvalidInput(format!(
                "lokaler Import nur als file oder exam, nicht {kind}"
            )));
        }
        let root = path
            .canonicalize()
            .map_err(|e| Error::InvalidInput(format!("{} nicht gefunden: {e}", path.display())))?;
        Ok(Self { root, kind })
    }

    fn entry(&self, path: &Path, meta: &std::fs::Metadata) -> RemoteFile {
        let section = if self.root.is_dir() {
            path.parent()
                .and_then(|p| p.strip_prefix(&self.root).ok())
                .map(|p| p.to_string_lossy().into_owned())
                .filter(|p| !p.is_empty())
                .or_else(|| {
                    self.root
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                })
        } else {
            None
        };
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64);
        let full = path.to_string_lossy().into_owned();
        RemoteFile {
            remote_id: full.clone(),
            filename: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            kind: self.kind,
            section,
            size: Some(meta.len()),
            modified,
            mime: None,
            url: full,
        }
    }

    fn walk(&self, dir: &Path, listing: &mut Listing) -> Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let meta = std::fs::symlink_metadata(&path)?;
            if meta.file_type().is_symlink() {
                listing
                    .ignored
                    .push(format!("Verknüpfung (Symlink): {}", path.display()));
            } else if meta.is_dir() {
                self.walk(&path, listing)?;
            } else if meta.is_file() {
                listing
                    .entries
                    .push(RemoteEntry::File(self.entry(&path, &meta)));
            }
        }
        Ok(())
    }
}

impl MaterialSource for LocalFileSource {
    fn source(&self) -> Source {
        Source {
            id: LOCAL_SOURCE_ID.into(),
            source_type: SourceType::Upload,
            base_url: None,
            name: "Lokale Dateien".into(),
        }
    }

    fn list(&self) -> Result<Listing> {
        let mut listing = Listing::default();
        let meta = std::fs::metadata(&self.root)?;
        if meta.is_dir() {
            self.walk(&self.root, &mut listing)?;
        } else {
            listing
                .entries
                .push(RemoteEntry::File(self.entry(&self.root, &meta)));
        }
        Ok(listing)
    }

    /// Kopiert die Datei nach `dest` und berechnet dabei den SHA-256.
    fn fetch(&self, file: &RemoteFile, dest: &Path, max_bytes: u64) -> Result<Download> {
        let src = Path::new(&file.url);
        // Nur Dateien, die list() unter dem gewählten Pfad gefunden hat.
        if !src.starts_with(&self.root) {
            return Err(Error::InvalidInput(format!(
                "{} liegt nicht unter {}",
                src.display(),
                self.root.display()
            )));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut input = File::open(src)?.take(max_bytes + 1);
        let mut out = File::create(dest)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > max_bytes {
                drop(out);
                let _ = std::fs::remove_file(dest);
                return Err(Error::TooLarge { limit: max_bytes });
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n])?;
        }
        out.flush()?;
        Ok(Download {
            bytes: total,
            sha256: hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            content_type: None,
        })
    }
}

/// Importiert eine Datei oder einen Ordner in ein Fach (wird angelegt, falls neu).
/// Gemeinsamer Einstieg für die Oberfläche. `exam` markiert alles als Prüfungsvorlage.
pub fn import_path(
    db: &mut crate::db::Db,
    path: &Path,
    subject_name: &str,
    exam: bool,
    files_dir: &Path,
) -> Result<super::ImportReport> {
    let name = subject_name.trim();
    if name.is_empty() {
        return Err(Error::InvalidInput("Bitte ein Fach angeben.".into()));
    }
    let kind = if exam { ItemKind::Exam } else { ItemKind::File };
    let src = LocalFileSource::new(path, kind)?;
    let subject = match db.subject_by_name(name)? {
        Some(s) => s,
        None => db.create_subject(name)?,
    };
    super::import(
        db,
        &src,
        &subject,
        files_dir,
        &super::ImportOptions::default(),
    )
}
