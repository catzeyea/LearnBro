-- 0017: Rückmeldung „Welche KI war besser?“ bei der Zweiten Meinung (#137).
-- Nutzereingabe, nur lokal gespeichert. Daraus entsteht später die Empfehlung „für Fragen reicht lokal“.
CREATE TABLE opinion_feedback (
    id         TEXT PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    purpose    TEXT NOT NULL,   -- z. B. chat
    model_a    TEXT NOT NULL,   -- Anzeigename der ersten KI
    model_b    TEXT NOT NULL,   -- Anzeigename der zweiten KI
    better     TEXT NOT NULL CHECK (better IN ('a', 'b', 'same')),
    created_at INTEGER NOT NULL
) STRICT;
