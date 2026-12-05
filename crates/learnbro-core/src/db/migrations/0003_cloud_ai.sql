-- 0003: Cloud-KI pro Fach (#34). Standard aus: Material verlässt den Rechner
-- nur, wenn das Fach das ausdrücklich erlaubt.
ALTER TABLE subjects ADD COLUMN cloud_ai INTEGER NOT NULL DEFAULT 0 CHECK (cloud_ai IN (0, 1));
