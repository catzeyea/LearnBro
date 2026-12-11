# Roadmap

Jeder Schritt ist ein Milestone auf GitHub. Gebaut wird mit Claude Code: eine Session pro Schritt, erst Plan, dann Code.

| Nr. | Milestone | Kern |
|---|---|---|
| P0 | Repo-Gerüst | Cargo-Workspace (core, cli, app), CI, `Secret<T>`, Logging, Fehlertyp |
| P1 | Datenmodell & DB | SQLite + Migrationen, Entitäten, Invarianten (keine Frage ohne Quelle) |
| P2 | Moodle-Client | Nur lesend, Whitelist-Enum, Token im Schlüsselbund, sicherer Download |
| P3 | Importer | Moodle → Items/Dateien, Datei-Import, Idempotenz |
| P4 | Parser & Chunker | PDF/DOCX/PPTX → Text mit Seiten, Chunking, OCR-Schnittstelle |
| P5 | LLM-Provider | Trait, Ollama + Claude-API, Hardware-Check, Modellempfehlung |
| P6 | Embeddings & Fach-Chat | Embedding-Modell, sqlite-vec, RAG-Chat mit Quellen |
| P7 | Lernzettel, Aufgaben, Prüfungen | Generatoren mit Grounding und Kritiker, Prüfung aus IHK-Vorlage |
| P8 | Karten & Scheduler | Karten aus Material, SM-2, später FSRS |
| P9 | Lernpaket & Transport | `learnbro.package` v1, `adb push` |
| A* | Android | LearnBroAndroid: Gerüst, Paket-Import, Lernen, UI |

## A* – Lernen unterwegs (Issue #33, umzusetzen in `LearnBroAndroid`)

Die Android-App liegt in einem eigenen Repo. Dieses Repo liefert nur das Lernpaket (`docs/learnbro-package.schema.json`) und die Regeln, die die App einhalten muss.

- [ ] Karten-Session mit SM-2: gleiche Formeln wie `crates/learnbro-core/src/scheduler/sm2.rs`, damit Ergebnisse zum PC passen.
- [ ] Aufgaben und Prüfungsmodus: Aufgaben und Prüfungen aus dem Paket, Rechenaufgaben mit denselben Toleranzen wie `exercise/`.
- [ ] Lernzettel lesen: Abschnitte mit Quellenverweis anzeigen (siehe `docs/LERNZETTEL.md`).
- [ ] UI nach LearnBro-Figma-Optik.

Das Paket validiert die App streng, auch eindeutige IDs und Verweise (siehe DESIGN.md).

Ideen ohne festen Zeitpunkt: Label `idee`.
