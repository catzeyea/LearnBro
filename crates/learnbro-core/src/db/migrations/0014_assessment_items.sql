-- 0014: Material, das zu einer Arbeit gehört (#143), z. B. ein Foto der Mitschrift als Text.
-- Das Material selbst ist ein normaler Eintrag (items) des Fachs; hier nur die Zuordnung.
CREATE TABLE assessment_items (
    assessment_id TEXT NOT NULL REFERENCES assessments(id) ON DELETE CASCADE,
    item_id       TEXT NOT NULL REFERENCES items(id) ON DELETE CASCADE,
    PRIMARY KEY (assessment_id, item_id)
) STRICT;
