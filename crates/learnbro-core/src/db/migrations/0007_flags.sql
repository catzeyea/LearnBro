-- 0007: „Fehlerhaft“-Meldungen (#24).
-- Karten und Lernzettel-Abschnitte bekommen einen Status wie Aufgaben
-- (questions.status). `flagged` = vom Nutzer gemeldet, wird nicht mehr abgefragt.
-- flags hält Grund und Zeitpunkt jeder Meldung (auch nach dem Zurücknehmen).
ALTER TABLE cards ADD COLUMN status TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'flagged'));
ALTER TABLE study_sheet_sections ADD COLUMN status TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'flagged'));

CREATE TABLE flags (
    id         INTEGER PRIMARY KEY,
    kind       TEXT NOT NULL CHECK (kind IN ('question', 'card', 'section')),
    target_id  TEXT NOT NULL,
    reason     TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    cleared_at INTEGER
) STRICT;
CREATE INDEX flags_target ON flags(kind, target_id);
