# Konzept: LearnBro auf dem Handy (#203)

Stand: Dezember 2026. Nur Konzept, nichts davon ist gebaut oder auf einem Gerät ausprobiert.

**Woher die Angaben stammen:** Aussagen zum eigenen Code sind im Repo nachgelesen. Aussagen zu fremden Werkzeugen, Plattformen und Bedingungen stammen aus Vorwissen mit Quellenlink, die Seiten wurden beim Schreiben **nicht** abgerufen. Vor dem Bauen nachprüfen; Unsicheres ist mit **(offen)** markiert.

## Empfehlung in Kürze

| | Weg |
|---|---|
| **Android** | **Tauri 2 Android**: die vorhandene App (`app/ui` + `learnbro-core`) als APK bauen |
| **iOS** | **PWA** (Web-App zum Home-Bildschirm): nur Lernen und Lesen, optional KI per API-Key |
| **KI offline (Android)** | zuerst ein lokaler Server auf dem Handy (kaum Code), später bei Bedarf in die App eingebaut |
| **KI online** | eigener API-Key |
| **Claude-Abo** | kein Abo-Login in der App (nicht erlaubt) |

> **Das ändert eine frühere Entscheidung.** `DESIGN.md` sieht für Android Kotlin/Compose vor (Gerüst in `android/`). Das Gerüst zeigt bisher nur den Schriftzug „LearnBro“, es geht also kaum Arbeit verloren. Ob wir wechseln, ist vor Schritt 1 zu entscheiden.

## 1. Vergleich der Portierungswege

Ausgangslage: Die Oberfläche ist reines HTML/CSS/JS und bereits für schmale Fenster gebaut (untere Navigation bis 760 px, getestet bei 360 px). Die Logik liegt in Rust (`learnbro-core`) und wird über Tauri-Befehle (`app/src-tauri/src/lib.rs`) aufgerufen.

| Weg | Was wird wiederverwendet | Aufwand | Ergebnis | Urteil |
|---|---|---|---|---|
| **Tauri 2 Mobile** | Oberfläche, Befehle, Core | klein bis mittel | alle Funktionen außer PC-Werkzeugen; App-Icon, offline; Oberfläche läuft in einer WebView | **empfohlen für Android** |
| **Native (Kotlin/Compose)** | nur das Lernpaket-Format | groß: Oberfläche neu, Logik neu oder per JNI angebunden | bestes Android-Gefühl, zwei Codebasen auf Dauer | zu teuer |
| **Flutter / React Native** | Core nur über eigene Brücke | groß: Oberfläche neu | gut, auch für iOS; iOS-Build braucht trotzdem macOS | kein Vorteil |
| **Wrapper (z. B. Capacitor)** | nur die Oberfläche | mittel bis groß: es fehlt das Rust-Backend | wie PWA, als APK | schlechter als Tauri |
| **PWA** | Oberfläche teilweise | mittel: Backend in JavaScript nachbauen | Lernen gut; kein Moodle (vermutlich durch CORS blockiert, **offen**) | **empfohlen für iOS** |
| **Fernzugriff auf den PC** | alles | klein | nur mit laufendem PC und Netz | widerspricht „offline“ und „alles lokal“ |

„Nativ“ heißt bei Tauri: eine echte installierbare App mit nativem Rust-Code, aber **keine** native Oberfläche. Für ein privates Projekt ist das der beste Tausch zwischen Aufwand und Ergebnis.

## 2. Android

### 2.1 Technik

