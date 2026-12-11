# Recherche: OCR auf dem Desktop (#13)

Stand Dez. 2026. Ziel: gescannte IHK-Prüfungen (Bild-PDFs) lesbar machen, bevor sie als Vorlage (`import file --kind exam`) oder Material dienen. Heute liefert `pdf-extract` bei reinen Scans keinen Text (Import meldet „kein Text gefunden“).

## Kandidaten

| Kandidat | Art | Deutsch | Einbindung | Eindruck |
|---|---|---|---|---|
| [Tesseract](https://github.com/tesseract-ocr/tesseract) als Programm (`tesseract bild out -l deu`) | externes Programm | Sprachdatei `deu` | Aufruf per Prozess, kein neues Crate | ausgereift, überall installierbar; Nutzer muss es installieren |
| [tesseract-rs](https://github.com/cafercangundogdu/tesseract-rs) (MIT) | Rust-Bindung | `deu` über `TESSERACT_EMBED_LANGUAGES` einbettbar | baut Tesseract + Leptonica mit (C++-Compiler, CMake, Rust ≥ 1.88), oder System-Tesseract mit `use-system-tesseract` | schwere Build-Kette; Pflegezustand aus der README nicht erkennbar |
| [ocrs](https://github.com/robertknight/ocrs) (Apache-2.0/MIT) | reines Rust, ONNX-Modelle | README: „currently recognizes the Latin alphabet only“, Umlaute unbestätigt | Crate + Modelle (laden beim ersten Start nach `~/.cache/ocrs`) | „early preview“, „more errors than commercial engines“; Lizenz der Modelle in der README nicht genannt |

## Empfehlung (Annahme, noch nicht an echten Scans geprüft)
1. **Tesseract als externes Programm** hinter der vorhandenen Parser-Schnittstelle: Seiten aus dem PDF rendern, `tesseract … -l deu` aufrufen, Text je Seite als `Page` liefern. Vorteile: keine neue Abhängigkeit im Build, keine C++-Kette in CI, Qualität bekannt. Nachteil: Nutzer installiert Tesseract samt `deu` (die App kann prüfen, ob es da ist, und das erklären).
2. Rendern der PDF-Seiten zu Bildern braucht ein weiteres Werkzeug (z. B. `pdftoppm` aus poppler-utils) oder ein Crate; Auswahl offen.
3. `ocrs` später neu bewerten, wenn es Deutsch ausdrücklich unterstützt.

## Umsetzung
`parse::ocr` enthält den Trait `Ocr` (`is_available`, `recognize(bild)`) und `TesseractCli` (Standard: `tesseract stdin stdout -l deu`). Weitere Engines (z. B. Vision-LLM über Ollama) lassen sich als weitere Implementierung ergänzen. Noch nicht angebunden: PDF-Seiten rendern und im Import verwenden.

## Offen
- Echte Scans (IHK-Prüfung) ausprobieren: Trefferquote bei Umlauten, Tabellen, Formeln.
- Rendern der Seiten: Werkzeug festlegen und Lizenz/Verfügbarkeit unter Windows prüfen.
- Hinweis in der App, wenn ein PDF nur aus Bildern besteht („Dieses PDF ist ein Scan. Für Texterkennung installiere Tesseract.“).
