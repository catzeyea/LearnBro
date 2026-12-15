-- 0012: Fortschritt und Ergebnis einer Arbeit (#130).
-- Nutzereingaben (abgehakte Themen, Note, Notizen), nicht neu erzeugbar.
ALTER TABLE assessments ADD COLUMN done_topics TEXT NOT NULL DEFAULT '[]'; -- JSON-Liste abgehakter Themen
ALTER TABLE assessments ADD COLUMN grade TEXT;                              -- Note/Ergebnis nach der Arbeit
ALTER TABLE assessments ADD COLUMN result_notes TEXT NOT NULL DEFAULT '';
