//! Trockenlauf (#77): zeigt vorab, was ein Import mitnehmen würde und was
//! übersprungen wird, ohne etwas zu laden oder zu speichern.

use super::{extension, human_mb, ImportOptions, MaterialSource, RemoteEntry};
use crate::error::Result;

/// Eine Datei, die importiert würde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewFile {
    pub title: String,
    pub size: Option<u64>,
}

/// Eine Datei oder ein Eintrag, der übersprungen wird, mit Grund.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewSkip {
    pub title: String,
    pub reason: String,
}

/// Ergebnis des Trockenlaufs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preview {
    pub importable: Vec<PreviewFile>,
    pub skipped: Vec<PreviewSkip>,
    /// Nicht lesbare Pfade der Quelle (z.B. Symlinks).
    pub ignored: Vec<String>,
}

impl Preview {
    /// Summe der Dateigrößen der importierbaren Dateien.
    pub fn total_bytes(&self) -> u64 {
        self.importable.iter().filter_map(|f| f.size).sum()
    }
}

/// Listet die Quelle und sortiert nach importierbar/übersprungen. Es wird
/// nichts heruntergeladen und nichts in die Datenbank geschrieben.
pub fn preview(src: &dyn MaterialSource, opts: &ImportOptions) -> Result<Preview> {
    let listing = src.list()?;
    let mut p = Preview {
        ignored: listing.ignored,
        ..Preview::default()
    };
    for entry in listing.entries {
        match entry {
            RemoteEntry::File(f) => {
                let ext = extension(&f.filename);
                if !opts.extensions.contains(&ext) {
                    let what = if ext.is_empty() {
                        "ohne Endung".to_string()
                    } else {
                        format!(".{ext}")
                    };
                    p.skipped.push(PreviewSkip {
                        title: f.filename,
                        reason: format!("Dateityp {what} wird nicht importiert"),
                    });
                } else if let Some(size) = f.size.filter(|&s| s > opts.max_bytes) {
                    p.skipped.push(PreviewSkip {
                        title: f.filename,
                        reason: format!(
                            "zu groß ({} > {})",
                            human_mb(size),
                            human_mb(opts.max_bytes)
                        ),
                    });
                } else {
                    p.importable.push(PreviewFile {
                        title: f.filename,
                        size: f.size,
                    });
                }
            }
            RemoteEntry::Text(t) => p.importable.push(PreviewFile {
                title: t.title,
                size: None,
            }),
            RemoteEntry::Link(l) => p.importable.push(PreviewFile {
                title: l.title,
                size: None,
            }),
        }
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::LocalFileSource;
    use crate::model::ItemKind;

    /// Synthetische Testdateien, nichts Echtes.
    #[test]
    fn preview_sorts_files_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("lb_preview_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("Woche 1")).unwrap();
        std::fs::write(dir.join("Woche 1").join("a.txt"), "Text").unwrap();
        std::fs::write(dir.join("b.msi"), [0u8; 4]).unwrap();
        std::fs::write(dir.join("ohne"), "x").unwrap();
        let src = LocalFileSource::new(&dir, ItemKind::File).unwrap();
        let p = preview(&src, &ImportOptions::default()).unwrap();
        assert_eq!(p.importable.len(), 1);
        assert_eq!(p.importable[0].title, "a.txt");
        assert_eq!(p.skipped.len(), 2);
        assert!(p.skipped.iter().any(|s| s.reason.contains(".msi")));
        assert!(p.skipped.iter().any(|s| s.reason.contains("ohne Endung")));
        assert_eq!(p.total_bytes(), 4);

        let small = ImportOptions {
            max_bytes: 2,
            ..ImportOptions::default()
        };
        let p = preview(&src, &small).unwrap();
        assert!(p.importable.is_empty());
        assert!(p.skipped.iter().any(|s| s.reason.contains("zu groß")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SYNTHETISCH: Fotos werden nur beim Import eigener Dateien angenommen (#122).
    #[test]
    fn images_are_importable_only_with_local_options() {
        let dir = std::env::temp_dir().join(format!("lb_preview_img_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("scan.JPG"), [0u8; 4]).unwrap();
        let src = LocalFileSource::new(&dir, ItemKind::File).unwrap();
        let p = preview(&src, &ImportOptions::default()).unwrap();
        assert!(p.importable.is_empty());
        let p = preview(&src, &ImportOptions::local()).unwrap();
        assert_eq!(p.importable.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod import_path_tests {
    use crate::db::Db;
    use crate::import::local::import_path;

    /// SYNTHETISCHE Testdatei.
    #[test]
    fn import_path_creates_subject_and_rejects_empty_name() {
        let dir = std::env::temp_dir().join(format!("lb_ip_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "Ein kurzer Testtext.").unwrap();
        let mut db = Db::open_in_memory().unwrap();
        let files = dir.join("_files");
        assert!(import_path(&mut db, &dir, "  ", false, &files).is_err());
        let r = import_path(&mut db, &dir, "Testfach", false, &files).unwrap();
        assert_eq!(r.entries.len(), 1);
        assert!(db.subject_by_name("Testfach").unwrap().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
