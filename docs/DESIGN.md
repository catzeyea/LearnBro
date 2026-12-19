# LearnBro – Design

Stand: P0–P2 fertig, P3/P4 teilweise (Dez. 2026). Quelle: Planungschats, Moodle-Test vom 25.11.2026.

## Hardware-Check und Modellempfehlung (#15, Stand Dez. 2026)
- `learnbro ai hardware [--vram GB] [--ram GB] [--pull [MODELL]]`: liest RAM/Threads (`/proc`), GPU/VRAM (NVIDIA: `nvidia-smi`; AMD: sysfs `mem_info_vram_total`, nur Linux), prüft, ob Ollama läuft, und empfiehlt ein Modell. Code: `learnbro-core/src/hardware/`.
- Empfehlung = Faustregel: größtes Modell aus der Liste (Ollama-Modellseiten: qwen3 4b 2,5 / 8b 5,2 / 14b 9,3 / 30b 19 / 32b 20 GB, gpt-oss:20b 14 GB) mit 10 % Aufschlag für Kontext (geschätzt) im VRAM. Ohne passende GPU: CPU-Weg nur bis 8B und mit Warnung „langsam“; reicht auch das nicht: Hinweis auf Cloud-KI.
- `--pull` lädt über `POST /api/pull` (Stream) mit Fortschritt. Windows/macOS-Erkennung fehlt; dort `--vram`/`--ram` angeben. Der App-Button (#35) kann dieselben Core-Funktionen nutzen.

## Ziel
Material aus Moodle (und manuell importierten Dateien, z.B. Teams-Exporte) holen, pro Fach eine Wissensbasis bauen und daraus mit KI Lernzettel, Aufgaben, neu generierte Prüfungen und Active-Recall-Karten erstellen. Nutzer: Alek und Freunde, privat. Start mit **LF7**, später alle Fächer. **Kern ist Active Recall.**

## Prüfung aus IHK-Vorlage (#23, Stand Dez. 2026)
- Vorlage: eigene alte Prüfung mit `learnbro import file PDF --subject LF7 --kind exam`. Dann `learnbro exam new LF7 --template TITEL [--topic T | --item TITEL] [--difficulty schwer]`.
- Ablauf (`examgen/`): Das Modell liest nur den **Aufbau** (Titel, Zeit, je Aufgabe Typ, Punkte, Thema) aus dem Vorlagentext. Die neuen Aufgaben entstehen aus dem Fachmaterial; die Vorlage selbst ist nie Quelle (Items der Art `exam` werden ausgefiltert) und ihre Aufgaben werden nicht übernommen. Danach derselbe Weg wie bei Übungsaufgaben (Code-Prüfung, Nachrechnen, Kritik, Überarbeitung, Quellenpflicht). Gespeichert mit `derived_from_item_id` und `time_limit_minutes`.
- Prüfungsmodus: `learnbro exam run FACH [NR] [--minutes N]`. Aufgaben nacheinander mit Restzeit; die Zeit wird nach jeder Antwort geprüft (ein blockierendes Lesen lässt sich im Terminal nicht abbrechen). Auswertung: Multiple Choice automatisch, sonst Musterlösung mit Quelle und eigene Punkte; Gesamtnote nach dem üblichen IHK-Schlüssel (100–92 = 1 … unter 30 = 6, eine Annahme). Ergebnisse werden noch nicht gespeichert.
- Scans: ohne Text (kein OCR, #13) bricht `exam new` mit Hinweis ab. Nur selbst hochgeladene Prüfungen; die Vorlage landet nicht im Lernpaket, ihr Text geht nur an das gewählte Modell (Cloud-Erlaubnis pro Fach gilt).

## Entscheidungen
- PC-Teil in Rust (Tauri 2), Android-Teil in Kotlin/Compose (minSdk 33), zwei Repos nach ThorBro-Vorbild.
- Lokale KI (Ollama) auf dem PC **oder** beliebiges KI-Abo/API. Hardware-Check und Modell-Setup in der App.
- Import zuerst am PC, Sync per USB (`adb push`), später WLAN/Tailscale (Transport austauschbar).
- Teams: manueller Import (Datei/Teilen), kein Scraper.
- Jeder Nutzer nutzt seinen eigenen Account, alle Daten lokal, kein zentraler Server.
- Chat/RAG zunächst nur am PC.
- Wiederholungsplaner: SM-2 und FSRS (Variante 4.5, Standardgewichte, #28), austauschbar hinter `Scheduler`.
- IHK-Prüfungen laden Nutzer selbst hoch (Zusatzfunktion).
- Reihenfolge: Import → Fach-Chat (RAG) → Prüfungs-/Aufgaben-Generator → Active Recall.

## Lernzettel-Formate (#21, Stand Dez. 2026)
- `learnbro sheet new FACH --style standard|glossar|cheatsheet|uebersicht|vergleich|einsteiger` (mit `--topic`/`--item`/`--length` wie bisher). Alle Formate laufen durch dieselbe Pipeline (Entwurf → Kritik → Überarbeitung) und dieselbe Quellenpflicht; nur die Vorlage im Prompt wechselt (`sheet::Style`, `generate_styled`; `generate` bleibt der Standard).
- Glossar: Begriff + Ein-Satz-Definition, alphabetisch. Cheat-Sheet: Stichpunkte für eine A4-Seite. Übersicht: Mermaid-`mindmap` plus Erklärung der Zusammenhänge. Vergleich: Markdown-Tabellen, fehlende Angaben als „–“. Einsteiger: einfache Sprache, Alltagsvergleiche nur als Vergleich, Fakten aus den Quellen.
- Mermaid und Tabellen sind Markdown-Text im Abschnitt; Markdown-Ausgabe zeigt sie in jedem Mermaid-fähigen Viewer. Die HTML-Druckansicht (#20) rendert beides noch nicht (Tabellen/Mermaid erscheinen als Text).

## Moodle-Fakten (an der echten Instanz bestätigt)
- Instanz: `https://moodle.bildung.koblenz.de`
- Token: `/login/token.php` mit **Benutzername** (nicht E-Mail) + Passwort und `service=moodle_mobile_app`. Doku: https://docs.moodle.org/dev/Creating_a_web_service_client
- `core_webservice_get_site_info` listet erlaubte Funktionen. Für den Import nutzbar u.a.: `core_enrol_get_users_courses`, `core_course_get_contents`, `mod_resource_get_resources_by_courses`, `mod_folder_get_folders_by_courses`, `mod_page_get_pages_by_courses`, `mod_book_get_books_by_courses`, `mod_url_get_urls_by_courses`, `mod_assign_get_assignments`, `core_files_get_files`.
- **Der Token kann auch schreiben** (z.B. `mod_assign_save_submission`, `core_message_send_instant_messages`, `tool_mobile_get_autologin_key`). Deshalb ruft LearnBro nur eine feste Whitelist lesender Funktionen auf.
- Datei-Download: `fileurl` + `&token=<token>` funktioniert (getestet).
- LF7-Kurs: 4 PDFs, 1 DOCX, 5 Aufgaben (`assign`, Text in der Aufgabe), Links, Labels, Foren; dazu `.msi` (18 MB) und `.zip` (12 MB), die nicht brauchbar sind. Mehrere Abschnitte leer. Teams-Material wird deshalb wichtig.
- LearnBro ruft `server.php` per **POST** auf (Token im Body statt in der URL). An der echten Instanz bestätigt (Dez. 2026: login, courses, contents, download).
- Datei-Downloads folgen keinen Weiterleitungen (Token-Schutz). Beim Test mit LF7 (Kurs 4052) gab es keine Weiterleitung.
- `label`-Text steht in `modules[].description` (HTML), Labels haben kein `timemodified` (bestätigt an LF7, #4). Offen: Zuverlässigkeit von `timemodified` bei Dateien.

## Moodle: Ordner, Seiten, Bücher (#7, Stand Dez. 2026)
- `folder`: Dateien kamen schon über `core_course_get_contents`; `mod_folder_get_folders_by_courses` wird nicht gebraucht.
- `page`: `mod_page_get_pages_by_courses` (neu in der Whitelist `MoodleFunction::Pages`, nur lesend), `pages[].content` → Item `text`.
- `book`: Kapitel stehen in `core_course_get_contents` (`contents[]`: Inhaltsverzeichnis als JSON + je Kapitel `index.html`); jedes Kapitel wird mit Token (Host-Check) geladen und als `text` gespeichert. `mod_book_get_books_by_courses` liefert keine Kapitel und bleibt außen vor.
- **Ungeprüft an einer echten Instanz:** Die Feldnamen stammen aus dem Moodle-Quelltext (`mod/page/classes/external.php`, `mod/book/lib.php`), die Tests nutzen synthetische Antworten. Ein `learnbro moodle dump` an LF7 steht aus.

## Module (austauschbar)
Importer (`MaterialSource`) · Parser (+OCR) · Wissensbasis (Chunks, Embeddings) · LLM-Provider · Hardware-Check · Chat (RAG) · Generator (Lernzettel, Aufgaben, Prüfungen) · Active Recall (Scheduler) · Transport

## Karten (#25, Stand Dez. 2026)
- `learnbro card new FACH [--topic T | --item TITEL | --sheet NR] [-n 10] [--no-critic]`, `learnbro card list FACH [--out DATEI]`. Code: `learnbro-core/src/cards/`.
- Ablauf wie bei Lernzetteln: Entwurf → Prüfung per Code → Kritik → Überarbeitung. Karte = eine Frage vorn, kurze Antwort hinten (≤ 400 Zeichen, höchstens ein „?“). Ohne gültige Quelle wird nichts gespeichert.
- Aus einem Lernzettel (`--sheet`): dessen zitierte Chunks sind die Quellen, der Lernzettel-Text dient nur als Hinweis, was wichtig ist.
- Duplikate: gleiche Frage nach Normalisierung oder Wortmengen-Ähnlichkeit ≥ 0,8, gegen vorhandene Karten und im selben Entwurf. Die Quelle (Datei, Seite) steht in der Anzeige unter der Rückseite.
- KI-Wahl wie bei Aufgaben (`ai use X --for task`, `--ai`).

## Leitprinzipien Datenmodell
1. Rohmaterial (Items, Chunks) und Abgeleitetes (Embeddings, Fragen, Karten, Lernzettel) trennen. Abgeleitetes ist neu erzeugbar.
2. Herkunft überall: jede Frage, Karte und jeder Lernzettel-Abschnitt hat mindestens einen Quell-Chunk.
3. Änderungen erkennen: Content-Hash und `remoteModified` je Item.
4. Austauschformat versioniert (`format` + `version`), unbekannte Versionen ablehnen.
5. Keine Geheimnisse in DB oder Lernpaket.

## „Fehlerhaft“-Meldungen (#24, Stand Dez. 2026)
- `learnbro flag question FACH BLATT AUFGABE --reason …`, `flag card FACH NR …`, `flag section FACH LERNZETTEL ABSCHNITT …`, `flag clear …`, `flag list FACH`, `flag stats`. Code: `db/flags.rs`, Migration 0007.
- Eine Meldung setzt den Status auf `flagged` (Karten und Abschnitte haben jetzt wie Aufgaben ein Statusfeld) und speichert Grund und Zeitpunkt in `flags`. Gemeldete Karten kommen nicht ins Lernpaket und nicht in die Abfrage (`due_card_ids` des Planers prüft `status = 'ok'`). Nichts wird gelöscht; Zurücknehmen geht.
- `flag stats`: gemeldet/erzeugt je Modell. Karten haben seit #142 ein Modellfeld (ältere laufen unter „unbekannt“), Abschnitte zählen für das Modell ihres Lernzettels.
- Offen: Neu erzeugen mit besserem Modell; gemeldete Lernzettel-Abschnitte werden in der Anzeige noch nicht markiert.

## Entitäten
| Entität | Wichtige Felder |
|---|---|
| Source | id, type (`moodle`/`upload`/`share`), baseUrl |
| Subject | id, name, sourceRefs |
| Item | id, subjectId, sourceId, kind (`file`/`assignment`/`link`/`text`/`exam`), title, section, mime, contentHash, remoteModified, status (`new`/`parsed`/`skipped`/`error`), skipReason |
| Chunk | id, itemId, ordinal, text, pageFrom, pageTo |
| Embedding | chunkId, modelId, dim, vector |
| Question | id, subjectId, type (`mc`/`free`/`calc`/`case`), prompt, solution, points, sourceChunkIds (≥1), origin, status (`ok`/`flagged`/`rejected`), generatorModel |
| Exam | id, subjectIds, derivedFromItemId, questionIds, timeLimit |
| Card | id, subjectId, front, back, sourceChunkIds (≥1) |
| ReviewState | cardId, due, algoState, lastReview |
| ReviewLog | cardId, timestamp, rating, answerText |
| StudySheet (Lernzettel) | id, subjectId, title, sections[] (je Abschnitt: text, sourceChunkIds), generatorModel, createdAt |

## Lernzettel exportieren (#20, Stand Dez. 2026)
- Markdown: `learnbro sheet show FACH [NR] --out DATEI` (Quellen als Fußnoten). Druckansicht: `--format html` – eine Datei, A4, Quellen als Fußnoten am Ende; im Browser drucken und „Als PDF speichern“. Kein PDF-Crate nötig. Code: `sheet/html.rs`; Inhalte werden maskiert.
- Fürs Handy: Lernzettel stehen schon im Lernpaket (`package export`, #29).

## Importer-Regeln
- Datei-Whitelist (pdf, docx, pptx, txt, md, odt) und Größenlimit (50 MB). Alles andere → `skipped` mit Grund. Beim Import eigener Dateien kommen Fotos und Scans (png, jpg, jpeg, tif, tiff, bmp) dazu: Text per OCR (Tesseract, `parse/image.rs`, #122); ohne installiertes Tesseract gibt es einen klaren Fehler. Aus dem Material entstehen Karten (`card new --item`) und Multiple Choice (`task new --item --type mc`), die Vorschau mit Abwählen gibt es in der App.
- `assign` → `assignment` (Text über `mod_assign_get_assignments`), `url` → `link`, `label` → `text` (`description`), Foren vorerst überspringen.
- Hochgeladene IHK-Prüfung → `exam` (bei Scan zuerst OCR).

## Auto-Sync (#10, Stand Dez. 2026)
- `learnbro sync [FACH]` listet jeden verknüpften Moodle-Kurs einmal (kein Download, nichts wird geändert) und meldet z.B. „LF7: 3 Dateien neu: …“. `--apply` importiert danach; geänderte Dateien markieren abgeleitete Inhalte dabei als `stale` (bestehendes Verhalten des Imports).
- Vergleich (`import/sync.rs`): Datei über `timemodified` (fehlt es, gilt sie als unverändert; der Hash wird erst beim Import verglichen), Text über Hash des HTML, Link über Adresse und Titel. Was der Import ohnehin überspringt (Typ, Größe), wird getrennt gezählt.
- Höflich: Kurse nacheinander, der Client wartet zwischen Anfragen (500 ms); keine parallelen Anfragen.
- „Periodisch“ bewusst nicht im Programm: selten per Hand oder per Cron/systemd-Timer, z.B. `learnbro sync` einmal täglich. Ein Dienst in der App (#35) kann denselben Aufruf nutzen. Neu erzeugen veralteter Inhalte nach `--apply` ist noch ein eigener Schritt.

## Import und Parser (Stand Dez. 2026)
- `learnbro import moodle <kurs>`: Dateien aus `resource`/`folder`, Aufgabentexte aus `assign`, Links aus `url` (Item `link` mit `items.url`, Feld `contents[].fileurl` bei `type = "url"`, siehe [`url_export_contents`](https://github.com/moodle/moodle/blob/main/mod/url/lib.php)). Labels (`label`) als Item `text` aus `modules[].description` (HTML, an LF7 bestätigt; leere Labels wie Trennlinien werden ausgelassen). Andere Modularten nur im Bericht als „ignoriert“.
- `learnbro import file <pfad> --subject <fach> [--kind file|exam]`: Datei oder Ordner (rekursiv, ohne versteckte Dateien und Symlinks). Quelle `src_upload_local`, Kennung = absoluter Pfad.
- Geänderte Datei: alte Chunks ohne Abgeleitetes werden gelöscht, zitierte Chunks bleiben als `superseded` erhalten und das Abgeleitete (Fragen, Karten, Lernzettel) wird `stale` (Migration 0002).
- Unverändert = gleiches `timemodified` und Datei liegt lokal → kein Download. Sonst Download und SHA-256-Vergleich. Ablage `files/<fach-id>/<sha256>.<endung>`.
- Parser (vorläufig, bis #11 entschieden ist): PDF über `pdf-extract` 0.12 (seitenweise, Paniken werden abgefangen), DOCX über `zip` + `quick-xml` (`word/document.xml`), TXT/MD direkt. PPTX/ODT: nur Download, Status `new`.
- Chunking (#12, `parse/chunk.rs`): Überschriften (`# Titel`, `1.2 Titel`, GROSSBUCHSTABEN) beginnen einen neuen Chunk, sobald der laufende mindestens 200 Zeichen hat. Ziel 1200, max. 2000 Zeichen; geteilte Abschnitte wiederholen die Überschrift. Layout-Zeilenumbrüche im Absatz werden zu Fließtext zusammengefügt (Listen und Überschriften bleiben Zeilen). `pageFrom`/`pageTo` pro Chunk. Ausgefiltert: Inhaltsverzeichnis-Seiten, Deckblatt (Seite 1 ab 3 Seiten, unter 200 Zeichen, kein Satz), zu kurzer Rest am Ende (wird angehängt). Kurzer Text ohne Seitenzahl (Label, Aufgabe) bleibt. 2000 Zeichen ≈ 500–700 Token; Qwen3-Embedding hat laut [Ollama](https://ollama.com/library/qwen3-embedding) 32K–40K Token Kontext, bei Modellen mit kleinerem Fenster Konstanten prüfen (offen: EmbeddingGemma-Fenster nicht geprüft). Bestehende Items werden erst bei geänderter Datei neu zerlegt, sonst `learnbro import ... --force` nötig.
- PDF ohne Text (Scan) → Status `error` „kein Text gefunden“.

## KI-Anbindung (Stand Dez. 2026)
- Trait `LlmProvider` (`chat`, `chat_json` mit JSON Schema), Streaming über `chat_stream` (Fach-Chat).
- Ollama: `POST /api/chat` (`stream: false`, `format` = Schema), `GET /api/tags` ([API-Doku](https://github.com/ollama/ollama/blob/main/docs/api.md)). Nicht-lokale Ollama-Adressen gelten als Cloud.
- Claude: `POST /v1/messages`, `anthropic-version: 2026-10-21`, `output_config.format`/`effort` (Standard `claude-opus-5-5`, effort `high`), bei Ablehnung serverseitiger Fallback (`fallbacks: "default"`). Key nur im Schlüsselbund (`anthropic:api-key`).
- OpenAI-kompatibel (#46, `llm/openai.rs`): `POST {basis}/chat/completions` (Basis = API-Wurzel inkl. `/v1`, weil OpenRouter/Mistral/Groq andere Pfade haben), `response_format: json_schema` mit `strict: true` ([Doku](https://developers.openai.com/api/docs/guides/structured-outputs?api-mode=chat)), Ausweich `json_object` (`--json-object`). `message.refusal` → Fehler, `finish_reason: length` → `truncated`. `GET {basis}/models`. Loopback = lokal, sonst Cloud; Key nur im Schlüsselbund (`openai:api-key`, ein Key für den gewählten Anbieter), nie in Fehlermeldungen, keine Redirects. OmniRoute (`--preset omniroute`, `http://localhost:20128/v1`, Quelle: [README](https://github.com/diegosouzapw/OmniRoute)): Gateway auf dem eigenen Rechner mit eigenem Key; `openai.gateway = true` macht es zu Cloud (Key Pflicht, Cloud-Erlaubnis pro Fach), obwohl die Adresse Loopback ist. Ungeprüft gegen eine laufende Instanz: Modellname `auto` und `json_schema`-Unterstützung der weitergeleiteten Anbieter (sonst `--json-object`). Offen: welche Anbieter `strict` wirklich einhalten (nur OpenAI geprüft), Responses-API statt Chat Completions.
- Verbrauch (#48): `ChatResponse.usage` aus den API-Antworten (Ollama `prompt_eval_count`/`eval_count`, Claude `usage.input/output_tokens`, OpenAI `usage.prompt/completion_tokens`, Claude Code `usage` – Feldnamen dort angenommen, nicht gegen echte Ausgabe geprüft). `llm/usage.rs`: `Metered` umhüllt den Anbieter und sammelt in einem `UsageLog`, der Befehl schreibt es mit `flush` in Tabelle `ai_usage` (Migration 0006: Zeit, Anbieter, Modell, Zweck, Tokens, cloud; keine Inhalte). Kosten erst bei der Anzeige aus `ai.json` → `prices` (vom Nutzer gepflegt, keine eingebauten Preise), lokal immer 0. Offen: Monatsgrenze/Warnung.
- Einstellungen in `ai.json` im Datenordner (ohne Key). Cloud-KI pro Fach: Spalte `subjects.cloud_ai` (Migration 0003, Standard aus), geprüft von `llm::ensure_allowed`.

## Schwachstellen-Analyse (#27, Stand Dez. 2026)
- `learnbro weak FACH`: wertet das ReviewLog je Material-Eintrag aus (über die Quell-Chunks der Karten) und zeigt „Das solltest du vor der Prüfung nochmal machen“ mit fertigen Befehlen für Lernzettel (`sheet new --item`) und Aufgaben (`task new --item`). Code: `weakness/`, `db/weakness.rs`.
- Regel (Annahme): schwach ab 5 Antworten und mindestens 40 % verfehlt (Qualität < 3); weniger Antworten ergeben keine Aussage. Sortiert nach Fehlerquote.
- Nicht enthalten: das automatische Nachgenerieren (die Befehle werden vorgeschlagen, nicht ausgeführt). Braucht Karten (#25) und den Planer (#26) für Daten.

## Fach-Chat (Stand Dez. 2026)
- Trait `Embedder`, Implementierung über Ollama `POST /api/embed`. Modell frei wählbar (`ai.json` → `ollama.embed_model`), Vorschlag `qwen3-embedding`; Vergleich an deutschem Material offen (#16).
- Vektoren in sqlite-vec: je Modell ein Raum (`embedding_spaces`, Migration 0004) und eine Tabelle `vec_chunks_<id>` mit `subject_id` als Partitionsschlüssel, Kosinus-Abstand, `+chunk_id` als Hilfsspalte. KNN-Abfrage als `MATERIALIZED`-CTE, weil vec0 keine weiteren Bedingungen auf Hilfsspalten erlaubt.
- `learnbro index FACH`: nur fehlende Vektoren, entfernt Vektoren zu ersetzten/gelöschten Chunks; `--rebuild` rechnet alles neu.
- `learnbro chat FACH [FRAGE]`: top-k Chunks (Standard 6) als nummerierte Quellen in die Systemanweisung, Antwort nur aus den Quellen mit `[n]`; zitierte Nummern werden geprüft und als Quellenliste (Datei, Seite) ausgegeben. Antwort wird gestreamt (Ollama NDJSON). Verlauf: letzte 3 Fragen/Antworten.
- Belege streng: Eine Nummer nur für Aussagen, die so in der Quelle stehen. Nennt das Material einen Begriff nur, sagt die Antwort das; eigenes Modellwissen darf nur in einem Absatz „Ergänzung (nicht aus dem Material):“ ohne Nummern stehen, Nummern darin zählen nicht als Beleg.

## Lernzettel (Stand Dez. 2026)
- Vorlage und Recherche: [LERNZETTEL.md](LERNZETTEL.md) (Überblick, Kernbegriffe, Zusammenhänge, Prüfungsfallen, Merksätze, Selbsttest).
- `sheet::generate`: Quellen wählen (Thema per Suche mit k=12, ein Eintrag oder das ganze Fach bis 24 000 Zeichen) → Entwurf per `chat_json` → Kritik (`ok`, `problems`) → bei Problemen Überarbeitung.
- Grounding: Quellennummern werden auf Chunk-IDs abgebildet; Abschnitte ohne gültige Quelle werden verworfen und angezeigt. Bleibt nichts übrig, wird nichts gespeichert.
- Speicherung in `study_sheets` (vorhandenes Schema, keine Migration). Export als Markdown mit Fußnoten (Datei, Seite). Wird Material ersetzt, wird der Lernzettel `stale` und `sheet list` zeigt „veraltet“.

## Übungsaufgaben (Stand Dez. 2026, #22)
- `exercise::generate`: gleiche Quellenwahl wie beim Lernzettel → Entwurf per `chat_json` (Schema `tasks_schema`, alle Felder Pflicht) → **Prüfung per Code** → Kritik durch das Modell (abschaltbar) → bei Problemen aus beiden *eine* Überarbeitung → erneute Prüfung per Code → speichern.
- Typen `mc`, `free`, `calc`, `case`; Anzahl 1–15 (Standard 5); Schwierigkeit leicht/mittel/schwer (wiedergeben / anwenden / analysieren und beurteilen).
- Prüfung per Code: gültige Quellennummer, Text und Lösung vorhanden, erlaubter Typ; MC mit 3–5 verschiedenen Antworten und genau einer richtigen; Rechenaufgaben liefern `calc_expression` (nur Zahlen, `+ - * / ^ ( )`), die `exercise::calc` ausrechnet und mit `calc_result` vergleicht (Toleranz 0,01 oder 0,1 %).
- Nach der Überarbeitung: Aufgaben ohne Quelle, mit falschem Typ oder kaputtem MC werden verworfen; Rechenaufgaben mit falschem Ergebnis bleiben als `flagged` mit Hinweis (`check_note`) sichtbar. MC-Antworten werden gemischt.
- Speicherung: Aufgaben in `questions` (Migration 0005: `difficulty`, `choices` als JSON, `check_note`), zusammengefasst als Übungsblatt in `exams`/`exam_questions` (eine Transaktion). Später nutzt der Prüfungs-Generator dieselben Tabellen.
- `learnbro task new|list|show`, Markdown-Ausgabe ohne Lösungen, mit `--solutions` Lösungsteil samt Quellen.

## Qualität generierter Inhalte
- Grounding (RAG), jede Aufgabe an Quell-Chunks gebunden.
- Generieren → Kritik → Überarbeiten (https://arxiv.org/abs/2508.08314v1). Kleine Modelle machen mehr Fehler (https://arxiv.org/pdf/2506.12066).
- Rechenaufgaben per Code prüfen, zu kurze Chunks ausfiltern, Knopf „Frage fehlerhaft“.

## Lernpaket (PC → Handy)
Datei per `adb push`. Manifest `{"format":"learnbro.package","version":1,...}`. Inhalt v1: Fächer, Questions, Exams, Cards, StudySheets und die Texte der zitierten Chunks. Keine Embeddings, keine Zugangsdaten. Die Android-App validiert streng (wie ThorBroAndroid).

## Recherche-Kandidaten (nicht entschieden)
- Embeddings: EmbeddingGemma (https://ai.google.dev/gemma/docs/embeddinggemma), Deutsch-Qualität testen.
- Vektor-DB: sqlite-vec (https://github.com/asg017/sqlite-vec).
- OCR Android: ML Kit Text Recognition. Desktop-OCR offen.
- Browser-Agent als Fallback für Plattformen ohne API: browser-use (https://github.com/browser-use/browser-use).

## Lernpaket `learnbro.package` v1 (#29, Stand Dez. 2026)
- Eine JSON-Datei, erzeugt mit `learnbro package export FACH… [--out DATEI]`, geprüft mit `learnbro package check DATEI`. Schema: [`docs/learnbro-package.schema.json`](learnbro-package.schema.json) (JSON Schema 2020-12), Code: `learnbro-core/src/package/`.
- Manifest: `format: "learnbro.package"`, `version: 1`, `createdAt`. Unbekannte Version, unbekanntes Format und unbekannte Felder werden abgelehnt (`deny_unknown_fields`).
- Inhalt: `subjects`, `chunks` (nur zitierte Texte, mit `itemTitle` und Seiten), `questions` (inkl. `choices`, `checkNote`, `stale`), `exams` (Aufgaben-IDs in Reihenfolge), `cards`, `studySheets`. Jede Aufgabe, Karte und jeder Lernzettel-Abschnitt hat `sourceChunkIds` (≥ 1), die auf einen Chunk im Paket zeigen; ein nicht zitierter Chunk macht das Paket ungültig.
- Nicht enthalten: Embeddings, Zugangsdaten, Quell-Adressen (`baseUrl`, Item-`url`), Dateipfade, Hashes, Modellnamen, abgelehnte Aufgaben, Lernfortschritt (ReviewState/ReviewLog bleiben auf dem Gerät). Ein Test legt Embeddings, Token-URL und Basis-URL an und prüft, dass nichts davon im Paket steht.
- Übungsblätter kommen nur ins Paket, wenn alle ihre Fächer und Aufgaben darin sind.
- Nicht im Schema ausdrückbare Regeln (eindeutige IDs, Verweise) prüft `package::parse`; die Android-App (#32) muss sie ebenfalls prüfen.
## Transport PC → Handy (#30, Stand Dez. 2026)
- Trait `Transport` (`transport/mod.rs`): `devices`, `push` (gibt den Pfad auf dem Gerät zurück), `notify`, `send` = genau ein Gerät erkennen, pushen, App informieren. Erste Implementierung `AdbTransport` (USB). WLAN/Tailscale später als weitere Implementierung.
- CLI: `learnbro devices`, `learnbro send DATEI [--adb PFAD]`.
- Annahmen (bis LearnBroAndroid #31 sie festlegt): Zielordner `/sdcard/Android/data/app.learnbro/files/import/`, App-Paket `app.learnbro`, Benachrichtigung per `am broadcast -p app.learnbro -a app.learnbro.IMPORT_PACKAGE --es path <Pfad>`. Nicht an einem echten Gerät getestet, nur mit einem falschen `adb` im Test. Ab Android 11 ist der Zugriff auf `Android/data` eingeschränkt; ob `adb push` dort ankommt, ist am echten Gerät zu prüfen.
- Dateinamen sind auf `A–Z a–z 0–9 . _ -` beschränkt, weil sie in einem Shell-Befehl auf dem Handy landen.

## Wiederholungsplaner (#26, Stand Dez. 2026)
- Trait `Scheduler` (`scheduler/mod.rs`): `id`, `new_state`, `review`. Der Zustand liegt als JSON in `review_states.algo_state`, der Verfahrensname in `review_states.algo`. `Fsrs` (#28, `scheduler/fsrs.rs`) ist als zweite Implementierung vorhanden: FSRS 4.5 mit Standardgewichten, noch nicht auf eigene ReviewLog-Daten trainiert. Die Oberfläche nutzt weiterhin SM-2; ob und wie man umschaltet, ist offen.
- `Sm2` nach https://super-memory.com/english/ol/sm2.htm: Intervalle 1, 6, dann `Intervall × EF` (gerundet); EF startet bei 2,5, nie unter 1,3; bei Qualität < 3 Neubeginn mit 1 Tag und unverändertem EF.
- Bewertung `Rating` = Again/Hard/Good/Easy, gespeichert als SM-2-Qualität 1/3/4/5 im ReviewLog.
- `Db::review_card` speichert Zustand und ReviewLog in einer Transaktion, `Db::due_card_ids` liefert fällige Karten (neue gelten als fällig, veraltete nicht). Wechselt der Algorithmus, startet die Karte neu.
- Karten gibt es seit #25 (`card new|list`). Eine eigene CLI-Sitzung `learnbro review` gibt es noch nicht; gelernt wird in der Oberfläche (Lernen, #72).

## Oberflächen-Kern: Kennzahlen und Lernsitzung (#71, #72, #78, Stand Dez. 2026)
`Db::subject_overviews` liefert je Fach Material, Textstücke, lernbare und fällige Karten, Lernzettel. `Db::study_streak` zählt heute gelernte Karten und die Serie aufeinanderfolgender Lerntage (Tage nach Ortszeit über `tz_offset_secs`, nichts Neues gespeichert, alles aus dem ReviewLog). `study::queue/answer/report_card` bündeln Fällige Karten mit Quellenangabe („Datei, S. 3“), Bewertung 1–4 (SM-2) und „Fehlerhaft“. Die App ruft nur diese Funktionen auf.

## Import-Trockenlauf (#77, Stand Dez. 2026)
`import::preview` listet eine Quelle und trennt „würde importiert“ von „übersprungen“ (Dateityp, Größe) samt Grund, ohne Download und ohne Datenbank. CLI: `learnbro import file <pfad> --subject X --dry-run`. Ordner werden schon rekursiv gelesen (versteckte Dateien und Symlinks ausgenommen). Die GUI nutzt dieselbe Vorschau vor dem Import.

## Oberfläche (Tauri, Stand Dez. 2026)
Aufbau: `app/ui/` (reines HTML/CSS/JS ohne Build, CSP `script-src 'self'`), je Menüpunkt eine Datei in `app/ui/views/`. Das Frontend ruft nur Tauri-Befehle aus `app/src-tauri/src/lib.rs`; diese rufen nur `learnbro-core` auf. Texte aus der Datenbank werden nie als HTML eingefügt, Ausnahme Lernzettel (`md_to_html` maskiert im Core). Dateidialoge laufen über `tauri-plugin-dialog` nur aus Rust (`pick_path`, `sheet_export`), das Fenster bekommt keine Plugin-Rechte. Ohne App prüfbar mit `app/ui-tests/` (Mock-Daten, Screenshots, Klickabläufe in Chromium). Menü: Heute (#71), Lernen (#72), Material (#73), Lernzettel (#74), Fragen (#75), Einstellungen (#76).

Erzeugen (#84): `assistant::make_cards` und `make_sheet` (Fach, Material oder Thema; Entwurf → Kritik → Überarbeiten; Schritte kommen als Tauri-Ereignis `gen-step` in die Anzeige). Moodle (#85): `moodle::session` (Anmeldung, Kurse, Import). Das Passwort kommt als `Secret` in den Core, wird nie gespeichert oder geloggt; im Schlüsselbund liegt nur der Token, das Feld in der Oberfläche wird nach jedem Versuch geleert.

Material-Übersicht und Abgleich: `Db::material_rows/material_preview` zeigen je Fach, was gelesen wurde (Status, Grund, Textstücke, Textanfang zum Prüfen der Qualität). `moodle::session::check_subject_updates` vergleicht nur die Auflistung (kein Download), `update_subject` übernimmt Neues. Startseite: `weak_topics` aus der Schwachstellen-Analyse (#27) mit „Lernzettel dazu“ (Cheat-Sheet zum betroffenen Material).

Prüfung üben (#87): `examgen::session` liefert Aufgaben ohne Lösung (`load`), danach je Aufgabe Lösung, Quelle und bei Multiple Choice die Punkte (`solution`), am Ende Prozent und Note (`result`, üblicher IHK-Schlüssel, eine Annahme). Freitext bewertet man selbst (falsch, teilweise, richtig). Zeitlimit wie in der Vorlage, nach Ablauf endet die Prüfung. Das Ergebnis wird auf Wunsch gespeichert (#132, siehe unten). Das Erzeugen von Übungsblättern und Prüfungen aus der Vorlage (`exam new`, `task new`) bleibt vorerst im Terminal.

KI einrichten in der Oberfläche: `ai_setup` (Ollama: Hardware, Modelle, empfohlenes Modell, Download mit Fortschritt als Ereignis `pull-progress`, Chat- und Suchmodell wählen; Claude: Key bei Anthropic prüfen, dann nur in den Schlüsselbund). Modellnamen für den Download werden auf erlaubte Zeichen geprüft. Claude Code (Abo, #101) und OpenAI-kompatible Anbieter (#102) lassen sich ebenfalls dort einrichten.

Weitere Oberfläche (Stand Dez. 2026): Gemeinsame Fortschrittsanzeige für lange Aktionen (#99, `progress.js`), Anzeige der aktiven KI und des Modells samt Cloud-Freigabe (#100, `ai-info.js`), Vorab-Schätzung vor dem Erzeugen (#107, `estimate.js`), Karten mit Anzahl, Schwierigkeit, Kartentyp und mehreren Materialien (#98), Ergebnisansicht mit Verwerfen und Rückgängig (#106, `ergebnis.js`), Einstellungen in Tabs mit Anbieter-Vergleich, Verbrauch und Konten (#103), Einleitungen und Tooltips auf allen Seiten (#104) sowie Ersteinrichtung mit Startliste, Rundgang und Hilfeseite (#105, `tour.js`, `views/hilfe.js`). Je Funktion gibt es einen Ablauf in `app/ui-tests/`.

## OCR und Android (Stand Dez. 2026)
- OCR (#13): `parse/ocr.rs`, Trait `Ocr`, erste Umsetzung `TesseractCli` (externes Programm). Begründung in `docs/RECHERCHE-OCR.md`.
- Android (#31–#33): Der Ordner `android/` liegt bewusst in diesem Repo (Entscheidung von Alek, 2026-12-11), nicht in einem eigenen Repo LearnBroAndroid. Stand: Gerüst; Import und Lernansicht sind noch nicht am echten Gerät geprüft.

Oberfläche: Design-System (Issue #125). `app/ui/style.css` ist nur der Einstieg und lädt per `@import` (ohne Build) `css/tokens.css` (Farben hell/dunkel, Abstandsskala `--space-N`, Radien, Schatten, Schriftgrößen `--fs-*`, Zeiten `--dur-*`), `base.css`, `layout.css`, `components.css`, `views.css`. In Regeln stehen keine festen Farben mehr (der Test `styleguide.mjs` prüft das). Bausteine in `components/ui.js` (button, card, chip, notice, emptyState, skeleton, dialog, bar), Icons als lokale SVGs in `icons.js` (`icon(name)`), Menü ohne Emoji. Lade-, Leer- und Fehlerzustände: `skeleton()`, `emptyState()`, `notice("error", …)`/`errorBox`. `prefers-reduced-motion` schaltet Animationen ab. Die Seite `#styleguide` (nicht im Menü) zeigt alle Bausteine und dient als Grundlage für Screenshot-Tests.
Arbeiten (Issue #127): Tabelle `assessments` (Migration 0009: Fach, Titel, Art, optionales Datum `JJJJ-MM-TT`, Themenliste als JSON, Hinweise, Status entwurf/geplant/geschrieben) als Nutzereingabe, nicht neu erzeugbar. Core `assessment.rs` (Eingabeprüfung, `parse_date`, `days_until`) und `db/assessments.rs`; Tauri `assessment_list|create|update|delete`, CLI `learnbro arbeit new|list|show`. Die Ansicht „Arbeiten“ zeigt Karten nach Datum mit Countdown und Fach-Filter, „Prüfung üben“ heißt im Menü „Üben“. Lernplan und KI-Vorschläge (spätere Issues) hängen nur per `assessment_id` an und bleiben getrennt. Ins Lernpaket (Handy) reisen Arbeiten bisher nicht mit; das ist offen, bis der Lernplan existiert.

Lernstatistik (Issue #144): Migration 0010 `study_sessions` (Fach, Start, aktive Lernzeit, Karten; Dauer je Sitzung auf 4 h gekappt), `Db::record_study_session` und `Db::learning_stats` (30 Tage Karten und Lernzeit je Ortstag, Serie, fällige und gelernte Karten). Die Oberfläche misst die aktive Zeit (Pausen über zwei Minuten zählen nicht) und speichert sie am Ende bzw. beim Verlassen der Sitzung. Karte „Deine Woche“ auf „Heute“ mit Wochenbalken, Werten als Tabelle und dezenter Serie; die Serie lässt sich unter Einstellungen → Lernen ausblenden (`show_streak` in `app.json`). Alles bleibt lokal und steht nicht im Lernpaket.

Prüfungsergebnisse (Issue #132): Migration 0008 (`exam_attempts`, `exam_attempt_answers`), `examgen::session::save_result` (Höchstpunkte aus der DB, Punkte begrenzt), Verlauf je Fach (`exam_history`), „Falsche Aufgaben zu Karten“ (`cards_from_questions`, nur mit Quelle), „Fehlerhaft“ für Aufgaben (`exam_flag`). Antworten unter 50 % der Punkte zählen in `weak` wie verfehlte Karten (`review_stats_by_item`). In der Prüfung: Pause (Zeit steht), Abbrechen mit Bestätigung, Aufgabenübersicht, Markieren, Zeitwarnung bei 5 und 1 Minute. Das Erzeugen (`task new`, `exam new`) bleibt vorerst im Terminal.

Fachzentrierte Navigation (Issue #131): Menü = Heute, Fächer (mit Fachliste), „Alle Fächer“ (einklappbar: Lernen, Material, Lernzettel, Prüfung üben, Fragen), Hilfe, Einstellungen. Routen `#fach/<id>/<tab>` (Tabs Übersicht, Material, Lernzettel, Karten, Fragen, Üben), Zurück-Taste und Direktlinks funktionieren. `views/fach.js` bettet die bestehenden Ansichten ein; `nav.subject` gibt das Fach vor, `fixSubject` (dom.js) blendet deren Fach-Auswahl aus. `views/faecher.js`: anlegen, umbenennen, löschen (`subject_create|rename|delete`, Core `rename_subject`, `delete_subject`; Löschen nur bei leeren Fächern).

Lernsitzung (Issue #133): `study_answer` liefert den Zustand vor der Bewertung, `study_undo` nimmt die letzte Bewertung zurück (ReviewLog-Eintrag gelöscht, Zustand wiederhergestellt, `Db::undo_review`). `card_edit` korrigiert Vorder-/Rückseite (Quellen bleiben). Sitzungsziel 10/20/alle, Eingabe-Modus (Antwort tippen, Vergleich im Code), Tastaturhilfe (`?`), Zähler „Heute gelernt“ im Menü.

Einheitliche Auswahlliste und Formularelemente (Issue #124): `app/ui/components/select.js` erweitert jedes `<select>` automatisch (`enhanceAll`, einmal in `app.js`). Das echte Element bleibt unsichtbar als Quelle der Wahrheit (gleiche API: `value`, `change`, `selectedOptions`), sichtbar sind Auslöser und Liste nach WAI-ARIA (Select-Only-Combobox: Pfeile, Tippen, Home/End, Esc, Fokus zurück). Optionen mit `data-sub` (Untertitel) und `data-icon`, Suche ab 8 Einträgen, `multiple` als Mehrfachauswahl, Liste klappt nach oben, wenn unten kein Platz ist. Eingabefelder, Zahlenfelder, Checkboxen, Radios und Schalter (`input[role=switch]`) teilen ein Styling in `style.css`.

## Bedienung: Responsive, Hell/Dunkel, Tastatur (#136)
- Dunkel folgt der Systemeinstellung; der Schalter im Menü wechselt Auto → Hell → Dunkel (`localStorage` `learnbro.theme`, Attribut `data-theme` an `<html>`).
- Unter 760 px klappt das Menü ein (Schalter „Menü“); Tabellen scrollen intern, die Seite nie waagerecht.
- Befehlspalette mit Strg/Cmd+K (`app/ui/palette.js`): Seiten, Aktionen und „Lernen/Lernzettel: <Fach>“.
- `ui-tests/bedienung.mjs` prüft Kontrast (WCAG AA, aus `style.css` gelesen), Screenshots aller Hauptseiten (hell/dunkel, 1000/360 px, ohne Überlauf), Skip-Link, Fokus und Palette.

Einstellungen neu gegliedert (Issue #134): Tabs KI, Konten, Lernen, Datenschutz, Verbrauch & Kosten, Über. KI-Einrichtung als Assistent (Auswahl, Neu prüfen, KI testen), Anbieterkarten mit Zustand (bereit, nicht eingerichtet, Fehler), Cloud-Erlaubnis als Tabelle mit Schaltern, Token-Balken je Anbieter und optionale Kosten-Warnschwelle (nur lokal im Browserspeicher), Markierung ungespeicherter Änderungen beim Tagesziel.

KI-Wahl (Issue #126): `app/ui/ki-wahl.js` (Segment Standard | Lokal | Claude | Andere, Hinweis zu Datenschutz und Cloud-Erlaubnis über `aiLine`, „Als Standard für diese Aktion speichern“ über `ai_set_task`, letzte Wahl je Aktion im `localStorage`). Eingebaut im Fach-Chat (`chat_ask` hat jetzt `ai`, Core `assistant::ask_subject(…, ai)`), bei Karten und Lernzetteln (ersetzt „Erweitert: andere KI“). Der KI-Chip im Menü ist ein Schnellumschalter für die Standard-KI.

Lernsitzung verlassen (Bug #123): „Beenden“-Knopf und Esc (mit Rückfrage, wenn schon Karten bewertet sind), kein automatisches Springen in die Sitzung mehr (Start über „Weiter lernen“ auf „Heute“ oder die Fachkarte), Klick auf den aktiven Menüpunkt setzt die Ansicht zurück, Ansichten können `export const leave` anbieten, das `app.js` beim Wechsel aufruft (Tastenkürzel und Uhr der Prüfung werden aufgeräumt), „Prüfung abbrechen“ mit Rückfrage.

Aus der Arbeit erzeugen und Lernplan (Issue #130): Migration 0012 ergänzt `assessments` um `done_topics` (abgehakte Themen), `grade` und `result_notes` (Eingaben nach der Arbeit; Status wird „geschrieben“). `plan.rs` berechnet den Lernplan bis zum Datum, abgeleitet und bei jedem Aufruf neu ab heute mit den offenen Themen (nichts wird gespeichert, ausgefallene Tage verteilen den Rest von selbst neu). Regel (Annahme): rund 70 % der Lerntage „Lernen“, die letzten Tage „Wiederholen“, schwache Themen zuerst; Gewicht = höchste Fehlerquote eines Materials (`weakness`), dessen Titel das Thema enthält; mehr als 3 Themen pro Tag gelten als knapp; der Tag der Arbeit ist kein Lerntag. Beschriftet als Schätzung. CLI `learnbro arbeit plan|done|result`, Tauri `assessment_plan|assessment_topic_done|assessment_result`. In „Arbeiten“: Themen abhaken, Lernplan, „Dazu erzeugen“ (Lernzettel/Karten mit vorbelegtem Thema, Übungen über „Üben“), Ergebnis eintragen. Noch offen: Vorbelegung aus der KI-Themensuche (#129).

KI-Themensuche (Issue #129): `studyplan.rs` findet zu den Themen einer Arbeit die besten Lernstellen (Muss/Sollte/Kann mit Begründung und Quelle) und meldet Lücken; Pipeline Entwurf → Prüfung → Kritik → Überarbeitung wie bei Lernzetteln, Prompt und Format in `docs/THEMENSUCHE.md`. Speicher: Migration 0013 (`topic_hits`, `topic_hit_sources`, `topic_gaps`), Abgeleitetes, pro Thema neu erzeugbar; jede Empfehlung hat mindestens einen Quell-Chunk und merkt sich die KI (`model`, Grundlage für #142). Cloud-Erlaubnis pro Fach gilt wie sonst (`Models::ensure_allowed`). CLI `learnbro arbeit search|spots`, Tauri `topic_search|topic_hits|topic_hit_done`. Offen: Kostenschätzung vorab (die KI-Zeile zeigt Datenschutz/Modell) und Abbrechen eines laufenden Laufs.

Fotos als Quelle einer Arbeit (Issue #143): `import/photo.rs` liest ein Foto per OCR (`recognize`, nur Text, nichts gespeichert; Endung und 50-MB-Limit mit verständlicher Meldung; Hinweis bei schlechter Erkennung) und legt den korrigierten Text mit `save` als normales Material des Fachs an (Chunks wie jeder Import, daher in Themensuche #129 und Chat). Zuordnung zur Arbeit über Migration 0014 (`assessment_items`); beim Löschen der Arbeit bleibt das Material. CLI `learnbro arbeit photo NR BILD [--dry-run]`, Tauri `photo_recognize|photo_save`, in „Arbeiten“ der Knopf „Foto hinzufügen“ mit Vorschau und Korrektur. Tesseract muss installiert sein (Kamera-Aufnahme folgt mit Android).

KI-Kennzeichnung (Issue #142): Migration 0015 ergänzt `cards.generator_model` (bestehende Karten bleiben „unbekannt“, Karten aus Prüfungsfragen erben das Modell der Frage). `llm::locality_of_label` leitet Lokal/Cloud aus dem gespeicherten Anzeigenamen ab (Ollama = lokal, Claude = Cloud, sonst keine Angabe, weil OpenAI-kompatible Adressen beides sein können). Die Oberfläche zeigt an Lernzetteln, Karten und Lernstellen ein Label „Lokal/Cloud · Modell“ (`aiTag`). „Mit anderer KI neu erzeugen“ bei Lernzetteln: `sheet::Scope::Chunks` nimmt die Quell-Chunks des alten Zettels, `assistant::regenerate_sheet` erzeugt einen neuen; der alte bleibt, bis er bewusst gelöscht wird (Abgeleitetes bleibt neu erzeugbar). Lernstellen (#129) lassen sich über die KI-Wahl am Knopf mit der anderen KI neu suchen. `flag stats` steht in Einstellungen → Verbrauch & Kosten („Fehlerhaft gemeldet je KI“). Offen: Neu erzeugen für Karten und Aufgaben (Scope der ursprünglichen Erzeugung ist nicht gespeichert).

Fortschritts-Ampel (Issue #141): `ampel.rs` bewertet pro Thema einer Arbeit, wie sicher man ist. Zuordnung Karte/Prüfungsfrage → Thema über die Quell-Chunks der Lernstellen aus der Themensuche (#129, `topic_hits`); gezählt werden Karten-Antworten (ReviewLog, Bewertung < 3 = verfehlt) und Prüfungsantworten (< 50 % der Punkte), veraltete und gemeldete Karten nicht. Schwellen (Annahme): weniger als 5 Antworten oder keine Lernstellen = grau („noch keine Daten“), Fehlerquote ab 40 % rot, ab 20 % gelb, sonst grün. Jede Ampel hat Symbol (✓ ▲ ✖ ○) und Text, nicht nur Farbe, und eine Erklärung per Klick; überall als „Schätzung“ beschriftet. CLI `learnbro arbeit ampel`, Tauri `assessment_lights`, in „Arbeiten“ pro Thema mit „Dazu üben“ (Karten mit vorbelegtem Thema). Anzeige auf „Heute“ folgt mit #135/#139.

Probearbeit aus den Themen einer Arbeit (Issue #140): `probe.rs` erzeugt über die vorhandene Pipeline `exercise::generate_from_sources` (Entwurf → Code-Prüfung → Kritik → Überarbeitung, Quellenpflicht, Rechenaufgaben werden nachgerechnet) ein Übungsblatt mit Zeitlimit. Quellen: die Lernstellen der Themensuche und das Foto-Material der Arbeit; ohne beides wird je Thema per Embeddings gesucht, sonst gibt es eine klare Fehlermeldung. Einstellbar: Anzahl (1–15), Aufgabenmix (Typen), Schwierigkeit, Zeit (1–600 Min. oder ohne), Gesamtpunkte als Richtwert im Auftrag an die KI. Die Probearbeit ist ein normales Übungsblatt (`exams`, Titel „Probearbeit: …“), die Zuordnung steht in Migration 0016 (`assessment_exams`). Durchspielen und Benoten wie in „Üben“ (IHK-Schlüssel, weiter ungeprüft); das Ergebnis fließt über die Quell-Chunks der Aufgaben in die Ampel (#141). CLI `learnbro arbeit probe`, Tauri `probe_make`, in „Arbeiten“: Dazu erzeugen → Probearbeit, Liste der Probearbeiten mit „Durchspielen“ (springt in „Üben“ und startet sie). Offen: Kostenschätzung vorab (die KI-Zeile zeigt Modell und Datenschutz), Punkte werden nur als Richtwert angefragt, nicht nachträglich skaliert.

Prüfungs-Countdown und anpassender Lernplan (Issue #139): Der Plan aus #130 wird bei jedem Aufruf ab heute mit den offenen Themen neu berechnet; ausgefallene Tage verteilen den Rest daher von selbst auf die verbleibenden Tage, ohne Meldung über Verpasstes. `plan::pace_note` liefert einen sachlichen Hinweis („Bis zur Arbeit bleiben n Lerntage für m offene Themen“, bei mehr als 3 Themen pro Tag zusätzlich „Pensum hoch“, ohne Lerntag „kein Lerntag mehr“). `assessment::next_upcoming` wählt die nächste noch nicht geschriebene Arbeit ab heute. „Heute“ zeigt sie mit Countdown, dem heutigen Teil des Plans und dem Hinweis (Tauri `assessment_next`). Tagesziel: `plan::goal_with_plan` addiert 5 Karten je Thema von heute (höchstens 500; ein Ziel von 0 bleibt 0); abschaltbar in Einstellungen → Lernen (`goal_from_plan` in `app.json`, Standard an). Der Countdown in der Arbeiten-Übersicht stammt aus #127.

Zweite Meinung von der anderen KI (Issue #137): Unter jeder Antwort im Fach-Chat steht „Zweite Meinung der anderen KI“. `assistant::second_opinion_partner` wählt über `opinion::partner_choice` den Gegenpart (zur lokalen KI ein eingerichteter Cloud-Anbieter, zur Cloud-KI Ollama). Dieselbe Frage mit demselben Verlauf geht an die andere KI (`chat_ask` mit `ai`, Cloud-Erlaubnis des Fachs gilt wie sonst), `opinion::compare` zerlegt beide Antworten in Sätze und markiert Sätze, die in der anderen Antwort kaum vorkommen (Wortüberlappung unter 60 %; Hervorhebung zusätzlich gepunktet unterstrichen, nicht nur Farbe). „Welche war besser?“ landet in `opinion_feedback` (Migration 0017, nur Modellnamen und Wahl, keine Texte); `opinion::recommendation` formuliert erst ab fünf Vergleichen lokal ↔ Cloud einen Satz und nennt ihn Erfahrung, nicht Tatsache. Lernzettel: `sheet::review` lässt die andere KI einen vorhandenen Lernzettel gegen seine Quell-Chunks prüfen (`assistant::critique_sheet`); es wird nichts verändert, Probleme werden nur gemeldet. Karten und Aufgaben haben (noch) keine Zweite Meinung.

Startseite „Heute“ (Issue #135): Die Hauptkarte „Nächster Schritt“ zeigt genau eine Empfehlung mit einem Knopf, in dieser Reihenfolge: Material fehlt → Karten fällig → KI nicht eingerichtet → Fach ohne Karten → nächste Arbeit → alles geschafft. Darunter steht der KI-Zustand in einer Zeile (bereit, lokal oder Cloud; sonst Grund und Link zu den Einstellungen). „Nächste Arbeiten“ zeigt die nächste Arbeit mit Countdown, heutigem Plan und Themen-Fortschritt, dazu bis zu zwei weitere (`assessment::upcoming`, Tauri `assessment_upcoming`). Die Schwachstellen-Liste hat zusätzlich „Dazu üben“ (öffnet Lernen im Fach). Die Wochenkarte nennt das Wochenziel (Tagesziel × 7) als Zahl, die Serie bleibt dezent und abschaltbar. Der Erststart heißt „Los geht’s“ und nutzt die bestehende Checkliste.

Arbeit anlegen als Assistent (Issue #128): `app/ui/arbeit-assistent.js` führt in drei Schritten durch Fach/Art/Titel/Datum, Themen und Hinweise („Was weißt du über die Arbeit?“) und eine Zusammenfassung; Bearbeiten nutzt denselben Assistenten mit „Speichern“ in jedem Schritt. Themen sind Tags (Enter, Komma oder Semikolon fügt hinzu, Einfügen mehrerer Zeilen teilt auf, Rücktaste entfernt das letzte, doppelte nur einmal). Vorschläge kommen aus dem Material des Fachs (`assessment::topic_suggestions`: Abschnittsnamen, dann Titel gelesener Materialien ohne Endung; allgemeine Abschnitte fallen weg) und werden per Klick übernommen. Der Entwurf einer neuen Arbeit liegt nur im Browser-Speicher dieses Rechners (`lb.arbeit.entwurf`), nicht in der Datenbank, und verschwindet beim Speichern. Das Datum in der Vergangenheit erzeugt nur einen Hinweis, der Titel ist Pflicht. Themenzettel als Text lassen sich einfügen; Foto/Datei liest man nach dem Speichern über „Foto hinzufügen“ (#143) ein.

Lernzettel im Stil der Claude-Artefakte (Issue #160): Die App-Ansicht (`lernzettel.js`, CSS „Issue 160“ in `views.css`) und die exportierte Webseite (`sheet/html.rs`) teilen sich dieselbe Gestaltung: Kopf mit Kennzeichnung, Titel, KI-Marke und Lesezeit (Wörter ÷ 200), „Auf einen Blick“ als anklickbares Inhaltsverzeichnis, jeder Abschnitt als nummerierte, auf- und zuklappbare Karte (App: `details`, Export: Karte mit Anker), **fett** als Markierung, Quellen als Chips bzw. Fußnoten. Einspaltig mit begrenzter Zeilenlänge, unter 560 px ohne seitliches Scrollen, Druckansicht (A4) bleibt. Der Stil gilt für alle Lernzettel, auch ältere, weil er nur die Darstellung betrifft; gespeichert wird weiter nur Markdown mit Quellen. Entscheidung: Der Stil gilt (noch) nicht für Karten und Übungen. Karten brauchen eine ruhige, kontrastarme Lernfläche ohne Zierde, Übungen und Probearbeiten folgen dem Ablauf der Aufgabe; sie teilen aber die Design-Tokens (Farben, Abstände, Chips). Interaktive Elemente über Auf-/Zuklappen und Inhaltsverzeichnis hinaus (z. B. Selbsttest im Lernzettel) sind nicht gebaut.

Fach-Chat und schlankes Menü (Mockups v2, Dez. 2026): Das Menü zeigt nur Heute, Arbeiten, Lernen (alle fälligen Karten), Fächer mit Fachliste, Hilfe und Einstellungen; die Gruppe „Alle Fächer“ entfällt. Material, Lernzettel, Üben und Chat gibt es je Fach als Tab, ansonsten über die Schnellsuche (Strg+K) und die Direktlinks (`#material` usw.). Ein Fach öffnet sich im Chat (`#fach/<id>/fragen`), rechts steht die Studio-Leiste (Arbeit, Lernzettel, Karten, Quellen). „Zweite Meinung“ heißt dort „Gegenprüfen mit der anderen KI“. Tab „Studio“ ist die bisherige Übersicht. Offen (folgt in eigenen PRs): Arbeit direkt aus dem Chat mit Gegenprüfung jeder Frage, Quiz, Modellliste aus OmniRoute.

Arbeit aus dem Fach und Gegenprüfung (Issue #175): `assistant::make_exam` erzeugt ein Übungsblatt aus Fach, Material oder Thema ohne eingetragene Arbeit (gleiche Pipeline wie `task new`, Quellenpflicht, Zeitlimit 1–600 Minuten). `crosscheck::crosscheck_exam` (`assistant::crosscheck_exam`, KI nach Einstellung „Kritiker“ oder die andere KI) lässt eine zweite KI jede Aufgabe selbst lösen. Sie sieht die Musterlösung dabei nicht: Multiple Choice wird im Code verglichen (gewählter Buchstabe gegen die richtige Antwort), bei Freitext und Rechnen vergleicht die zweite KI ihre Antwort danach mit der Musterlösung (match/differs/unclear). Es wird nichts verändert; „Als fehlerhaft melden“ nutzt das bestehende `flag`. Cloud-Erlaubnis des Fachs gilt wie sonst. Tauri `exam_make`, `exam_crosscheck` (Ereignis `crosscheck-progress`), Oberfläche in `arbeit-neu.js` (Tab „Üben“ der Fachseite). Offen: Ergebnis der Gegenprüfung wird nicht gespeichert; Arbeit-Knopf direkt im Chat (bisher Studio-Leiste → Üben).

Quiz (Issue #176): Auf der Studio-Seite eines Fachs (`quiz.js`) lässt sich ein Quiz erzeugen und spielen. Technisch ein Übungsblatt aus `assistant::make_exam` mit nur Multiple Choice und ohne Zeitlimit (Titel „Quiz: Thema“ über `Db::set_exam_title`), also mit Quellenpflicht, Kritik und Nachrechnen wie alle Aufgaben. Nach jeder Antwort sofort die Auflösung mit Quelle (`exam_solution`), am Ende Auswertung, Speichern über `exam_save_result` (Verlauf und Schwachstellen, wie bei „Üben“) und „Falsche Fragen zu Karten“. Das Quiz erscheint auch in der Liste unter „Üben“ und lässt sich dort gegenprüfen.

## Freundlichere Oberfläche und KI-Tutorial (Dez. 2026)
- Hilfe (ganz unten im Menü) enthält „KI einrichten, Schritt für Schritt“ (`app/ui/ki-hilfe.js`): vier Wege (lokal/Ollama, Claude-Abo, Claude-API-Key, OpenAI-kompatibel), „Entscheide für mich“ (nutzt `ollama_info`: ab 8 GB VRAM lokal, sonst Claude-Abo) und „KI jetzt testen“. Die Einrichtung selbst übernehmen dieselben Panels wie in den Einstellungen (`ki-panels.js`), keine neue Logik im Backend.
- Optik: rundere Karten mit leichtem Schatten, sanfter Verlauf auf Hero-Karten, Trennlinie über Einstellungen/Hilfe im Menü, freundlicherer Einleitungstext auf „Heute“.
- Test: `app/ui-tests/ki-hilfe.mjs`.

### Onboarding und Leerzustände (Issue #197)
- Beim ersten Start ohne Material öffnet „Heute“ eine kurze Einführung (`app/ui/onboarding.js`): drei Schritte (Material, Karten/Lernzettel, täglich lernen) mit Fortschrittsbalken, „Zurück“, „Weiter“ und jederzeit „Überspringen“ (auch Esc). Am Ende führt „Los geht’s“ zum Material. Gemerkt wird nur, dass sie gesehen wurde (`lb.onboarding.gesehen`); wer schon Material hat, bekommt sie nicht aufgedrängt. Unter Hilfe → „Einführung ansehen“ lässt sie sich wiederholen.
- Jede leere Ansicht nutzt `emptyState` mit Erklärung und passender Aktion (siehe #194). Der Test prüft Lernen, Fragen, Lernzettel, Üben, Arbeiten und Fächer.
- Der Test `app/ui-tests/onboarding.mjs` prüft außerdem, dass jeder Knopf und Link ohne sichtbaren Text eine Beschriftung (`aria-label` oder `title`) hat. Das Test-Harness setzt das Onboarding standardmäßig auf „gesehen“ (Option `onboarding: true`).

### Design-System im Duolingo-Stil (Issue 185)
- Stil als Vorbild, eigene Farben, Namen und Formen (keine Figuren, kein Logo). Alle Farben, Radien, Kanten (`--edge-h`, `--border-w`) und Mindestgröße (`--tap`, 48 px) stehen in `app/ui/css/tokens.css`, hell und dunkel.
- Knöpfe haben eine dicke Unterkante und sinken beim Drücken ab; deaktiviert ist grau, Fokus ein blauer Ring.
- Neue Bausteine in `components/ui.js`: `tile` (Auswahlkachel, auch richtig/falsch), `meter` (Fortschrittsbalken als Pille), `sectionHead` (farbige Abschnittsüberschrift). Beispiele: `#styleguide`.
- Dunkelmodus: automatisch nach System oder per Schalter im Menü (automatisch, hell, dunkel).

### Lernpfad und Navigation (Issue 186)
- Startseite „Heute“ zeigt unter dem nächsten Schritt den **Lernpfad** (`app/ui/path.js`, Aufbau in `path-state.js`): ein Abschnitt je Fach mit farbiger Überschrift, darin runde Knoten in leichter Kurve.
- Eine **Lektion** ist ein Stapel von bis zu 10 fälligen Karten. Zustände: erledigt (gold, heute geschafft), aktuell (grün, „Start“), später (grau). „Später“ ist **nicht gesperrt**: jede Lektion lässt sich jederzeit antippen, der Pfad empfiehlt nur eine Reihenfolge.
- Erledigte Lektionen des Tages zählt das Gerät (localStorage `lb.path.done`, nur Zähler).
- Navigation: breit als Seitenleiste, schmal (bis 760 px) als Leiste unten; KI-Anzeige und Darstellungsschalter hinter „Menü“ oben.
- Test: `app/ui-tests/lernpfad.mjs`.

### Lektionsansicht (Issue 187)
- Lernsitzung in `app/ui/views/lernen.js`: eine Karte pro Bildschirm, oben X (Beenden mit Rückfrage, wenn schon Karten bewertet sind) und Fortschrittsbalken, unten die feste Leiste mit „Prüfen“.
- Nach dem Prüfen zeigt die Leiste Feedback mit der richtigen Lösung: grün (eingetippt und richtig), rot (eingetippt, weicht ab) oder blau (zum Selbstbewerten), darin die vier Bewertungsknöpfe. Tasten wie bisher (Leertaste, 1–4, Z, E, ?, Esc).
- Abschlussbildschirm mit Zusammenfassung (gelernt, gewusst, nochmal). Auf schmalen Fenstern ist die Navigationsleiste während der Lektion ausgeblendet (`body.lesson-mode`).
- Test: `app/ui-tests/lektion.mjs`.

### Gamification (Issue 188)
- `app/ui/gamify.js`: XP, Statusleiste und Animationen. XP gibt es für abgeschlossene Lektionen: 10 Grundpunkte, +2 je gewusster Karte, +1 je „Nochmal“-Karte. Der Stand liegt auf dem Gerät (localStorage `lb.xp`: gesamt und heute), nicht im Lernpaket.
- Startseite: oben Serie (Tage in Folge, aus dem Kern, folgt der Einstellung „Lernserie anzeigen“), XP gesamt (+ heute) und Tagesziel.
- Abschluss: Konfetti (reine CSS-Animation), XP zählt hoch, Pop/Wackeln beim Feedback. Bei „reduzierte Bewegung“ gibt es kein Konfetti, keine Animation und keinen Zähler.
- Später denkbar: Maskottchen, Abzeichen, Herzen, Ranglisten (bewusst noch nicht gebaut).
- Test: `app/ui-tests/gamification.mjs`.

### Designsystem vervollständigt (Issue #194)
- Neuer Baustein `field(label, control, hint)` (sichtbare Beschriftung plus Hinweis). `emptyState(titel, text, aktion)` nimmt `{ label, onclick }` und baut den primären Knopf selbst; alle Leerzustände der Ansichten nutzen ihn (Test `styleguide.mjs` schlägt bei handgebauten `card empty` an).
- Texteingaben, Zahl-, Datums- und Auswahlfelder haben wie Knöpfe mindestens `--tap` (48 px) Höhe; der Test prüft Klickflächen unter 44 px.
