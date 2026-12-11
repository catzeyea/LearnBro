# Browser-Agent als Fallback: Plan und offene Fragen

Dieser Plan ist **nur eine Prüfung** (Issue #8), es ist noch nichts gebaut.

## Idee
Für Plattformen ohne API steuert eine KI einen echten Browser (klicken, tippen, navigieren). Ablauf: Seite lesen (DOM/Screenshot) → Modell entscheidet Aktion → Playwright führt aus → wiederholen.

## Einsatzgrenze
- Nur zur **Erkundung unbekannter Seiten**, um herauszufinden, wie man an Material kommt.
- Routine-Downloads macht immer fester Code (wie `MoodleFunction`). Moodle braucht den Agenten nicht, die API läuft.
- Nachteile: langsam, kostet Tokens, kleine lokale Modelle verklicken sich.

## Kandidat
`browser-use` (Python, MIT): https://github.com/browser-use/browser-use. Laut Issue mit Ollama und Claude nutzbar. Aktuelle Version und API vor dem Einsatz selbst prüfen, nicht aus diesem Dokument übernehmen.

## Live-Ansicht
- Einfach: Browser sichtbar starten (`headless=False`).
- In der App: Screencast über das Chrome DevTools Protocol (`Page.startScreencast`) oder noVNC. Aufwand ist noch nicht geprüft.

## Offene Fragen
1. **Python-Sidecar oder Rust?** Das Teams-Dokument (`TEAMS-GRAPH.md`) lehnt eine Python-Laufzeit als große Zusatzabhängigkeit ab. Ein Sidecar wäre optional und getrennt installierbar; die Rust-Alternative wäre eine CDP-Anbindung (z. B. über ein Chrome-Steuer-Crate, Version vorher prüfen) mit eigener Agentenschleife. Empfehlung: zuerst mit dem Python-Sidecar als Experiment testen, bevor Rust-Code entsteht.
2. **Lokale Modelle:** Kleiner Test, wie gut z. B. qwen3-vl mit dem Moodle-Login klarkommt. Ergebnis hier eintragen.
3. **Sicherheit (siehe unten):** Aktions-Whitelist umsetzen.

## Sicherheitsregeln (Vorgabe)
- Aktions-Whitelist: navigieren, lesen, klicken, scrollen, Dateien herunterladen. Formulare absenden **nur** für den Login.
- Passwörter nie an das Modell geben. Login-Felder füllt fester Code aus dem Schlüsselbund, oder der Nutzer loggt sich in der sichtbaren Live-Ansicht selbst ein.
- Host-Whitelist: nur die vom Nutzer angegebene Domain.
- Schrittlimit und Abbruchknopf in der Live-Ansicht.
- Seiteninhalt ist untrusted: Anweisungen auf Webseiten dürfen den Agenten nicht steuern.

## Mögliche Umsetzung (falls Tests positiv)
- Experimentelles Feature hinter Opt-in, Ausgabe ist ein Bericht („Seite X: Material unter Pfad Y“), aus dem fester Code für eine neue `MaterialSource` entsteht.
- Tests nur mit Mock-Seiten, keine echten Zugriffe in CI.
