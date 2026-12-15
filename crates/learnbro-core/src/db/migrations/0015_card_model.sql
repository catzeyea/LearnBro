-- 0015: Welche KI hat die Karte erzeugt (#142). Bestehende Karten bleiben ohne Angabe ("unbekannt").
ALTER TABLE cards ADD COLUMN generator_model TEXT;
