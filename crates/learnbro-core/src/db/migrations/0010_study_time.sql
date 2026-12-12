-- 0010: Lernzeit je Sitzung (#144). Nur lokal, nicht im Lernpaket. Die Zeit misst die
-- Oberfläche (aktive Zeit, Pausen werden gekappt); die Karten stehen zusätzlich im ReviewLog.
CREATE TABLE study_sessions (
    id            INTEGER PRIMARY KEY,
    subject_id    TEXT REFERENCES subjects(id) ON DELETE SET NULL,
    started_at    INTEGER NOT NULL,
    duration_secs INTEGER NOT NULL CHECK (duration_secs >= 0),
    cards         INTEGER NOT NULL CHECK (cards >= 0)
) STRICT;
CREATE INDEX study_sessions_started ON study_sessions(started_at);
