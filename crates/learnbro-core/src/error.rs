//! Zentraler Fehlertyp von learnbro-core.
//!
//! Bibliothek: `thiserror` (https://docs.rs/thiserror). Die Bibliothek gibt
//! typisierte Fehler zurück, damit CLI und App gezielt reagieren können
//! (z.B. "Login abgelaufen" anders behandeln als "Datei zu groß").
//! `anyhow` wird nur im CLI benutzt, um Fehler mit Kontext auszugeben.
//!
//! Regel: Fehlermeldungen enthalten nie Geheimnisse oder URLs mit Token.

use thiserror::Error;

/// Fehler aus learnbro-core. Varianten kommen mit den Modulen dazu.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// Ein-/Ausgabefehler (Dateien, Ordner).
    #[error("Ein-/Ausgabefehler: {0}")]
    Io(#[from] std::io::Error),

    /// Fehler der Datenbank.
    #[error("Datenbankfehler: {0}")]
    Db(#[from] rusqlite::Error),

    /// Ungültige Konfiguration oder Eingabe.
    #[error("Ungültige Eingabe: {0}")]
    InvalidInput(String),

    /// Objekt nicht gefunden.
    #[error("Nicht gefunden: {0}")]
    NotFound(String),

    /// Abgeleiteter Inhalt ohne Quell-Chunk (Grounding-Regel).
    #[error("{0} hat keine Quelle – ohne Quelle wird nichts gespeichert")]
    MissingSource(String),
}

/// Kurzform für Ergebnisse aus learnbro-core.
pub type Result<T, E = Error> = std::result::Result<T, E>;
