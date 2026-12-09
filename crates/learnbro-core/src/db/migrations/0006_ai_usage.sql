-- 0006: KI-Verbrauch (#48). Pro Aufruf nur Zähler, nie Inhalte (kein Prompt,
-- keine Antwort, kein Fach). cloud: 0 = lokal (keine Kosten), 1 = Anbieter.
CREATE TABLE ai_usage (
    id            INTEGER PRIMARY KEY,
    ts            INTEGER NOT NULL,
    provider      TEXT NOT NULL,
    model         TEXT NOT NULL,
    purpose       TEXT NOT NULL,
    input_tokens  INTEGER NOT NULL CHECK (input_tokens >= 0),
    output_tokens INTEGER NOT NULL CHECK (output_tokens >= 0),
    cloud         INTEGER NOT NULL CHECK (cloud IN (0, 1))
);
CREATE INDEX ai_usage_ts ON ai_usage (ts);
