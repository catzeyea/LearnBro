//! Vektorsuche über sqlite-vec (https://alexgarcia.xyz/sqlite-vec/).
//!
//! Je Embedding-Modell eine vec0-Tabelle:
//! `vec_chunks_<id>(subject_id text partition key, embedding float[DIM]
//! distance_metric=cosine, +chunk_id text)`.
//! - `subject_id` als Partitionsschlüssel: Suche nur innerhalb eines Fachs.
//! - `+chunk_id` als Hilfsspalte (wird nur gespeichert, nicht gefiltert).
//! - KNN: `WHERE embedding MATCH ? AND k = ? AND subject_id = ?`.
//!
//! Embeddings sind Abgeleitetes: [`Db::sync_embeddings`] entfernt Vektoren
//! zu gelöschten oder ersetzten Chunks und meldet, welche fehlen.

use rusqlite::{params, OptionalExtension};

use super::{now, Db};
use crate::error::{Error, Result};
use crate::model::Chunk;

/// Ein Embedding-Raum (Modell + Dimension).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingSpace {
    pub id: i64,
    pub model: String,
    pub dim: usize,
}

impl EmbeddingSpace {
    fn table(&self) -> String {
        // id ist eine Ganzzahl aus der DB → sicher im Tabellennamen.
        format!("vec_chunks_{}", self.id)
    }
}

/// Treffer der Vektorsuche.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub chunk: Chunk,
    /// Titel des Items (z.B. Dateiname).
    pub item_title: String,
    /// Kosinus-Abstand (0 = gleich, 2 = entgegengesetzt).
    pub distance: f64,
}

fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

