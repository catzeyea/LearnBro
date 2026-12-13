-- 0011: Quellenart `teams` (Microsoft Teams über Microsoft Graph).
--
-- Die CHECK-Bedingung von `sources.type` lässt sich nicht ändern, deshalb wird
-- die Tabelle nach https://www.sqlite.org/lang_altertable.html#otheralter neu
-- angelegt (Migrations-Code: foreign_keys aus, Prüfung vor dem Commit).

CREATE TABLE sources_new (
    id         TEXT PRIMARY KEY,
    type       TEXT NOT NULL CHECK (type IN ('moodle', 'upload', 'share', 'teams')),
    base_url   TEXT,
    name       TEXT NOT NULL
) STRICT;

INSERT INTO sources_new (id, type, base_url, name)
    SELECT id, type, base_url, name FROM sources;

DROP TABLE sources;
ALTER TABLE sources_new RENAME TO sources;
