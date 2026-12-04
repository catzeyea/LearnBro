# CLAUDE.md – Regeln für Claude Code in LearnBro

Diese Datei ist verbindlich. Lies außerdem `docs/DESIGN.md`, bevor du planst.

## Arbeitsweise
- Erst **Plan**, dann bauen. Offene Fragen im Plan auflisten, nicht raten.
- **Nie raten** bei Crate-Namen, Versionen, API-Feldern (Moodle, Ollama, Claude, Tauri) oder Befehlen. Doku prüfen und verlinken. Was du nicht sicher weißt, als offen kennzeichnen.
- Kleine, abgeschlossene Schritte. Nichts über die Aufgabe hinaus bauen.
- Am Ende eine **6-Zeilen-Zusammenfassung**: was gebaut wurde, Entscheidungen, offene Punkte, wie man es testet.
- Sprache: Code und Bezeichner Englisch, Doku, README und Commit-Beschreibungen Deutsch.
- Shell-Befehle für den Nutzer in **fish**-Syntax (kein `export`, kein `$(...)`, stattdessen `set -x`, `(...)`).

## Architektur
- `learnbro-core`: gesamte Logik, **keine** UI- oder Tauri-Abhängigkeit.
- `learnbro-cli`: dünnes CLI über core.
- `app`: Tauri 2, nur Oberfläche.
- Austauschbare Module hinter Traits: `MaterialSource`, `Parser`, `LlmProvider`, `Embedder`, `Scheduler`, `Transport`.
- Rohmaterial (Items, Chunks) und Abgeleitetes (Embeddings, Fragen, Karten) strikt trennen. Abgeleitetes muss neu erzeugbar sein.

## Sicherheit (hart)
- Geheimnisse nur als `Secret<T>`. Debug und Display zeigen `***`. Nie in Logs, Fehlermeldungen, DB oder Lernpaket.
- Moodle: nur Funktionen aus dem `MoodleFunction`-Enum (Whitelist, nur lesend). Keine Schreibfunktionen, kein `tool_mobile_get_autologin_key`.
- Token nur an den Host der konfigurierten Basis-URL senden (Host-Check bei Downloads).
- Keine echten Zugriffe in automatischen Tests, stattdessen Mock-Server. Synthetische Testdaten als solche kennzeichnen.
- `fixtures/raw/` niemals committen.

## Qualität generierter Inhalte
- Jede Frage, jede Karte und jeder Lernzettel-Abschnitt zeigt auf mindestens einen Quell-Chunk. Ohne Quelle wird nichts gespeichert.
- Generieren → Kritik → Überarbeiten. Rechenaufgaben per Code nachrechnen.

## Checks vor jedem Commit
`cargo fmt --check` · `cargo clippy -- -D warnings` · `cargo test`
