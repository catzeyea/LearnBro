-- 0009: Arbeiten (Klassenarbeit, Test, Klausur, Zwischen-/Abschlussprüfung) (#127).
-- Nutzereingaben (Themen, Hinweise), nicht neu erzeugbar. Lernplan und Vorschläge
-- hängen später nur über `assessment_id` an und bleiben davon getrennt.
CREATE TABLE assessments (
    id         TEXT PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects(id),
    title      TEXT NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('klassenarbeit', 'test', 'klausur', 'zwischenpruefung', 'abschlusspruefung')),
    due_date   TEXT,                       -- ISO-Datum JJJJ-MM-TT, optional
    topics     TEXT NOT NULL DEFAULT '[]', -- JSON-Liste von Themen
    notes      TEXT NOT NULL DEFAULT '',   -- Freitext, z. B. Hinweise der Lehrkraft
    status     TEXT NOT NULL DEFAULT 'entwurf' CHECK (status IN ('entwurf', 'geplant', 'geschrieben')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX assessments_subject ON assessments(subject_id, due_date);
