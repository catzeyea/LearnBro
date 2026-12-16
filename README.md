# LearnBro

> Privates Projekt – nur für den eigenen Gebrauch und Freunde. Nicht zum Verkauf.

LearnBro holt Unterrichtsmaterial aus Schulplattformen wie **Moodle** (später auch weitere Quellen), macht daraus eine durchsuchbare Wissensbasis pro Fach und erstellt mit KI:

- **Lernzettel** mit Quellenangabe (Datei + Seite)
- **Aufgaben** und **neu generierte Prüfungen** im Stil alter IHK-Prüfungen (Zwischen- und Abschlussprüfung)
- **Active-Recall-Karten** mit Wiederholungsplaner (SM-2, später FSRS)
- einen **Fach-Chat** (RAG), der nur mit dem Material des Fachs antwortet

Die KI läuft wahlweise **lokal** (Ollama auf dem PC) oder über ein **KI-Abo/API** (z.B. Claude).

## Aufbau

| Teil | Repo | Technik |
|---|---|---|
| PC (Import, KI, Generierung) | `LearnBro` (dieses Repo) | Rust, Tauri 2 |
| Handy (Lernen unterwegs) | `LearnBroAndroid` (Gerüst in `android/`) | Kotlin, Jetpack Compose, minSdk 33 |

Der PC macht die schwere Arbeit und schickt ein **Lernpaket** aufs Handy, zuerst per USB (`adb push`), später per WLAN/Tailscale.

```
Moodle-API / Datei-Import 
        │
        ▼
   Importer ──► Parser (+OCR) ──► Wissensbasis (Chunks, Embeddings)
                                          │
                     ┌────────────────────┼────────────────────┐
                     ▼                    ▼                    ▼
                Fach-Chat          Lernzettel/Aufgaben    Karten + Scheduler
                                          │
                                          ▼
                                 Lernpaket ──► Handy
```

Alle Module sind austauschbar (Traits): Quelle, Parser, LLM-Provider, Embedding-Modell, Scheduler, Transport.

## Stand

Der PC-Teil steht: Import (Moodle, Dateien, Ordner), Textextraktion, Fach-Chat, Lernzettel, Übungsaufgaben, Prüfungen aus IHK-Vorlage, Karten mit SM-2, Lernpaket und adb-Transport. Dazu eine **Oberfläche** (Tauri 2), mit der man alles ohne Terminal benutzt: `learnbro-core` (Bibliothek inkl. SQLite + sqlite-vec), `learnbro-cli` (Binary `learnbro`) und `learnbro-app` (`app/src-tauri`, Oberfläche in `app/ui`). Roadmap: [`docs/ROADMAP.md`](docs/ROADMAP.md) · Design und Datenmodell: [`docs/DESIGN.md`](docs/DESIGN.md) · Aufgaben und Ideen: Issues und Milestones.

## Schnellstart: die App zum ersten Mal starten

Diese Anleitung führt dich vom leeren Rechner bis zur ersten Lernkarte. Die Befehle sind für die **fish**-Shell.

### 1. Voraussetzungen installieren

