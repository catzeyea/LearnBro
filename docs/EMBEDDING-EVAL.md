# Embedding-Modell für deutschen Fachstoff – Testplan & Entscheidung

Status: **Messung steht noch aus** (Ergebnisse unten eintragen, dann Entscheidung festhalten).

## Kandidaten (alle über Ollama)

| Modell | Ollama-Name | Hinweis |
|---|---|---|
| EmbeddingGemma | `embeddinggemma` | Hauptkandidat, klein, mehrsprachig |
| Qwen3-Embedding | `qwen3-embedding` | aktueller Standard im README |
| BGE-M3 | `bge-m3` | mehrsprachig, starke Retrieval-Qualität |

## Testsatz

20 Fragen zu LF7 (aus dem eigenen Lernmaterial). Je Frage wird der Chunk festgehalten, der die Antwort enthält (Item + Chunk-Nr.).

| # | Frage | Erwarteter Chunk |
|---|---|---|
| 1 | _…_ | _Item/Chunk_ |
| … | | |
| 20 | _…_ | _Item/Chunk_ |

## Vorgehen

1. Material zu LF7 importieren.
2. Pro Kandidat: `ollama pull <modell>`, `learnbro ai setup ollama --embed-model <modell>`, neu indexieren.
   Jedes Modell bekommt einen eigenen Embedding-Raum (`embedding_spaces.model`, Tabelle `vec_chunks_<id>`).
3. Alle 20 Fragen suchen lassen; Treffer = erwarteter Chunk unter den Top‑5 (zusätzlich Top‑1 notieren).
4. Ergebnisse eintragen.

## Ergebnisse

| Modell | Dim | Top‑1 | Top‑5 (Trefferquote) | Indexierzeit |
|---|---|---|---|---|
| embeddinggemma | | /20 | /20 | |
| qwen3-embedding | | /20 | /20 | |
| bge-m3 | | /20 | /20 | |

## Entscheidung

_Offen – nach der Messung hier Modell und Begründung eintragen._

## Modellwechsel

Die Modell-ID wird pro Embedding-Raum gespeichert (`embedding_spaces.model`, UNIQUE, mit Dimension). Embeddings sind Abgeleitetes: Bei einem Modellwechsel entsteht ein neuer Raum und die Chunks werden neu berechnet; Rohmaterial bleibt unberührt.
