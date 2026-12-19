# UI-Test ohne Tauri

Rendert die Oberfläche in Chromium mit Mock-Daten (`mock.js`, alles synthetisch),
klickt die Abläufe durch und speichert Screenshots. Bricht mit Fehler ab, wenn die
Konsole Fehler meldet oder ein Ablauf nicht klappt.

```fish
mkdir -p /tmp/shots
set -x NODE_PATH (npm root -g)   # Playwright muss global installiert sein
for f in navigation shot sauber lernen material lernzettel ki erzeugen moodle bibliothek heute pruefung kieinrichten tagesziel karten fortschritt ki-anzeige schaetzung karten-optionen ergebnis claude-code openai einstellungen beschriftungen
    node app/ui-tests/$f.mjs /tmp/shots
end
```

- `shot.mjs`: Startseite in mehreren Zuständen (leer, Lernen, Dunkel, schmal)
- `fortschritt.mjs`: Drehzeichen, Schritte und Zeit bei langen Aktionen
- `ki-anzeige.mjs`: KI-Chip im Menü, „Verwendet“-Zeile, Cloud-Freigabe
- `schaetzung.mjs`: Vorab-Schätzung vor dem Erzeugen
- `karten-optionen.mjs`: Anzahl, Schwierigkeit, Kartentyp, mehrere Materialien, KI pro Lauf
- `ergebnis.mjs`: Ergebnisansicht nach dem Erzeugen (prüfen, verwerfen, rückgängig, Kosten)
- `claude-code.mjs`: Claude Code (Abo) einrichten: nicht installiert, nicht angemeldet, bereit
- `openai.mjs`: OpenAI und kompatible Anbieter einrichten (Key, Modelle, lokale Server)
- `einstellungen.mjs`: Tabs, Anbieter-Vergleich, KI pro Aufgabe, Verbrauch und Preise, Konten
- `beschriftungen.mjs`: Einleitungen, Tooltips, Fehler mit Erklärung und Knopf
- `sauber.mjs`: jede Seite in jedem Zustand, sucht „false“, „undefined“, „null“, „[object“ im Text
- die übrigen: je ein Ablauf (Lernen, Material, Lernzettel, Fragen/Einstellungen, Erzeugen, Moodle, Material-Übersicht, Startseite, Prüfung, KI einrichten, Tagesziel)

- `ersteinrichtung.mjs`: Startliste „Erste Schritte“ mit Hardwarefrage (lokal/Cloud), Ausblenden, Hilfeseite mit FAQ, Rundgang per Tastatur (Weiter/Zurück/Esc).
- `arbeit-neu.mjs`: Neue Arbeit im Tab „Üben“ erzeugen, Gegenprüfung durch die andere KI (Übereinstimmung, Abweichung, unklar), ohne zweite KI.
- `ki-hilfe.mjs`: Hilfe → geführte KI-Einrichtung (vier Wege, „Entscheide für mich“, Test).
- `quiz.mjs`: Quiz im Studio eines Fachs: erzeugen (nur Multiple Choice), Auflösung mit Quelle, Auswertung, Ergebnis speichern, falsche Fragen zu Karten, Beenden.