- **Git** zum Herunterladen des Projekts.
- **Rust** (stable) über [rustup.rs](https://rustup.rs). Danach ein neues Terminal öffnen und mit `cargo --version` prüfen.
- **Systempakete für die Oberfläche** (Tauri 2). Auf Debian/Ubuntu:

  ```fish
  sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

  Für andere Systeme gilt die Liste in den [Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/). Unter Linux braucht der Login zusätzlich einen laufenden Schlüsselbund-Dienst (z. B. GNOME Keyring oder KWallet).

### 2. Projekt holen und App starten

```fish
git clone https://github.com/catzeyea/LearnBro.git
cd LearnBro
cargo run -p learnbro-app
```

Der erste Start dauert mehrere Minuten, weil alles gebaut wird. Danach öffnet sich das Fenster. Die Datenbank legt die App selbst an, ein `db init` ist für die App nicht nötig.

### 3. KI einrichten (unten im Menü unter „Hilfe“)

Ohne KI kannst du nichts erzeugen. **Hilfe → „KI einrichten, Schritt für Schritt“** führt dich durch vier Wege, LearnBro prüft und erledigt dabei das meiste selbst:

| Weg | Wann sinnvoll | Was LearnBro übernimmt |
|---|---|---|
| **Lokal (Ollama)** | Grafikkarte ab etwa 8 GB, kostenlos, nichts geht ins Internet | prüft deinen Rechner, empfiehlt ein Modell, lädt es und das Such-Modell herunter |
| **Claude mit Abo** (Claude Code) | du hast Claude Pro, Max oder Ultra | erkennt, ob Claude Code installiert und angemeldet ist, und stellt Modell und Denktiefe ein |
| **Claude mit API-Key** | du willst pro Anfrage zahlen | prüft den Key kostenlos und legt ihn im Schlüsselbund ab |
| **OpenAI oder andere** | OpenAI, OpenRouter, Mistral, Groq, Gemini, LM Studio … | prüft Adresse und Key, lädt die Modellliste |

Unsicher? „Entscheide für mich“ prüft deinen Rechner und wählt lokal oder Cloud. Du selbst musst nur das installieren, was LearnBro nicht installieren darf: bei lokaler KI [Ollama](https://ollama.com/download), beim Abo [Claude Code](https://code.claude.com/docs/en/quickstart) samt Anmeldung im Terminal. Am Ende des Tutorials prüft „KI jetzt testen“, ob die KI antwortet. Cloud-KI bekommt Material nur aus Fächern, die du erlaubst.

### 4. Material hinzufügen

Im Menü **Fächer** ein Fach anlegen (z. B. LF7), dann **Material**: Dateien oder einen Ordner (PDF, DOCX, TXT, MD) hineinziehen oder bei Moodle anmelden und einen Kurs importieren. Moodle wird nur gelesen, das Passwort wird nie gespeichert.

### 5. Karten erzeugen und lernen

Unter **Lernen** Karten erzeugen lassen (jede mit Quelle), danach täglich die fälligen Karten durchgehen. Lernzettel, Fragen ans Material, Klassenarbeiten mit Countdown und Prüfungen zum Üben findest du in den Tabs der Fachseite.

### Wenn etwas nicht klappt

- **Fenster startet nicht, Build-Fehler zu webkit/gtk:** Systempakete aus Schritt 1 fehlen.
- **„KI nicht bereit“:** Hilfe → KI einrichten, Weg wählen und „KI jetzt testen“.
- **Ollama wird nicht erkannt:** Ollama starten und „Neu prüfen“ klicken.
- **Claude Code nicht angemeldet:** im Terminal `claude` starten und anmelden, dann „Neu prüfen“.
- **Keine Antwort beim Login (Linux):** Schlüsselbund-Dienst läuft nicht.
- Mehr Log-Ausgabe: `set -x RUST_LOG debug`, dann die App starten. Datenordner: `~/.local/share/learnbro` (änderbar mit `set -x LEARNBRO_DATA_DIR PFAD`).

## App benutzen

Beim ersten Start führt die Startseite durch drei Schritte:

1. **KI einrichten** (Einstellungen): lokal mit Ollama (die App prüft deinen Rechner, empfiehlt ein Modell und lädt es) oder Claude mit API-Key.
2. **Material hinzufügen** (Material): Datei oder Ordner hineinziehen, Vorschau ansehen, Fach wählen. Oder bei Moodle anmelden und einen Kurs importieren.
3. **Karten erzeugen und lernen** (Lernen): jede Karte nennt ihre Quelle. Fragen ans Material (Fragen stellen), Lernzettel, Prüfung üben und das Tagesziel findest du im Menü links.

Zugangsdaten liegen im Schlüsselbund des Systems, alle Daten im Datenordner auf deinem Rechner. Cloud-KI bekommt nur Material aus Fächern, die du in den Einstellungen erlaubst.

Die Oberfläche lässt sich ohne Tauri testen (Chromium mit Mock-Daten): siehe [`app/ui-tests/README.md`](app/ui-tests/README.md).

## Bauen

Voraussetzung: Rust (stable) über rustup.

```fish
cargo build
cargo test
cargo run -p learnbro-cli -- --help
```

Tauri-App (Oberfläche): braucht auf Linux Systempakete, siehe [Tauri-Voraussetzungen](https://v2.tauri.app/start/prerequisites/#linux). Auf Debian/Ubuntu:

```fish
sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
cargo run -p learnbro-app
```

`cargo build` und `cargo test` im Wurzelordner bauen die App bewusst nicht mit (`default-members`), damit sie ohne diese Pakete laufen. Die Oberfläche ist reines HTML/CSS/JS ohne Build-Schritt und zeigt nur an, alle Logik bleibt in `learnbro-core`.

Mehr Log-Ausgabe: `-v` / `-vv` oder z.B. `set -x RUST_LOG debug`.

Datenbank anlegen:

```fish
cargo run -p learnbro-cli -- db init
```

Moodle (nur lesend):

```fish
learnbro moodle login            # URL, Benutzername, Passwort → Token in den Schlüsselbund
learnbro moodle courses          # deine Kurse mit ID
learnbro moodle contents <id>    # Abschnitte, Module, Dateien
learnbro moodle download <id> "<datei>"   # eine Datei herunterladen
learnbro moodle dump <id>        # rohe API-Antworten nach fixtures/raw/ (gitignored)
learnbro moodle logout
```

Kurs importieren (Dateien holen, Text auslesen, in der Datenbank speichern):

```fish
learnbro import moodle <id> --subject LF7   # PDF, DOCX, TXT, MD (+ PPTX/ODT nur Download), Aufgabentexte und Links
learnbro items                    # Fächer
learnbro items LF7                # Einträge mit Status (ausgelesen, übersprungen, Fehler)
learnbro text LF7 "<datei>"       # gespeicherter Text eines Eintrags, in Stücken mit Seitenzahlen
learnbro extract <datei.pdf>      # Parser an einer lokalen Datei testen (ohne Datenbank)
```

Dateien vom Rechner importieren (Teams-Exporte, Mitschriften, IHK-Prüfungen):

```fish
learnbro import file ~/Downloads/LF7-Teams --subject LF7              # ganzer Ordner, mit Unterordnern
learnbro import file ~/Downloads/AP1-2025.pdf --subject LF7 --kind exam  # Prüfung als Vorlage
```

Es gelten dieselbe Whitelist und dasselbe Größenlimit wie bei Moodle. Versteckte Dateien und Verknüpfungen werden ausgelassen.

Ein zweiter `import` lädt nur Neues bzw. Geändertes (`--force` lädt alles neu). Dateien liegen unter `files/<fach-id>/<sha256>.<endung>` im Datenordner. Links (Moodle-Modul „URL“) werden nur mit Titel und Adresse gespeichert, nie aufgerufen. Ändert sich eine Datei, werden Fragen, Karten und Lernzettel dazu als veraltet (`stale`) markiert; ihre Quellen bleiben lesbar. Andere Dateitypen (z.B. `.msi`, `.zip`) und Dateien über 50 MB (`--max-mb`) werden mit Grund als übersprungen vermerkt und nicht heruntergeladen.

KI einrichten (lokal über [Ollama](https://ollama.com) oder Claude-API):

```fish
learnbro ai setup ollama                 # nimmt gpt-oss:20b, falls vorhanden (--model wählt ein anderes)
learnbro ai ask "Erkläre OPC UA in einem Satz."
learnbro ai status                       # Anbieter, Modelle, Cloud-Erlaubnis pro Fach
learnbro ai setup claude                 # optional: fragt nach dem API-Key (Schlüsselbund)
learnbro ai setup claude-code            # optional: Claude über dein eigenes Abo, ohne API-Key
learnbro ai use ollama                   # zurück zur lokalen KI
learnbro ai allow-cloud LF7              # Material von LF7 darf an Cloud-KI gehen (Standard: nein)
learnbro ai key list                     # für welche Anbieter ist ein API-Key gespeichert?
learnbro ai key set claude               # Key setzen oder ersetzen (wird kostenlos geprüft)
learnbro ai key forget claude            # Key löschen
```

**Claude-Abo oder API-Key?** (Stand Dezember 2026) Ein Claude.ai-Abo gibt keinen API-Zugang, die API wird [getrennt über die Claude Console abgerechnet](https://support.claude.com/en/articles/9876003). LearnBro braucht deshalb einen API-Key (`sk-ant-…`) von [platform.claude.com](https://platform.claude.com). Max und Ultra enthalten [monatliches API-Guthaben](https://platform.claude.com/docs/about-claude/api-credits-for-subscribers): unter claude.ai → Einstellungen → Abrechnung → „API credits“ mit einer Console-Organisation verknüpfen und dort einen Key erstellen. Pro enthält kein API-Guthaben. Eine Anmeldung mit dem Claude.ai-Konto bietet LearnBro bewusst nicht an, das ist für Fremd-Apps [nicht erlaubt](https://code.claude.com/docs/en/legal-and-compliance). Ohne API-Key geht es über Claude Code (nächster Absatz).

**Andere Anbieter (OpenAI-kompatibel):** OpenAI, OpenRouter, Mistral, Groq, Gemini sowie lokal LM Studio und llama.cpp sprechen dieselbe Chat-API. Einrichten: `learnbro ai setup openai --preset openrouter` (Voreinstellungen: openai, openrouter, omniroute, mistral, groq, gemini, lmstudio, llamacpp) oder `--base-url https://…/v1` (API-Wurzel mit Versionspfad). `learnbro ai models` listet die Modelle, dann `learnbro ai setup openai --model NAME`. Der Key kommt in den Schlüsselbund und geht nur an den Host der Adresse. Loopback-Adressen (localhost) gelten als lokal und brauchen keinen Key, alles andere als Cloud (Erlaubnis pro Fach). Unterstützt ein Anbieter kein `json_schema`, hilft `--json_object` ... 

**Fast gratis mit OmniRoute:** [OmniRoute](https://github.com/diegosouzapw/OmniRoute) ist ein Gateway, das auf deinem Rechner läuft und viele Anbieter (darunter Gratis-Angebote) hinter einer Adresse bündelt. Einrichten: `npm install -g omniroute`, `omniroute` starten, im Dashboard Anbieter verbinden und unter „API Keys“ einen Key anlegen. Dann `learnbro ai setup openai --preset omniroute` (Adresse `http://localhost:20128/v1`, Key im Schlüsselbund), `learnbro ai models` und `learnbro ai setup openai --model auto` (oder ein Modell aus der Liste). Weil OmniRoute dein Material an Cloud-Anbieter weiterreicht, gilt es trotz `localhost` als **Cloud**: Erlaubnis pro Fach mit `learnbro ai allow-cloud FACH`. Die Limits und Bedingungen der Gratis-Angebote legt jeder Anbieter selbst fest. In der App: Einstellungen → KI → „OpenAI oder kompatibler Anbieter“ → Anbieter „OmniRoute“.

**Verbrauch und Kosten:** Jeder KI-Aufruf (Chat, Lernzettel, Aufgaben, Kritik, `ai ask`) speichert Anbieter, Modell, Zweck, Zeitpunkt und Token-Zahlen, nie Inhalte. `learnbro ai usage [--month]` zeigt die Summen je Anbieter und Modell. Lokale Modelle erscheinen mit Tokens, aber ohne Kosten. Für eine Kostenschätzung hinterlegst du Preise selbst (es sind keine eingebaut, sie ändern sich): `learnbro ai price set MODELL --input 2.5 --output 10 --currency EUR` (je 1 Mio. Token, laut Preisliste des Anbieters), außerdem `ai price list|remove`. Maßgeblich ist immer die Rechnung des Anbieters.

**Claude mit dem eigenen Abo (ohne API-Key):** Ist [Claude Code](https://code.claude.com/docs/en/setup) installiert und mit deinem Claude-Abo (Pro, Max, Ultra) angemeldet (`claude` im Terminal starten, anmelden), kann LearnBro es aufrufen: `learnbro ai setup claude-code` (optional `--model sonnet`, `--effort high`). Das kostet nichts extra und zählt gegen die [Limits deines Abos](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan). LearnBro fasst dabei keine Zugangsdaten an, jeder nutzt sein eigenes Abo auf seinem eigenen Rechner. Claude Code läuft ohne Werkzeuge in einem leeren Temp-Ordner, der Text geht über stdin.

**Welche KI wofür?** Ohne weitere Einstellung gilt überall der Standard-Anbieter. Man kann aber pro Aufgabe wählen, z.B. den Chat lokal und Lernzettel über das Claude-Abo:

```fish
learnbro ai use claude-code --for sheet  # Lernzettel mit Claude (Abo)
learnbro ai use ollama --for critic      # Kritik-Schritt lokal (Standard: dieselbe KI wie der Generator)
learnbro ai use standard --for sheet     # zurück zum Standard
learnbro sheet new LF7 --ai ollama       # nur für diesen Aufruf (auch bei chat und task new)
learnbro ai status                       # zeigt die Zuordnung
```
Mögliche Aufgaben: `chat`, `sheet`, `task`, `critic`. Für Cloud-KI gilt weiter die Erlaubnis pro Fach (`ai allow-cloud`), auch für die Kritik-KI.

Fach-Chat (antwortet nur mit dem Material des Fachs und nennt die Quellen):

```fish
ollama pull qwen3-embedding              # Embedding-Modell für die Suche
learnbro ai setup ollama                 # erkennt das Embedding-Modell automatisch
learnbro index LF7                       # Suchindex bauen (danach nur Neues/Geändertes)
learnbro chat LF7 "Wie funktioniert das Client-Server-Prinzip bei OPC UA?"
learnbro chat LF7                        # fortlaufender Chat, leere Zeile beendet
```

Lernzettel (nur aus dem Material, jeder Abschnitt mit Quelle; Aufbau siehe [docs/LERNZETTEL.md](docs/LERNZETTEL.md)):

```fish
learnbro sheet new LF7 --topic "OPC UA"               # Thema (braucht `learnbro index LF7`)
learnbro sheet new LF7 --item Protokolle --length kurz # aus einer Datei, für die Nacht vor der Prüfung
learnbro sheet new LF7 --topic MQTT --out mqtt.md      # zusätzlich als Markdown-Datei
learnbro sheet list LF7                               # alle Lernzettel, neueste zuerst
learnbro sheet show LF7 2 --out alt.md                # Nr. 2 aus der Liste exportieren
```

`--no-critic` spart den Prüf- und Überarbeitungsschritt (schneller, weniger gründlich).

Übungsaufgaben (Multiple Choice, Freitext, Rechen- und Fallaufgaben; jede Aufgabe mit Musterlösung, Punkten und Quelle):

```fish
learnbro task new LF7 --topic MQTT                         # 5 gemischte Aufgaben, Schwierigkeit mittel
learnbro task new LF7 --item Protokolle -n 10 --types mc,rechnen --difficulty schwer
learnbro task new LF7 --topic "OPC UA" --out blatt.md      # zusätzlich als Markdown mit Lösungen
learnbro task list LF7                                     # alle Übungsblätter, neueste zuerst
learnbro task show LF7 --solutions                         # neuestes Blatt mit Lösungen und Quellen
```

Rechenaufgaben werden per Code nachgerechnet. Passt das Ergebnis nicht, steht bei der Lösung „⚠ Achtung, Lösung prüfen“. `--no-critic` lässt nur die Kritik durch das Modell weg, die Prüfung per Code bleibt.

Unter Linux braucht der Login einen laufenden Schlüsselbund-Dienst (Secret Service, z.B. GNOME Keyring oder KWallet).

Datenordner: Standard `~/.local/share/learnbro` (XDG). Ändern per `--data-dir <pfad>` oder `set -x LEARNBRO_DATA_DIR <pfad>`.

## Sicherheit und Datenschutz

- Jeder Nutzer meldet sich mit **seinem eigenen** Account an. Daten bleiben lokal auf dem Gerät, es gibt keinen zentralen Server.
- Gespeichert wird nur der Moodle-Token, und zwar im Schlüsselbund des Betriebssystems. Das Passwort wird nie gespeichert.
- LearnBro ruft bei Moodle nur eine feste Liste **lesender** API-Funktionen auf.
- Bei Cloud-KI gehen Textausschnitte des Materials an den Anbieter. Lokale KI (Ollama) vermeidet das. Pro Fach ist Cloud-KI deshalb aus, bis man sie mit `learnbro ai allow-cloud <FACH>` erlaubt. API-Keys liegen nur im Schlüsselbund.
- Niemals Tokens, Passwörter oder echte Moodle-Rohdaten committen (`fixtures/raw/` ist gitignored).
