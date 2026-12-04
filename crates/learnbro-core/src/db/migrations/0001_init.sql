-- 0001: Grundschema (docs/DESIGN.md, Entitäten)
-- Zeitstempel: Unix-Sekunden (UTC). Enum-Werte: siehe model.rs.
-- STRICT: SQLite prüft die Spaltentypen (https://www.sqlite.org/stricttables.html).

-- ---------- Rohmaterial ----------

CREATE TABLE sources (
    id         TEXT PRIMARY KEY,
    type       TEXT NOT NULL CHECK (type IN ('moodle', 'upload', 'share')),
    base_url   TEXT,
    name       TEXT NOT NULL
) STRICT;

CREATE TABLE subjects (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE
) STRICT;

-- Welche entfernten Objekte zu einem Fach gehören (z.B. Moodle-Kurs-ID).
CREATE TABLE subject_source_refs (
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    source_id  TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
    remote_ref TEXT NOT NULL,
    PRIMARY KEY (subject_id, source_id, remote_ref)
) STRICT;

CREATE TABLE items (
    id              TEXT PRIMARY KEY,
    subject_id      TEXT NOT NULL REFERENCES subjects(id),
    source_id       TEXT NOT NULL REFERENCES sources(id),
    remote_id       TEXT NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('file', 'assignment', 'link', 'text', 'exam')),
    title           TEXT NOT NULL,
    section         TEXT,
    mime            TEXT,
    content_hash    TEXT,
    remote_modified INTEGER,
    status          TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'parsed', 'skipped', 'error')),
    skip_reason     TEXT,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL,
    UNIQUE (source_id, remote_id),
    -- übersprungene Items brauchen einen Grund
    CHECK (status <> 'skipped' OR skip_reason IS NOT NULL)
) STRICT;
CREATE INDEX items_subject ON items(subject_id);

CREATE TABLE chunks (
    id         TEXT PRIMARY KEY,
    item_id    TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    ordinal    INTEGER NOT NULL,
    text       TEXT NOT NULL,
    page_from  INTEGER,
    page_to    INTEGER,
    UNIQUE (item_id, ordinal)
) STRICT;

-- Platz für Embeddings: kommt in einer späteren Migration (sqlite-vec, vec0-Tabelle
-- je Modell), sobald das Embedding-Modell feststeht (Issue #16).

-- ---------- Abgeleitetes (neu erzeugbar) ----------
-- Quell-Verknüpfungen: Chunks dürfen nicht gelöscht werden, solange
-- Abgeleitetes darauf zeigt (Standard-Verhalten NO ACTION). Beim Neu-Parsen
-- wird Abgeleitetes erst als stale markiert bzw. neu erzeugt.

CREATE TABLE questions (
    id              TEXT PRIMARY KEY,
    subject_id      TEXT NOT NULL REFERENCES subjects(id),
    type            TEXT NOT NULL CHECK (type IN ('mc', 'free', 'calc', 'case')),
    prompt          TEXT NOT NULL,
    solution        TEXT NOT NULL,
    points          REAL,
    origin          TEXT NOT NULL CHECK (origin IN ('generated', 'exam-derived')),
    status          TEXT NOT NULL DEFAULT 'ok' CHECK (status IN ('ok', 'flagged', 'rejected')),
    generator_model TEXT,
    stale           INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0, 1)),
    created_at      INTEGER NOT NULL
) STRICT;

CREATE TABLE question_sources (
    question_id TEXT NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    chunk_id    TEXT NOT NULL REFERENCES chunks(id),
    PRIMARY KEY (question_id, chunk_id)
) STRICT;

CREATE TABLE exams (
    id                   TEXT PRIMARY KEY,
    title                TEXT NOT NULL,
    derived_from_item_id TEXT REFERENCES items(id),
    time_limit_minutes   INTEGER,
    created_at           INTEGER NOT NULL
) STRICT;

CREATE TABLE exam_subjects (
    exam_id    TEXT NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    subject_id TEXT NOT NULL REFERENCES subjects(id),
    PRIMARY KEY (exam_id, subject_id)
) STRICT;

CREATE TABLE exam_questions (
    exam_id     TEXT NOT NULL REFERENCES exams(id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    question_id TEXT NOT NULL REFERENCES questions(id),
    PRIMARY KEY (exam_id, position)
) STRICT;

CREATE TABLE cards (
    id         TEXT PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects(id),
    front      TEXT NOT NULL,
    back       TEXT NOT NULL,
    stale      INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0, 1)),
    created_at INTEGER NOT NULL
) STRICT;

CREATE TABLE card_sources (
    card_id  TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    chunk_id TEXT NOT NULL REFERENCES chunks(id),
    PRIMARY KEY (card_id, chunk_id)
) STRICT;

CREATE TABLE study_sheets (
    id              TEXT PRIMARY KEY,
    subject_id      TEXT NOT NULL REFERENCES subjects(id),
    title           TEXT NOT NULL,
    generator_model TEXT,
    stale           INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0, 1)),
    created_at      INTEGER NOT NULL
) STRICT;

CREATE TABLE study_sheet_sections (
    id       TEXT PRIMARY KEY,
    sheet_id TEXT NOT NULL REFERENCES study_sheets(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    heading  TEXT NOT NULL,
    body     TEXT NOT NULL,
    UNIQUE (sheet_id, position)
) STRICT;

CREATE TABLE study_sheet_section_sources (
    section_id TEXT NOT NULL REFERENCES study_sheet_sections(id) ON DELETE CASCADE,
    chunk_id   TEXT NOT NULL REFERENCES chunks(id),
    PRIMARY KEY (section_id, chunk_id)
) STRICT;

-- ---------- Lernen ----------

CREATE TABLE review_states (
    card_id     TEXT PRIMARY KEY REFERENCES cards(id) ON DELETE CASCADE,
    due         INTEGER NOT NULL,
    algo        TEXT NOT NULL,          -- z.B. 'sm2', später 'fsrs'
    algo_state  TEXT NOT NULL,          -- JSON, algorithmusabhängig
    last_review INTEGER
) STRICT;

CREATE TABLE review_logs (
    id          INTEGER PRIMARY KEY,
    card_id     TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
    ts          INTEGER NOT NULL,
    rating      INTEGER NOT NULL,
    answer_text TEXT
) STRICT;
CREATE INDEX review_logs_card ON review_logs(card_id, ts);
