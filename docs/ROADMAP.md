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

## UI-Refactor (Übersicht: Issue #138)

Milestone „UI-Refactor“. Stand 13.12.2026, abgeglichen mit Code und `docs/DESIGN.md`, nicht mit dem Status der Issues auf GitHub. Ein Haken heißt „im Code vorhanden“, nicht „abgenommen“.

**1. Fundament**
- [x] #123 Aus der Lernsitzung herauskommen
- [x] #125 Design-System: Tokens, Komponenten, Icons
- [x] #124 Einheitliche Dropdowns und Formularelemente

**2. KI-Wahl**
- [x] #126 KI-Wahl bei jeder Aktion (laut `DESIGN.md` in Fach-Chat, Karten und Lernzetteln)
- [x] #134 Einstellungen und KI-Einrichtung

**3. Navigation und Arbeiten**
- [x] #131 Fachzentrierte Navigation
- [x] #127 Bereich „Arbeiten“
- [ ] #128 Arbeit anlegen (ein Formular gibt es seit #127, Umfang von #128 noch prüfen)
- [ ] #129 KI-Themensuche
- [ ] #130 Erzeugen und Lernplan aus der Arbeit

**4. Feinschliff**
- [x] #132 Übungsaufgaben und Prüfungen in der App (Erzeugen bleibt vorerst im Terminal)
- [x] #133 Lernsitzung polieren
- [ ] #135 Startseite „Heute“ (Seite vorhanden, Umfang von #135 noch prüfen)
- [x] #136 Responsive, Hell/Dunkel, Tastatur, UI-Tests
- [ ] #137 Zweite Meinung der anderen KI

**Weitere Ideen**
- [ ] #139 Prüfungs-Countdown mit anpassendem Lernplan (nur der Countdown ist vorhanden)
- [ ] #140 Probearbeit aus den Themen einer Arbeit
- [ ] #141 Fortschritts-Ampel pro Thema
- [ ] #142 KI-Kennzeichnung und Neu erzeugen mit anderer KI
- [ ] #143 Fotos von Mitschriften per OCR (OCR-Grundlage aus #13 vorhanden)
- [x] #144 Lernstatistik
