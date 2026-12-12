-- 0008: Prüfungsergebnisse speichern (#132).
-- Ein Versuch = ein Durchlauf einer Prüfung oder eines Übungsblatts. Das sind
-- Nutzerdaten (nicht neu erzeugbar). Die Antworten gehören zum Versuch.
CREATE TABLE exam_attempts (
    id            TEXT PRIMARY KEY,
    exam_id       TEXT NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    subject_id    TEXT NOT NULL REFERENCES subjects(id),
    finished_at   INTEGER NOT NULL,
    duration_secs INTEGER NOT NULL,
    timed_out     INTEGER NOT NULL DEFAULT 0 CHECK (timed_out IN (0, 1)),
    got           REAL NOT NULL,
    total         REAL NOT NULL,
    grade         INTEGER NOT NULL
) STRICT;
CREATE INDEX exam_attempts_subject ON exam_attempts(subject_id, finished_at);

CREATE TABLE exam_attempt_answers (
    attempt_id  TEXT NOT NULL REFERENCES exam_attempts(id) ON DELETE CASCADE,
    question_id TEXT NOT NULL REFERENCES questions(id),
    answer      TEXT NOT NULL,
    points      REAL NOT NULL,
    max_points  REAL NOT NULL,
    PRIMARY KEY (attempt_id, question_id)
) STRICT;
