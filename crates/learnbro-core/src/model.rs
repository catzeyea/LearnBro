//! Datenmodell (siehe docs/DESIGN.md, Abschnitt Entitäten).
//!
//! Rohmaterial: [`Source`], [`Subject`], [`Item`], [`Chunk`].
//! Abgeleitetes (neu erzeugbar): [`Question`], [`Exam`], [`Card`], [`StudySheet`].
//!
//! Zeitstempel sind Unix-Sekunden (UTC).

use crate::error::{Error, Result};

/// Erzeugt ein String-Enum mit `as_str`/`parse` und SQLite-Umwandlung.
/// Die Strings sind das, was in der Datenbank steht. Nicht umbenennen,
/// ohne eine Migration zu schreiben.
macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $var:ident => $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$vm])* $var),+ }

        impl $name {
            /// Alle Varianten.
            pub const ALL: &'static [$name] = &[$($name::$var),+];

            /// Wert, wie er in der Datenbank steht.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$var => $s),+ }
            }

            /// Liest einen Datenbank-Wert.
            pub fn parse(s: &str) -> Result<Self> {
                match s {
                    $($s => Ok($name::$var),)+
                    other => Err(Error::InvalidInput(format!(
                        concat!("unbekannter Wert für ", stringify!($name), ": {}"), other
                    ))),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl rusqlite::types::ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(self.as_str().into())
            }
        }

        impl rusqlite::types::FromSql for $name {
            fn column_result(v: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                let s = v.as_str()?;
                $name::parse(s).map_err(|e| rusqlite::types::FromSqlError::Other(Box::new(e)))
            }
        }
    };
}

str_enum!(
    /// Art der Quelle.
    SourceType { Moodle => "moodle", Upload => "upload", Share => "share", Teams => "teams" }
);

str_enum!(
    /// Art eines Material-Stücks.
    ItemKind {
        File => "file",
        Assignment => "assignment",
        Link => "link",
        Text => "text",
        /// Hochgeladene (IHK-)Prüfung als Vorlage.
        Exam => "exam",
    }
);

str_enum!(
    /// Verarbeitungsstand eines Items.
    ItemStatus { New => "new", Parsed => "parsed", Skipped => "skipped", Error => "error" }
);

str_enum!(
    /// Aufgabentyp.
    QuestionType { MultipleChoice => "mc", Free => "free", Calc => "calc", Case => "case" }
);

str_enum!(
    /// Schwierigkeitsgrad einer Aufgabe.
    Difficulty { Easy => "easy", Medium => "medium", Hard => "hard" }
);

str_enum!(
    /// Herkunft einer Aufgabe.
    QuestionOrigin { Generated => "generated", ExamDerived => "exam-derived" }
);

str_enum!(
    /// Qualitätsstatus generierter Inhalte.
    ContentStatus { Ok => "ok", Flagged => "flagged", Rejected => "rejected" }
);

/// Woher Material kommt. Enthält nie Zugangsdaten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: String,
    pub source_type: SourceType,
    /// z.B. `https://moodle.bildung.koblenz.de` (ohne Token)
    pub base_url: Option<String>,
    pub name: String,
}

/// Ein Fach (z.B. LF7) = ein eigener Kontext.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub id: String,
    pub name: String,
}

/// Ein Stück Material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Deterministisch aus (Quelle, remote id), siehe [`crate::ids::item_id`].
    pub id: String,
    pub subject_id: String,
    pub source_id: String,
    pub remote_id: String,
    pub kind: ItemKind,
    pub title: String,
    pub section: Option<String>,
    pub mime: Option<String>,
    /// SHA-256 des Inhalts (hex), falls schon bekannt.
    pub content_hash: Option<String>,
    pub remote_modified: Option<i64>,
    pub status: ItemStatus,
    pub skip_reason: Option<String>,
    /// Adresse bei `kind = link` (nie mit Token).
    pub url: Option<String>,
}

/// Textstück eines Items, Grundlage für Suche und Quellenangaben.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub id: String,
    pub item_id: String,
    pub ordinal: i64,
    pub text: String,
    pub page_from: Option<i64>,
    pub page_to: Option<i64>,
}

/// Aufgabe mit Musterlösung. Hat immer mindestens einen Quell-Chunk.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub id: String,
    pub subject_id: String,
    pub question_type: QuestionType,
    pub prompt: String,
    pub solution: String,
    pub points: Option<f64>,
    pub origin: QuestionOrigin,
    pub status: ContentStatus,
    pub generator_model: Option<String>,
    pub difficulty: Option<Difficulty>,
    /// Antwortmöglichkeiten (nur Multiple Choice, sonst leer).
    pub choices: Vec<Choice>,
    /// Ergebnis der Prüfung per Code, z.B. „Nachgerechnet: 2400 * 0.19 = 456“.
    pub check_note: Option<String>,
    pub source_chunk_ids: Vec<String>,
}

/// Antwortmöglichkeit einer Multiple-Choice-Aufgabe.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    pub text: String,
    pub correct: bool,
}

/// Zusammenstellung von Aufgaben: Übungsblatt oder (später) Prüfung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exam {
    pub id: String,
    pub title: String,
    pub subject_ids: Vec<String>,
    /// Vorlage, falls aus einer IHK-Prüfung abgeleitet.
    pub derived_from_item_id: Option<String>,
    pub time_limit_minutes: Option<i64>,
    /// Aufgaben in Reihenfolge.
    pub question_ids: Vec<String>,
}

/// Kurzinfo für Listen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamSummary {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub questions: i64,
    /// Mindestens eine Aufgabe ist veraltet (Material hat sich geändert).
    pub stale: bool,
}

/// Active-Recall-Karte. Hat immer mindestens einen Quell-Chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub subject_id: String,
    pub front: String,
    pub back: String,
    pub source_chunk_ids: Vec<String>,
    /// Anzeigename der KI, die die Karte erzeugt hat; `None` bei alten oder importierten Karten.
    pub generator_model: Option<String>,
}

/// Lernzettel. Jeder Abschnitt hat mindestens einen Quell-Chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudySheet {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub generator_model: Option<String>,
    pub sections: Vec<StudySheetSection>,
}

/// Abschnitt eines Lernzettels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudySheetSection {
    pub heading: String,
    pub body: String,
    pub source_chunk_ids: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enums_roundtrip() {
        for v in ItemKind::ALL {
            assert_eq!(ItemKind::parse(v.as_str()).unwrap(), *v);
        }
        for v in ItemStatus::ALL {
            assert_eq!(ItemStatus::parse(v.as_str()).unwrap(), *v);
        }
        for v in QuestionType::ALL {
            assert_eq!(QuestionType::parse(v.as_str()).unwrap(), *v);
        }
        assert!(ItemKind::parse("quatsch").is_err());
    }
}
