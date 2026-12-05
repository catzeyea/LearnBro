-- 0004: Embedding-Räume (Abgeleitetes, jederzeit neu berechenbar).
-- Je Embedding-Modell ein Raum mit fester Dimension. Die Vektoren liegen in
-- einer vec0-Tabelle `vec_chunks_<id>` (sqlite-vec), die beim ersten
-- Indexieren angelegt wird, weil die Dimension erst dann bekannt ist.
CREATE TABLE embedding_spaces (
    id         INTEGER PRIMARY KEY,
    model      TEXT NOT NULL UNIQUE,
    dim        INTEGER NOT NULL CHECK (dim > 0),
    created_at INTEGER NOT NULL
) STRICT;