impl Db {
    /// Raum für `model` laden oder mit Dimension `dim` anlegen.
    pub fn embedding_space(&self, model: &str, dim: usize) -> Result<EmbeddingSpace> {
        if let Some(s) = self.find_embedding_space(model)? {
            if s.dim != dim {
                return Err(Error::InvalidInput(format!(
                    "Modell {model} lieferte {dim} Dimensionen, gespeichert sind {} – Index mit --rebuild neu anlegen",
                    s.dim
                )));
            }
            return Ok(s);
        }
        self.conn.execute(
            "INSERT INTO embedding_spaces (model, dim, created_at) VALUES (?1, ?2, ?3)",
            params![model, dim as i64, now()],
        )?;
        let s = EmbeddingSpace {
            id: self.conn.last_insert_rowid(),
            model: model.to_string(),
            dim,
        };
        self.conn.execute_batch(&format!(
            "CREATE VIRTUAL TABLE {} USING vec0(
                subject_id text partition key,
                embedding float[{dim}] distance_metric=cosine,
                +chunk_id text
            );",
            s.table()
        ))?;
        Ok(s)
    }

    pub fn find_embedding_space(&self, model: &str) -> Result<Option<EmbeddingSpace>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, model, dim FROM embedding_spaces WHERE model = ?1",
                [model],
                |r| {
                    Ok(EmbeddingSpace {
                        id: r.get(0)?,
                        model: r.get(1)?,
                        dim: r.get::<_, i64>(2)? as usize,
                    })
                },
            )
            .optional()?)
    }

    /// Löscht einen Raum samt Vektoren (für `--rebuild`).
    pub fn drop_embedding_space(&self, space: &EmbeddingSpace) -> Result<()> {
        self.conn
            .execute_batch(&format!("DROP TABLE IF EXISTS {};", space.table()))?;
        self.conn
            .execute("DELETE FROM embedding_spaces WHERE id = ?1", [space.id])?;
        Ok(())
    }

    /// Gleicht die Vektoren eines Fachs mit den aktuellen Chunks ab: entfernt
    /// überzählige und gibt die Chunks zurück, denen noch ein Vektor fehlt.
    pub fn sync_embeddings(&self, space: &EmbeddingSpace, subject_id: &str) -> Result<Vec<Chunk>> {
        let table = space.table();
        let stale: Vec<i64> = {
            let mut st = self.conn.prepare(&format!(
                "SELECT v.rowid FROM {table} v
                 WHERE v.subject_id = ?1 AND NOT EXISTS (
                    SELECT 1 FROM chunks c JOIN items i ON i.id = c.item_id
                    WHERE c.id = v.chunk_id AND c.superseded = 0 AND i.subject_id = ?1)"
            ))?;
            let rows = st.query_map([subject_id], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for rowid in stale {
            self.conn
                .execute(&format!("DELETE FROM {table} WHERE rowid = ?1"), [rowid])?;
        }
        let mut st = self.conn.prepare(&format!(
            "SELECT c.id, c.item_id, c.ordinal, c.text, c.page_from, c.page_to
             FROM chunks c JOIN items i ON i.id = c.item_id
             WHERE i.subject_id = ?1 AND c.superseded = 0
               AND c.id NOT IN (SELECT chunk_id FROM {table} WHERE subject_id = ?1)
             ORDER BY c.item_id, c.ordinal"
        ))?;
        let rows = st.query_map([subject_id], |r| {
            Ok(Chunk {
                id: r.get(0)?,
                item_id: r.get(1)?,
                ordinal: r.get(2)?,
                text: r.get(3)?,
                page_from: r.get(4)?,
                page_to: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Speichert Vektoren für Chunks eines Fachs.
    pub fn insert_embeddings(
        &mut self,
        space: &EmbeddingSpace,
        subject_id: &str,
        items: &[(String, Vec<f32>)],
    ) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare(&format!(
                "INSERT INTO {} (subject_id, embedding, chunk_id) VALUES (?1, ?2, ?3)",
                space.table()
            ))?;
            for (chunk_id, v) in items {
                if v.len() != space.dim {
                    return Err(Error::InvalidInput(format!(
                        "Vektor hat {} statt {} Dimensionen",
                        v.len(),
                        space.dim
                    )));
                }
                st.execute(params![subject_id, to_blob(v), chunk_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Anzahl Vektoren eines Fachs.
    pub fn count_embeddings(&self, space: &EmbeddingSpace, subject_id: &str) -> Result<usize> {
        Ok(self.conn.query_row(
            &format!(
                "SELECT count(*) FROM {} WHERE subject_id = ?1",
                space.table()
            ),
            [subject_id],
            |r| r.get::<_, i64>(0),
        )? as usize)
    }

    /// Die `k` ähnlichsten aktuellen Chunks eines Fachs.
    pub fn search(
        &self,
        space: &EmbeddingSpace,
        subject_id: &str,
        query: &[f32],
        k: usize,
    ) -> Result<Vec<Hit>> {
        if query.len() != space.dim {
            return Err(Error::InvalidInput(
                "Suchvektor hat falsche Dimension".into(),
            ));
        }
        let mut st = self.conn.prepare(&format!(
            "WITH knn AS MATERIALIZED (
                SELECT chunk_id, distance FROM {}
                WHERE embedding MATCH ?1 AND k = ?2 AND subject_id = ?3
             )
             SELECT c.id, c.item_id, c.ordinal, c.text, c.page_from, c.page_to, i.title, knn.distance
             FROM knn JOIN chunks c ON c.id = knn.chunk_id JOIN items i ON i.id = c.item_id
             WHERE c.superseded = 0
             ORDER BY knn.distance",
            space.table()
        ))?;
        let rows = st.query_map(params![to_blob(query), k as i64, subject_id], |r| {
            Ok(Hit {
                chunk: Chunk {
                    id: r.get(0)?,
                    item_id: r.get(1)?,
                    ordinal: r.get(2)?,
                    text: r.get(3)?,
                    page_from: r.get(4)?,
                    page_to: r.get(5)?,
                },
                item_title: r.get(6)?,
                distance: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
