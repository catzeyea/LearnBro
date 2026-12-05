-- 0002: Links (items.url) und ersetzte Chunks (chunks.superseded).
--
-- Ändert sich eine Datei, bekommt ihr Item neue Chunks. Alte Chunks, auf die
-- schon Abgeleitetes (Fragen, Karten, Lernzettel) zeigt, bleiben als
-- `superseded = 1` stehen, damit die Quellenangabe nicht ins Leere zeigt; das
-- Abgeleitete wird `stale`. Dafür gilt die Eindeutigkeit von (item_id, ordinal)
-- nur noch für aktuelle Chunks (Teilindex).
--
-- Die Tabelle wird nach dem Verfahren aus https://www.sqlite.org/lang_altertable.html#otheralter
-- neu angelegt. Der Migrations-Code schaltet dafür foreign_keys aus und prüft
-- vor dem Commit mit `PRAGMA foreign_key_check`.

-- Adresse eines Links (kind = 'link'). Nie mit Token.
ALTER TABLE items ADD COLUMN url TEXT;

CREATE TABLE chunks_new (
    id         TEXT PRIMARY KEY,
    item_id    TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    ordinal    INTEGER NOT NULL,
    text       TEXT NOT NULL,
    page_from  INTEGER,
    page_to    INTEGER,
    superseded INTEGER NOT NULL DEFAULT 0 CHECK (superseded IN (0, 1))
) STRICT;

INSERT INTO chunks_new (id, item_id, ordinal, text, page_from, page_to)
    SELECT id, item_id, ordinal, text, page_from, page_to FROM chunks;

DROP TABLE chunks;
ALTER TABLE chunks_new RENAME TO chunks;

CREATE UNIQUE INDEX chunks_current_ordinal ON chunks(item_id, ordinal) WHERE superseded = 0;
CREATE INDEX chunks_item ON chunks(item_id);
