# Lernzettel – Vorlage (Ergebnis von #18)

## Was die Lernforschung sagt
Die Übersichtsarbeit von Dunlosky et al. (2013), *Improving Students' Learning With Effective Learning Techniques* ([Zusammenfassung der APS](https://www.psychologicalscience.org/news/releases/which-study-strategies-make-the-grade.html), [Kurzfassung der UNB](https://www.unb.ca/fredericton/cetl/services/teaching-tips/instructional-methods/effective-learning-techniques.html)), bewertet zehn Lerntechniken:

- **Hoher Nutzen:** Selbsttests (*practice testing*) und verteiltes Wiederholen (*distributed practice*).
- **Mittlerer Nutzen:** Warum-Fragen beantworten (*elaborative interrogation*), Selbsterklärung und gemischtes Üben.
- **Geringer Nutzen:** Markieren, erneutes Lesen und reines Zusammenfassen.

Ein Lernzettel, der nur zusammenfasst, hilft deshalb wenig. Er soll das Wichtigste knapp ordnen und zum **Abrufen** zwingen.

## Was auf den Lernzettel gehört (und was nicht)
| Auf den Lernzettel | Woanders |
|---|---|
| Überblick in 2–4 Sätzen: Worum geht es, wozu braucht man das? | Lange Herleitungen, Fließtext aus dem Material |
| Kernbegriffe mit Ein-Satz-Definition | Jede Einzelheit (bleibt im Fach-Chat abrufbar) |
| Zusammenhänge und Abläufe (Schritte, Ursache → Wirkung, Vergleich) | Viele Übungsaufgaben → Aufgaben-Generator (#22) |
| Typische Prüfungsfallen (Verwechslungen, häufige Fehler) | Wiederholung im Zeitplan → Karten + SM-2 (#25, #26) |
| Merksätze (wenige, kurz) | |
| Selbsttest: 3–6 Fragen mit kurzer Antwort, davon mindestens eine Warum-Frage | |

## Vorlage für den Generator
Abschnitte in dieser Reihenfolge; ein Abschnitt entfällt, wenn das Material nichts dazu hergibt:
1. **Überblick**
2. **Kernbegriffe**: Liste `Begriff: Definition`
3. **Zusammenhänge**
4. **Prüfungsfallen**
5. **Merksätze**
6. **Selbsttest**: `Frage? → Antwort`

Regeln: Jeder Abschnitt nennt mindestens eine Quelle. Nichts erfinden, was nicht in den Quellen steht. Danach prüft ein Kritiker-Durchlauf den Entwurf, und ein Überarbeitungs-Durchlauf korrigiert ihn (siehe docs/DESIGN.md, Qualität).

Länge: `kurz` (eine Bildschirmseite, „Nacht vor der Prüfung“), `normal`, `ausfuehrlich`.

## Bewertungsbogen (für die Handbewertung)
Pro Lernzettel je Kriterium 0–2 Punkte (0 = nein, 1 = teilweise, 2 = ja), Summe max. 14:
1. **Korrekt:** Alle Aussagen stehen im Material, nichts erfunden.
2. **Quellen:** Jeder Abschnitt nennt eine nachprüfbare Quelle.
3. **Knapp:** Passt zur gewählten Länge, kein Fließtext aus dem Material.
4. **Kernbegriffe:** Definitionen sind ein Satz lang und verständlich.
5. **Prüfungsfallen:** Konkrete Verwechslungen oder Fehler, keine Floskeln.
6. **Selbsttest:** 3–6 Fragen, mindestens eine Warum-Frage, Antworten kurz und richtig.
7. **Abrufbar:** Man kann damit lernen, ohne das Material daneben zu haben.

Ab 11 Punkten ist ein Lernzettel brauchbar. Bei Fehlern in Kriterium 1 oder 2 muss der Prompt angepasst werden, egal wie die Summe ausfällt.

Vorlage für das Ergebnis je Beispiel:

| Thema (LF7) | Länge | K1 | K2 | K3 | K4 | K5 | K6 | K7 | Summe | Auffälligkeiten |
|---|---|---|---|---|---|---|---|---|---|---|
| | | | | | | | | | | |

## Darstellung (#160)
Die HTML-Ansicht (`sheet export --format html`) ist an Claude-Artefakte angelehnt: heller Hintergrund, Karte je Abschnitt, farbige Überschriften, hervorgehobene Kernbegriffe (`**fett**`), Quellen als Fußnoten, lesbar auf Desktop und Smartphone (responsiv), beim Drucken schlicht auf A4. Der Stil gilt für alle neu exportierten Lernzettel. Lernkarten und Übungen sind **nicht** Teil dieser Änderung; sie bekommen bei Bedarf einen eigenen Stil in einem eigenen Issue.

## Offen
- 2–3 echte LF7-Lernzettel mit dem Bewertungsbogen von Hand bewerten (braucht Aleks Material und Ollama; kann nicht automatisch erledigt werden).
