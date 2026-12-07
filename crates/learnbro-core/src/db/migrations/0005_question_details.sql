-- 0005: Details für Übungsaufgaben (#22).
-- difficulty: eingestellter Schwierigkeitsgrad.
-- choices:    Antwortmöglichkeiten bei Multiple Choice als JSON
--             ([{"text": "...", "correct": true}, ...]), sonst NULL.
-- check_note: Ergebnis der Prüfung per Code (z.B. Nachrechnung), sonst NULL.
ALTER TABLE questions ADD COLUMN difficulty TEXT CHECK (difficulty IS NULL OR difficulty IN ('easy', 'medium', 'hard'));
ALTER TABLE questions ADD COLUMN choices TEXT;
ALTER TABLE questions ADD COLUMN check_note TEXT;
