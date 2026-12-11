//! OCR für gescannte Dokumente (#13), austauschbar hinter dem Trait [`Ocr`].
//!
//! Recherche und Begründung: `docs/RECHERCHE-OCR.md`. Erste Umsetzung ist
//! Tesseract als externes Programm (`tesseract stdin stdout -l deu`), damit
//! der Build keine C++-Kette braucht. Später möglich: Vision-LLM über Ollama
//! oder `ocrs`, ohne dass Aufrufer sich ändern.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// Erkennt Text in einem Seitenbild (PNG, JPEG, …).
pub trait Ocr {
    /// Kurzname für Ausgaben, z.B. `tesseract`.
    fn name(&self) -> &'static str;
    /// Ist die Engine nutzbar (Programm und Sprachdaten vorhanden)?
    fn is_available(&self) -> bool;
    /// Liest den Text eines Bildes.
    fn recognize(&self, image: &[u8]) -> Result<String>;
}

/// Tesseract als externes Programm.
pub struct TesseractCli {
    /// Programmname oder Pfad.
    pub program: String,
    /// Sprachcode(s) von Tesseract, z.B. `deu` oder `deu+eng`.
    pub lang: String,
}

impl Default for TesseractCli {
    fn default() -> Self {
        Self {
            program: "tesseract".into(),
            lang: "deu".into(),
        }
    }
}

impl Ocr for TesseractCli {
    fn name(&self) -> &'static str {
        "tesseract"
    }

    fn is_available(&self) -> bool {
        let Ok(out) = Command::new(&self.program).arg("--list-langs").output() else {
            return false;
        };
        let text = String::from_utf8_lossy(&out.stdout);
        out.status.success()
            && self
                .lang
                .split('+')
                .all(|l| text.lines().any(|line| line.trim() == l))
    }

    fn recognize(&self, image: &[u8]) -> Result<String> {
        let mut child = Command::new(&self.program)
            .args(["stdin", "stdout", "-l", &self.lang])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| {
                Error::Parse(
                    "Texterkennung nicht möglich: Tesseract ist nicht installiert (mit Sprachdatei „deu“)".into(),
                )
            })?;
        // Eigener Thread zum Schreiben, sonst kann die Pipe bei großen Bildern blockieren.
        let mut stdin = child.stdin.take().expect("stdin ist gepiped");
        let data = image.to_vec();
        let writer = std::thread::spawn(move || stdin.write_all(&data));
        let out = child.wait_with_output()?;
        let _ = writer.join();
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(Error::Parse(format!(
                "Tesseract fehlgeschlagen: {}",
                err.lines().next().unwrap_or("unbekannter Fehler")
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}