- Tauri 2 mit Android-Ziel ([Voraussetzungen](https://v2.tauri.app/start/prerequisites/#android), [Entwickeln](https://v2.tauri.app/develop/)). Entwickelt wird unter Linux, ein Mac ist nicht nötig.
- Nötig: Android Studio bzw. SDK und NDK, die Variablen `JAVA_HOME`, `ANDROID_HOME`, `NDK_HOME`, die Rust-Targets und die Tauri-CLI.
- Ziel zunächst nur `aarch64` (praktisch alle aktuellen Handys). `minSdk` wie im Gerüst: 33.

```fish
rustup target add aarch64-linux-android
cargo install tauri-cli --version "^2" --locked
cd app/src-tauri
cargo tauri android init
cargo tauri android dev
cargo tauri android build --apk --target aarch64
```

### 2.2 Übernahme des Codes

| Teil | Auf Android | Nötige Änderung |
|---|---|---|
| `app/ui` | bleibt | Touch prüfen (nichts darf nur per Hover oder Taste gehen), Zurück-Taste, Bildschirmtastatur, Ränder (Statusleiste, Gestenleiste) |
| `app/src-tauri` | bleibt | `[lib]` mit `crate-type` und `#[cfg_attr(mobile, tauri::mobile_entry_point)]` ergänzen (fehlt heute) |
| Datenordner (`paths.rs`) | anpassen | beim Start `LEARNBRO_DATA_DIR` auf den App-Datenordner von Tauri setzen; die Befehle bleiben unverändert |
| Schlüsselbund (`KeyringStore`) | anpassen | Android-Umsetzung hinter `TokenStore`, siehe 3.4 |
| SQLite, `sqlite-vec` | bleibt | wird mit dem NDK mitkompiliert; **(offen)**, ob ohne Anpassung |
| PDF/DOCX-Parser, Moodle-Client | bleibt | Berechtigung `INTERNET` |
| Dateiauswahl (`pick_path`, `sheet_export`) | anpassen | Android liefert `content://`-Adressen statt Pfade: Datei erst in den App-Ordner kopieren. Ordnerwahl gibt es mobil nicht ([Dialog-Plugin](https://v2.tauri.app/plugin/dialog/)), stattdessen Mehrfachauswahl. Der Ordner-Dialog muss für Android aus dem Build genommen werden |
| Drag-and-drop (`material.js`) | entfällt | Knopf reicht |
| OCR für Fotos (Tesseract als Programm) | ersetzen | zweite Umsetzung des Traits `Ocr` mit [ML Kit](https://developers.google.com/ml-kit/vision/text-recognition/v2) (kleines Kotlin-Plugin). Bis dahin ausblenden |
| Claude Code, Hardware-Check, Ollama-Download | entfällt | in der mobilen Oberfläche ausblenden |
| `adb`-Transport, CLI | entfällt | nur PC |

### 2.3 Lokale Datenhaltung

- Dieselbe SQLite-Datenbank mit denselben Migrationen, dazu `ai.json`, `app.json` und `files/` im privaten App-Ordner. Andere Apps kommen nicht heran.
- `android:allowBackup="false"` wie im Gerüst: nichts wandert in die Google-Cloud.
- **Deinstallieren löscht alles.** Deshalb früh einen Export/Import als Datei („Sicherung“, ohne Keys und Tokens) einplanen.
- XP und Lernpfad liegen im `localStorage` der WebView und gehören mit in die Sicherung.

**Inhalte aufs Handy bekommen** (keine Synchronisation, sondern bewusster Import):

1. Lernpaket vom PC als Datei schicken (USB, Messenger) und in der App wählen. `package::import` gibt es im Core schon, es fehlen Befehl und Knopf.
2. Oder direkt am Handy: Dateien importieren bzw. Moodle anmelden.

Das Lernpaket enthält weder Lernfortschritt noch Arbeiten und nur die zitierten Textstücke. Ob ein erneuter Import Karten doppelt anlegt, ist vor Schritt 4 zu prüfen **(offen)**.

### 2.4 Installation und Updates ohne Store

- **APK signieren** mit einem eigenen Schlüssel ([Doku](https://v2.tauri.app/distribute/sign/android/)). Schlüssel und Passwort nie ins Repo, sicher aufbewahren: ohne denselben Schlüssel gibt es kein Update, nur Neuinstallation mit Datenverlust.
- **Verteilen:** APK direkt an die ausgewählten Personen (Messenger, geteilter Ordner) oder als GitHub-Release, falls sie Zugriff aufs Repo haben.
- **Installieren:** APK öffnen und „Aus dieser Quelle installieren“ erlauben. Alternativ per `adb install`.
- **Updates:** neue APK mit höherer Versionsnummer darüber installieren, die Daten bleiben. Erste Stufe: die Person bekommt die Datei. Später eventuell [Obtainium](https://github.com/ImranR98/Obtainium) (bei privatem Repo mit Token). Kein eigener Updater in der App.
- ⚠ **Entwickler-Verifizierung von Google:** Auf zertifizierten Geräten sollen auch Apps von außerhalb des Stores nur noch von verifizierten Entwicklern installierbar sein, gestaffelt nach Ländern (zuerst ab 2026 in einzelnen Ländern, weltweit ab 2027). Angekündigt sind ein kostenloses Konto für Hobby-Entwickler mit begrenzter Gerätezahl und `adb install` als weiterer Weg. Stand für Deutschland vor der ersten Verteilung prüfen: [developer.android.com/developer-verification](https://developer.android.com/developer-verification) **(offen)**.

### 2.5 Arbeitsschritte

Jeder Schritt ist ein eigenes Issue und für sich testbar.

| Nr. | Schritt | Fertig, wenn |
|---|---|---|
| 1 | **Probe-Build:** `android init`, Einstiegspunkt, Datenordner | App startet auf einem Handy, legt ein Fach an. Zeigt früh, ob Core, `sqlite-vec` und `keyring` kompilieren |
| 2 | Schlüsselspeicher (3.4) | Key und Moodle-Token überstehen einen Neustart und stehen nirgends im Klartext |
| 3 | Mobile Oberfläche: PC-Funktionen ausblenden, Touch, Zurück-Taste | alle Hauptseiten per Finger bedienbar |
| 4 | Lernpaket- und Dateiimport | Paket vom PC lässt sich lernen |
| 5 | KI per API-Key, Suche ohne Ollama (3.3) | Karten, Lernzettel und Chat funktionieren mobil |
| 6 | Signieren, Sicherung, Anleitung für Freunde | zweite Person installiert und aktualisiert ohne Hilfe |
| 7 | Offline-KI (3.2), erst Stufe A | Karten entstehen im Flugmodus |
| 8 | Optional: OCR mit ML Kit, Offline-KI Stufe B | |

Nach Schritt 4 ist die App bereits nützlich (Lernen ohne KI).

## 3. KI auf dem Handy

Kleine Modelle auf dem Handy sind deutlich schwächer und langsamer als auf dem PC, brauchen viel Akku und machen mehr Fehler. Die Quellenpflicht und die Prüfung per Code bleiben. Grundsatz: **Große Erzeugung am PC oder per API-Key, offline nur kurze Aufgaben.**

### 3.1 Funktionen

„Offline“ meint ein Modell auf dem Handy. „API“ meint den eigenen Key.

| KI-Funktion | Entscheidung | Offline | API | Begründung |
|---|---|---|---|---|
| Karten erzeugen | bleibt, angepasst | ja, wenige auf einmal aus einem Material | ja | kurze Ausgaben, gut prüfbar |
| Fach-Chat | bleibt, angepasst | ja, mit weniger Quellen | ja | nützlich unterwegs; braucht eine Suche (3.3) |
| Lernzettel | angepasst | nur kurz, aus einem Material | ja | lange Texte dauern auf dem Handy zu lange; fertige vom PC lesen |
| Übungsaufgaben, „Arbeit“ aus dem Fach, Quiz | angepasst | wenige Multiple Choice | ja | strenges JSON mit mehreren Feldern scheitert bei kleinen Modellen öfter |
| Probearbeit | angepasst | nein | ja | langer Lauf, hohe Qualität nötig |
| KI-Themensuche | angepasst | nein | ja | viel Material im Kontext |
| Prüfung aus IHK-Vorlage | entfällt | nein | nein | heute nur im Terminal; am PC erzeugen, am Handy per Paket |
| Kritik-Schritt | bleibt, angepasst | standardmäßig aus, mit Hinweis „ungeprüft“ | an | verdoppelt bis verdreifacht offline die Wartezeit |
| Gegenprüfung, zweite Meinung | bleibt | nur als erste KI | ja, als prüfende KI | sinnvoll: lokal erzeugen, per API prüfen |
| Suchindex (Embeddings) | angepasst | eigenes kleines Modell oder Stichwortsuche | ja, außer Claude | siehe 3.3 |
| Texterkennung aus Fotos | angepasst | ja (ML Kit) | nein | keine Sprach-KI, läuft gut auf dem Gerät |
| KI-Einrichtung, Hardware-Check, Modell-Download | angepasst | neuer, kurzer Assistent | ja | Ollama und `nvidia-smi` gibt es nicht |
| Claude Code (Abo) | entfällt | nein | nein | PC-Programm |
| Verbrauch und Kosten | bleibt | ja | ja | reine Auswertung |

Ohne KI, daher unverändert offline: Karten lernen (SM-2), Prüfung üben, Lernplan, Ampel, Statistik, Schwachstellen.

**Auswahl:** Die vorhandene KI-Wahl (Standard und je Aktion, `ki-wahl.js`) bleibt, mit den Optionen „Auf dem Handy“, „Claude (API-Key)“, „Anderer Anbieter (API-Key)“. Die Cloud-Erlaubnis pro Fach gilt weiter.

Lange Läufe: Android kann eine App im Hintergrund beenden. Während des Erzeugens Bildschirm anlassen und darauf hinweisen **(offen:** ob später ein Vordergrunddienst nötig ist).

### 3.2 Offline-KI

**Stufe A (fast ohne Code):** Ein Server auf dem Handy, z. B. `llama-server` aus [llama.cpp](https://github.com/ggml-org/llama.cpp/blob/master/docs/android.md) in Termux. LearnBro kennt das schon: Anbieter „OpenAI-kompatibel“, Voreinstellung `llamacpp`, Loopback-Adresse gilt als lokal und braucht keinen Key. Nachteil: Einrichtung nur für Technikaffine, Android kann Termux beenden.

**Stufe B (bequem, deutlich mehr Arbeit):** Laufzeit in der App, Modell einmalig in der App laden. Kandidaten: [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM) (Kotlin-Plugin) oder llama.cpp über eine Rust-Bindung. Beides wäre eine weitere Umsetzung von `LlmProvider` **(offen:** Auswahl nach Probe auf echten Geräten). Gemini Nano über das System gibt es nur auf wenigen Geräten und scheidet als alleiniger Weg aus.

**Geräteanforderungen (Schätzung, nicht gemessen):**

| Arbeitsspeicher | Modellgröße | Erwartung |
|---|---|---|
| unter 6 GB | keine Offline-KI | nur API-Key |
| 6–8 GB | 1–2 Mrd. Parameter (ca. 1–1,5 GB) | einfache Karten, Deutsch mäßig |
| ab 8 GB, besser 12 GB | 3–4 Mrd. Parameter (ca. 2,5 GB, z. B. qwen3:4b) | brauchbar für Karten und Chat, langsam |

Dazu einige GB freier Speicher und ein aktueller 64-Bit-Prozessor. Vor Stufe B an deutschem Material messen (Qualität, Zeit pro Karte, Wärme).

### 3.3 Suche ohne Ollama

Heute kommt das Embedding-Modell **immer** von Ollama (`AiConfig::embedder`). Ohne Änderung fallen auf dem Handy der Fach-Chat, die Themensuche und jede Erzeugung „nach Thema“ aus, auch mit API-Key. Nötig:

1. Ein `Embedder` für OpenAI-kompatibles `/embeddings` (deckt mehrere Anbieter und `llama-server` mit Embedding-Modell ab).
2. Als Rückfall eine Stichwortsuche (SQLite FTS5). Anthropic bietet [keine eigene Embedding-API](https://platform.claude.com/docs/en/build-with-claude/embeddings), wer nur einen Claude-Key hat, braucht diesen Rückfall.

Beim Wechsel des Modells wird der Index neu gebaut; das sieht die Datenstruktur schon vor.

### 3.4 API-Key sicher speichern

- Der Key wird mit einem Schlüssel aus dem [Android Keystore](https://developer.android.com/privacy-and-security/keystore) verschlüsselt (AES-GCM), nur der Chiffretext liegt im App-Ordner. Umsetzung als `TokenStore`, gilt damit auch für den Moodle-Token.
- Wege: das Crate [`android-native-keyring-store`](https://github.com/open-source-cooperative/android-native-keyring-store) oder ein kleines eigenes Kotlin-Plugin. Welcher mit `keyring` 4.2 funktioniert, klärt Schritt 1/2 **(offen)**.
- Unverändert: nur als `Secret<T>`, nie in DB, Logs, Lernpaket oder Sicherung, nur an den Host des Anbieters.
- Jede Person nutzt ihren eigenen Key mit Ausgabenlimit beim Anbieter. **Nie** einen Key in die APK einbauen.

## 4. Claude-Abo

**Ergebnis: Ein Claude.ai-Abo lässt sich in einer Handy-App wie LearnBro nicht nutzen.**

Quelle: [Claude Code, Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), Abschnitt zu Anmeldung und Zugangsdaten. Sinngemäß: Die Abo-Anmeldung (OAuth) ist für Claude Code und Anthropics eigene Apps gedacht; Entwickler anderer Produkte sollen API-Keys nutzen und dürfen weder eine Claude.ai-Anmeldung anbieten noch Anfragen über Abo-Zugangsdaten ihrer Nutzer leiten. Dieselbe Quelle und Aussage steht schon in `README.md` und `llm/keys.rs`.

⚠ Die Seite wurde für dieses Konzept **nicht neu abgerufen**. Die Regeln haben sich 2026 mehrfach bewegt, deshalb bitte vor dem Abschluss des Issues einmal selbst öffnen.

- **Der Weg am PC (Claude Code aufrufen)** bleibt, wie er ist. Aufs Handy lässt er sich nicht übertragen: Claude Code ist dort kein vorgesehenes Programm, und Umwege über Termux bauen wir nicht.
- **Mit Abo trotzdem sinnvoll:** Laut `README.md` enthalten Max und Ultra [monatliches API-Guthaben](https://platform.claude.com/docs/about-claude/api-credits-for-subscribers), das über einen normalen API-Key nutzbar ist. Pro enthält keines.
- Oder: am PC mit dem Abo erzeugen und per Lernpaket aufs Handy.

Damit gilt wie im Issue vorgesehen: Offline-KI und API-Key.

## 5. iOS (ohne Mac, ohne bezahlten Developer-Account)

### 5.1 Warum PWA

Eine eigene iOS-App braucht zum Bauen macOS mit Xcode. Ohne bezahltes Konto läuft die Signatur [nach 7 Tagen ab](https://developer.apple.com/support/compare-memberships/). Sideloading-Werkzeuge müssten regelmäßig neu signieren, und ohne Mac ließe sich nichts untersuchen. Für wenige Personen lohnt das nicht. Eine PWA braucht nichts davon.

### 5.2 Technik

- Statische Seiten aus `app/ui`. `api.js` ruft statt Tauri ein kleines JavaScript-Backend mit IndexedDB auf.
- Nur die Befehle zum Lernen: Lernpaket importieren und streng prüfen, Karten mit SM-2, Aufgaben und Quiz aus dem Paket, Lernzettel lesen, Statistik.
- SM-2 und Paketprüfung werden dabei ein zweites Mal geschrieben. Gemeinsame Testfälle mit `scheduler/sm2.rs` halten beides gleich. (Alternative Core als WebAssembly: Netzwerk, Schlüsselspeicher und SQLite müssten ersetzt werden, zu viel Arbeit.)
- Manifest und Service Worker für den Offline-Betrieb.
- Hosting über HTTPS, z. B. GitHub Pages. Die Adresse ist dann **öffentlich erreichbar**: Sie enthält nur Programmcode, nie Material oder Keys. Lernpakete werden nicht mit hochgeladen. Soll auch der Code nur für Ausgewählte sichtbar sein, braucht es einen Hoster mit Zugangsschutz.
- Installation: Adresse in Safari öffnen → Teilen → „Zum Home-Bildschirm“. Updates kommen beim nächsten Start mit Netz.

### 5.3 KI auf iOS

- **Standard: keine Erzeugung.** Inhalte kommen per Lernpaket.
- **Optional später: API-Key.** Aufrufe direkt aus dem Browser; Claude braucht dafür den Header `anthropic-dangerous-direct-browser-access`, andere Anbieter erlauben es je nach CORS **(offen)**. Die Erzeugungslogik müsste in JavaScript nachgebaut werden, daher höchstens Karten und Chat.
- **Key-Speicherung ist schwächer als auf Android:** Es gibt keinen Zugriff auf den Schlüsselbund. Mindestens: strenge CSP, keine fremden Skripte, Key mit WebCrypto und eigenem Passwort verschlüsseln, niedriges Ausgabenlimit, nicht in der Sicherung.
- **Offline-KI: nicht vorgesehen.** Technisch ginge ein kleines Modell im Browser ([WebLLM](https://github.com/mlc-ai/web-llm), WebGPU ab Safari 26), aber Safari begrenzt den Speicher einer Web-App eng, der Download ist groß und kann vom System entfernt werden, und ohne Mac lassen sich Abstürze kaum untersuchen.

### 5.4 Einschränkungen

- Nur Lernen und Lesen; kein Moodle, kein Datei-Import mit Texterkennung.
- Daten liegen im Browser-Speicher. Web-Apps auf dem Home-Bildschirm sind von der [7-Tage-Löschung in Safari](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/) ausgenommen, Verlust bleibt trotzdem möglich (Icon löschen, Website-Daten löschen): Sicherungs-Export anbieten.
- Safari-Tab und Home-Bildschirm-App haben getrennten Speicher: erst installieren, dann importieren.
- Keine verlässlichen Hintergrundaufgaben, keine Erinnerungen geplant.
- **Kein Testgerät-Zugriff:** Vorab nur mit Playwright-WebKit unter Linux (ähnlich, nicht gleich Safari). Den echten Test macht eine Person mit iPhone; die App braucht dafür eine sichtbare Fehleranzeige.

### 5.5 Schritte

Erst nach Android: (1) JavaScript-Backend und Paketimport, (2) Manifest, Service Worker, Hosting, (3) Test durch eine Person mit iPhone, (4) optional API-Key.

## 6. Offene Entscheidungen

1. Tauri statt Kotlin/Compose für Android? Dann `android/`, `DESIGN.md`, `README.md` und `ROADMAP.md` anpassen.
2. App-Kennung: `de.learnbro.app` (Tauri) oder `app.learnbro` (Gerüst, `adb`-Transport). Vor der ersten Verteilung festlegen, später nicht ohne Neuinstallation änderbar.
3. Welche Handys haben die Beteiligten (Android-Version, Arbeitsspeicher)? Davon hängt ab, ob Offline-KI Stufe B lohnt.
4. Reicht Stufe A für Offline-KI zunächst?
5. Wo wird die PWA gehostet?
