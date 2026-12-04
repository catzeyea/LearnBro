//! Wrapper für Geheimnisse (Tokens, API-Keys, Passwörter).
//!
//! `Debug` und `Display` geben nur `***` aus, damit ein Geheimnis nicht aus
//! Versehen in Logs, Fehlermeldungen oder Panics landet. Den Inhalt bekommt
//! man nur über [`Secret::expose`], damit jede Stelle im Code sichtbar ist,
//! an der das Geheimnis wirklich benutzt wird.
//!
//! Regel: Ein `Secret` gehört nie in ein `tracing`-Feld, auch nicht über
//! `expose()`. Für Logs reicht die maskierte Ausgabe (`?secret` / `%secret`).
//!
//! Bewusst *nicht* implementiert: `Clone`, `PartialEq`, `serde::Serialize`.
//! Kopieren, Vergleichen (Timing) und Serialisieren in DB/Lernpaket sollen
//! nicht nebenbei passieren. Wenn das später nötig wird, gezielt ergänzen.

use std::fmt;

const MASK: &str = "***";

/// Ein Geheimnis, das sich nicht versehentlich ausgeben lässt.
pub struct Secret<T>(T);

impl<T> Secret<T> {
    /// Verpackt einen Wert als Geheimnis.
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Gibt den Inhalt frei. Nur dort aufrufen, wo der Wert wirklich
    /// gebraucht wird (z.B. als Query-Parameter einer Anfrage).
    pub fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> From<T> for Secret<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(MASK)
    }
}

impl<T> fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(MASK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "super-geheimer-token-123";

    #[test]
    fn debug_does_not_leak() {
        let s = Secret::new(RAW.to_string());
        let out = format!("{s:?}");
        assert!(!out.contains(RAW));
        assert_eq!(out, MASK);
    }

    #[test]
    fn pretty_debug_does_not_leak() {
        let s = Secret::new(RAW.to_string());
        assert!(!format!("{s:#?}").contains(RAW));
    }

    #[test]
    fn display_does_not_leak() {
        let s = Secret::new(RAW.to_string());
        assert_eq!(s.to_string(), MASK);
    }

    #[test]
    fn nested_in_struct_does_not_leak() {
        #[derive(Debug)]
        #[allow(dead_code)]
        struct Login {
            user: String,
            token: Secret<String>,
        }
        let l = Login {
            user: "alek".into(),
            token: RAW.to_string().into(),
        };
        let out = format!("{l:?}");
        assert!(out.contains("alek"));
        assert!(!out.contains(RAW));
    }

    #[test]
    fn expose_returns_value() {
        let s = Secret::new(RAW.to_string());
        assert_eq!(s.expose(), RAW);
    }
}
