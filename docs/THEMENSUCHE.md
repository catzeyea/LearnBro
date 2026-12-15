# KI-Themensuche (Issue #129)

Die KI sucht zu den Themen und Hinweisen einer Arbeit die besten Stellen im Fachmaterial. Modul: `crates/learnbro-core/src/studyplan.rs`, Speicher: `db/topic_hits.rs` (Migration 0013).

## Ablauf
1. Je Thema die passendsten Chunks über die Embeddings (`rag::retrieve`, 6 je Thema, Duplikate zusammengefasst). Themen ohne Treffer werden direkt als Lücke gemeldet.
2. Entwurf: Das Modell bekommt Themen, Hinweise und die nummerierten Quellen und antwortet als JSON.
3. Prüfung per Code: Thema muss aus der Liste stammen, Priorität `must|should|could`, Begründung nicht leer, mindestens eine gültige Quellennummer.
4. Kritik (Kritik-KI wählbar): Quellen tragen die Aussage, Begründung gedeckt, Priorität plausibel.
5. Bei Problemen eine Überarbeitung. Danach fliegen Empfehlungen ohne gültige Quelle raus (CLAUDE.md: ohne Quelle wird nichts gespeichert).
6. Themen ohne belegte Empfehlung werden als Lücke gespeichert („Dazu fehlt Material“).

## Ausgabeformat (JSON)
```json
{"recommendations": [
  {"topic": "TCP", "sources": [2, 5], "priority": "must", "reason": "Lehrkraft nannte es"}
]}
```

## System-Prompt (Entwurf und Überarbeitung)
Eine Arbeit steht an. Du bekommst deren Themen, Hinweise und nummerierte Quellen aus dem Fachmaterial. Wähle je Thema die besten Stellen zum Lernen aus. `topic` ist genau eines der genannten Themen. `sources` nennt die Nummern der tragenden Quellen (mindestens eine). `priority`: must = in den Hinweisen der Lehrkraft oder zentral, should = wichtig, could = vertiefend. `reason`: ein Satz, nur was Quellen oder Hinweise hergeben. Hat ein Thema keine passende Quelle, keine Empfehlung dazu.

## Speicherung
Abgeleitet und neu erzeugbar: `topic_hits` (+ `topic_hit_sources`, `topic_gaps`) hängen an der Arbeit. Neu suchen ersetzt nur die gesuchten Themen. Nutzereingabe ist allein das Abhaken (`done`) und geht für ein neu gesuchtes Thema verloren. Jede Empfehlung merkt sich die erzeugende KI (`model`).

## Nutzung
CLI: `learnbro arbeit search NR [--topic T] [--ai ...]`, `learnbro arbeit spots NR`. App: Arbeiten → „Das solltest du lernen“.
