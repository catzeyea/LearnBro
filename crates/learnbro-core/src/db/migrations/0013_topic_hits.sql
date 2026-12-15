-- 0013: KI-Themensuche (#129). Abgeleitet und neu erzeugbar: Empfehlungen je Thema einer Arbeit
-- mit mindestens einer Quelle (Chunk), dazu Lücken (Themen ohne passendes Material).
-- Nur `done` ist eine Nutzereingabe (abgehakt) und geht beim Neu-Erzeugen eines Themas verloren.
CREATE TABLE topic_hits (
    id            TEXT PRIMARY KEY,
    assessment_id TEXT NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    topic         TEXT NOT NULL,
    priority      TEXT NOT NULL CHECK (priority IN ('must', 'should', 'could')),
    reason        TEXT NOT NULL,
    done          INTEGER NOT NULL DEFAULT 0,
    model         TEXT NOT NULL DEFAULT 'unbekannt',
    created_at    INTEGER NOT NULL
) STRICT;
CREATE INDEX topic_hits_assessment ON topic_hits(assessment_id, topic);

CREATE TABLE topic_hit_sources (
    hit_id   TEXT NOT NULL REFERENCES topic_hits(id) ON DELETE CASCADE,
    chunk_id TEXT NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
    PRIMARY KEY (hit_id, chunk_id)
) STRICT;

CREATE TABLE topic_gaps (
    assessment_id TEXT NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    topic         TEXT NOT NULL,
    hint          TEXT NOT NULL,
    PRIMARY KEY (assessment_id, topic)
) STRICT;
