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

    /// Netzwerk-/HTTP-Fehler (Text ist geschwärzt).
    #[error("Verbindungsfehler: {0}")]
    Http(String),

    /// Fehler, den Moodle gemeldet hat (z.B. `invalidlogin`, `invalidtoken`).
    #[error("Moodle meldet {errorcode}: {message}")]
    Moodle { errorcode: String, message: String },

    /// Download aus Sicherheitsgründen oder wegen falscher Antwort abgelehnt.
    #[error("Download abgelehnt: {0}")]
    DownloadRejected(String),

    /// Datei größer als erlaubt.
    #[error("Datei größer als das Limit von {limit} Bytes")]
    TooLarge { limit: u64 },

    /// Schlüsselbund nicht verfügbar oder Fehler beim Zugriff.
    #[error("Schlüsselbund: {0}")]
    Keyring(String),

    /// Datei konnte nicht gelesen bzw. kein Text extrahiert werden.
    #[error("Parser: {0}")]
    Parse(String),

    /// Fehler des Sprachmodells bzw. seiner API (Text ohne Geheimnisse).
    #[error("KI: {0}")]
    Llm(String),

    /// Cloud-KI ist für dieses Fach nicht erlaubt (#34).
    #[error("Cloud-KI ist für das Fach „{0}“ nicht erlaubt – lokal arbeiten oder mit `learnbro ai allow-cloud {0}` erlauben")]
    CloudNotAllowed(String),

    /// Übertragung auf das Handy fehlgeschlagen (adb o.ä.).
    #[error("Übertragung: {0}")]
    Transport(String),

    /// Abgeleiteter Inhalt ohne Quell-Chunk (Grounding-Regel).
    #[error("{0} hat keine Quelle – ohne Quelle wird nichts gespeichert")]
    MissingSource(String),
}

/// Kurzform für Ergebnisse aus learnbro-core.
pub type Result<T, E = Error> = std::result::Result<T, E>;
