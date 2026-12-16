//! Repository-Schicht: Anlegen, Laden, Auflisten, Status ändern.
//!
//! Invariante „keine Quelle, kein Abgeleitetes“: Fragen, Karten und
//! Lernzettel-Abschnitte werden zusammen mit ihren Quell-Verknüpfungen in
//! *einer* Transaktion gespeichert, und leere Quellenlisten werden vorher
//! abgelehnt. In SQLite selbst lässt sich „mindestens eine Zeile in einer
//! anderen Tabelle“ nicht als Constraint ausdrücken, deshalb sitzt die
//! Prüfung hier. Andere Schreibwege auf diese Tabellen gibt es nicht.

use rusqlite::{params, OptionalExtension, Row, Transaction};

use super::{now, Db};
use crate::error::{Error, Result};
use crate::ids;
use crate::model::*;

fn require_sources(what: &str, ids: &[String]) -> Result<()> {
    if ids.is_empty() {
        return Err(Error::MissingSource(what.to_string()));
    }
    Ok(())
}

fn link_sources(
    tx: &Transaction<'_>,
    table: &str,
    col: &str,
    id: &str,
    chunks: &[String],
) -> Result<()> {
    // table/col sind feste Strings aus diesem Modul, keine Nutzereingabe.
    let sql = format!("INSERT INTO {table} ({col}, chunk_id) VALUES (?1, ?2)");
    let mut stmt = tx.prepare(&sql)?;
    for c in chunks {
        stmt.execute(params![id, c])?;
    }
    Ok(())
}

fn load_sources(db: &Db, table: &str, col: &str, id: &str) -> Result<Vec<String>> {
    let sql = format!("SELECT chunk_id FROM {table} WHERE {col} = ?1 ORDER BY chunk_id");
    let mut stmt = db.conn.prepare(&sql)?;
    let rows = stmt.query_map([id], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn insert_question_tx(tx: &Transaction<'_>, q: &Question) -> Result<()> {
    let choices = if q.choices.is_empty() {
        None
    } else {
        Some(
            serde_json::to_string(&q.choices)
                .map_err(|e| Error::InvalidInput(format!("Antwortmöglichkeiten: {e}")))?,
        )
    };
    tx.execute(
        "INSERT INTO questions (id, subject_id, type, prompt, solution, points, origin, status,
                                generator_model, difficulty, choices, check_note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            q.id,
            q.subject_id,
            q.question_type,
            q.prompt,
            q.solution,
            q.points,
            q.origin,
            q.status,
            q.generator_model,
            q.difficulty,
            choices,
            q.check_note,
            now()
        ],
    )?;
    link_sources(
        tx,
        "question_sources",
        "question_id",
        &q.id,
        &q.source_chunk_ids,
    )
}

const ITEM_COLS: &str = "id, subject_id, source_id, remote_id, kind, title, section, mime, \
                         content_hash, remote_modified, status, skip_reason, url";

fn item_from_row(r: &Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        source_id: r.get(2)?,
        remote_id: r.get(3)?,
        kind: r.get(4)?,
        title: r.get(5)?,
        section: r.get(6)?,
        mime: r.get(7)?,
        content_hash: r.get(8)?,
        remote_modified: r.get(9)?,
        status: r.get(10)?,
        skip_reason: r.get(11)?,
        url: r.get(12)?,
    })
}

/// Daten für ein neues oder aktualisiertes Item (ID wird berechnet).
#[derive(Debug, Clone)]
pub struct NewItem {
    pub subject_id: String,
    pub source_id: String,
    pub remote_id: String,
    pub kind: ItemKind,
    pub title: String,
    pub section: Option<String>,
    pub mime: Option<String>,
    pub content_hash: Option<String>,
    pub remote_modified: Option<i64>,
    /// Adresse bei `kind = link` (nie mit Token).
    pub url: Option<String>,
}

/// Chunk ohne ID (wird beim Speichern vergeben).
#[derive(Debug, Clone)]
pub struct NewChunk {
    pub text: String,
    pub page_from: Option<i64>,
    pub page_to: Option<i64>,
}

impl Db {
    // ---------- Sources & Subjects ----------

    /// Legt eine Quelle an oder aktualisiert sie (gleiche ID).
    pub fn upsert_source(&self, s: &Source) -> Result<()> {
        if let Some(url) = &s.base_url {
            if url.contains("token=") {
                return Err(Error::InvalidInput(
                    "base_url darf keinen Token enthalten".into(),
                ));
            }
        }
        self.conn.execute(
            "INSERT INTO sources (id, type, base_url, name) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET type = excluded.type, base_url = excluded.base_url, name = excluded.name",
            params![s.id, s.source_type, s.base_url, s.name],
        )?;
        Ok(())
    }

    /// Lädt eine Quelle.
    pub fn get_source(&self, id: &str) -> Result<Option<Source>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, type, base_url, name FROM sources WHERE id = ?1",
                [id],
                |r| {
                    Ok(Source {
                        id: r.get(0)?,
                        source_type: r.get(1)?,
                        base_url: r.get(2)?,
                        name: r.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// Legt ein Fach an. Der Name muss eindeutig sein.
    pub fn create_subject(&self, name: &str) -> Result<Subject> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::InvalidInput("Fachname ist leer".into()));
        }
        let s = Subject {
            id: ids::new_id("sub"),
            name: name.to_string(),
        };
        self.conn.execute(
            "INSERT INTO subjects (id, name) VALUES (?1, ?2)",
            params![s.id, s.name],
        )?;
        Ok(s)
    }

    /// Benennt ein Fach um. Der neue Name muss eindeutig und nicht leer sein.
    pub fn rename_subject(&self, id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::InvalidInput("Fachname ist leer".into()));
        }
        let n = match self.conn.execute(
            "UPDATE subjects SET name = ?2 WHERE id = ?1",
            params![id, name],
        ) {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Err(Error::InvalidInput(format!(
                    "Ein Fach „{name}“ gibt es schon"
                )));
            }
            other => other?,
        };
        if n == 0 {
            return Err(Error::NotFound(format!("Fach {id}")));
        }
        Ok(())
    }

    /// Löscht ein Fach, aber nur ein leeres (ohne Material, Karten, Aufgaben, Lernzettel).
    /// Sonst Fehler mit Erklärung; Daten werden nie stillschweigend mitgelöscht.
    pub fn delete_subject(&self, id: &str) -> Result<()> {
        match self
            .conn
            .execute("DELETE FROM subjects WHERE id = ?1", [id])
        {
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(Error::InvalidInput(
                    "Das Fach hat noch Material, Karten, Aufgaben oder Lernzettel und kann nicht gelöscht werden".into(),
                ))
            }
            Err(e) => Err(e.into()),
            Ok(0) => Err(Error::NotFound(format!("Fach {id}"))),
            Ok(_) => Ok(()),
        }
    }

    /// Sucht ein Fach nach Namen.
    pub fn subject_by_name(&self, name: &str) -> Result<Option<Subject>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, name FROM subjects WHERE name = ?1",
                [name.trim()],
                |r| {
                    Ok(Subject {
                        id: r.get(0)?,
                        name: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Alle Fächer, alphabetisch.
    pub fn list_subjects(&self) -> Result<Vec<Subject>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM subjects ORDER BY name")?;
        let rows = stmt.query_map([], |r| {
            Ok(Subject {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Darf Material dieses Fachs an Cloud-KI gehen? Standard: nein (#34).
    pub fn cloud_ai_allowed(&self, subject_id: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT cloud_ai FROM subjects WHERE id = ?1",
                [subject_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .map(|v| v == 1)
            .ok_or_else(|| Error::NotFound(format!("Fach {subject_id}")))
    }

    /// Cloud-KI für ein Fach erlauben oder verbieten.
    pub fn set_cloud_ai(&self, subject_id: &str, allowed: bool) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE subjects SET cloud_ai = ?2 WHERE id = ?1",
            params![subject_id, allowed as i64],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("Fach {subject_id}")));
        }
        Ok(())
    }

    /// Verknüpft ein Fach mit einem entfernten Objekt (z.B. Moodle-Kurs-ID).
    pub fn add_subject_ref(
        &self,
        subject_id: &str,
        source_id: &str,
        remote_ref: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO subject_source_refs (subject_id, source_id, remote_ref) VALUES (?1, ?2, ?3)",
            params![subject_id, source_id, remote_ref],
        )?;
        Ok(())
    }

    /// Verknüpfungen eines Fachs mit Quellen: (Quell-ID, entfernte Referenz,
    /// z.B. Moodle-Kurs-ID).
    pub fn subject_refs(&self, subject_id: &str) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare(
            "SELECT source_id, remote_ref FROM subject_source_refs WHERE subject_id = ?1
             ORDER BY source_id, remote_ref",
        )?;
        let rows = st.query_map([subject_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ---------- Items ----------

    /// Legt ein Item an oder aktualisiert es. Die ID ist deterministisch,
    /// ein erneuter Import trifft also dasselbe Item. Der Status bleibt beim
    /// Update unverändert; dafür gibt es [`Db::set_item_status`].
    pub fn upsert_item(&self, n: &NewItem) -> Result<Item> {
        let id = ids::item_id(&n.source_id, &n.remote_id);
        let t = now();
        self.conn.execute(
            "INSERT INTO items (id, subject_id, source_id, remote_id, kind, title, section, mime,
                                content_hash, remote_modified, status, url, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'new', ?11, ?12, ?12)
             ON CONFLICT(id) DO UPDATE SET
                subject_id = excluded.subject_id, kind = excluded.kind, title = excluded.title,
                section = excluded.section, mime = excluded.mime, content_hash = excluded.content_hash,
                remote_modified = excluded.remote_modified, url = excluded.url,
                updated_at = excluded.updated_at",
            params![
                id, n.subject_id, n.source_id, n.remote_id, n.kind, n.title, n.section, n.mime,
                n.content_hash, n.remote_modified, n.url, t
            ],
        )?;
        self.get_item(&id)?
            .ok_or_else(|| Error::NotFound(format!("Item {id}")))
    }

    /// Lädt ein Item.
    pub fn get_item(&self, id: &str) -> Result<Option<Item>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {ITEM_COLS} FROM items WHERE id = ?1"),
                [id],
                item_from_row,
            )
            .optional()?)
    }

    /// Alle Items eines Fachs (nach Abschnitt und Titel sortiert).
    pub fn list_items(&self, subject_id: &str) -> Result<Vec<Item>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {ITEM_COLS} FROM items WHERE subject_id = ?1 ORDER BY section, title"
        ))?;
        let rows = stmt.query_map([subject_id], item_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Setzt den Status. `skipped` braucht einen Grund.
    pub fn set_item_status(
        &self,
        id: &str,
        status: ItemStatus,
        reason: Option<&str>,
    ) -> Result<()> {
        if status == ItemStatus::Skipped && reason.is_none() {
            return Err(Error::InvalidInput("skipped braucht einen Grund".into()));
        }
        let n = self.conn.execute(
            "UPDATE items SET status = ?2, skip_reason = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, status, reason, now()],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("Item {id}")));
        }
        Ok(())
    }

    // ---------- Chunks ----------

    /// Ersetzt die Chunks eines Items (z.B. nach erneutem Parsen).
    ///
    /// Alte Chunks ohne Abgeleitetes werden gelöscht. Alte Chunks, auf die
    /// Fragen, Karten oder Lernzettel-Abschnitte zeigen, bleiben als
    /// `superseded` stehen (die Quellenangabe bleibt lesbar), und das
    /// Abgeleitete wird als `stale` markiert. Gibt die neuen Chunks und die
    /// Zahl der stale markierten Datensätze zurück.
    pub fn replace_chunks(
        &mut self,
        item_id: &str,
        chunks: &[NewChunk],
    ) -> Result<(Vec<Chunk>, usize)> {
        let tx = self.conn.transaction()?;
        let mut stale = 0;
        // Tabellen sind feste Strings aus diesem Modul, keine Nutzereingabe.
        for (table, sources, col) in [
            ("questions", "question_sources", "question_id"),
            ("cards", "card_sources", "card_id"),
        ] {
            stale += tx.execute(
                &format!(
                    "UPDATE {table} SET stale = 1 WHERE stale = 0 AND id IN (
                        SELECT s.{col} FROM {sources} s JOIN chunks c ON c.id = s.chunk_id
                        WHERE c.item_id = ?1 AND c.superseded = 0)"
                ),
                [item_id],
            )?;
        }
        stale += tx.execute(
            "UPDATE study_sheets SET stale = 1 WHERE stale = 0 AND id IN (
                SELECT sec.sheet_id FROM study_sheet_sections sec
                JOIN study_sheet_section_sources s ON s.section_id = sec.id
                JOIN chunks c ON c.id = s.chunk_id
                WHERE c.item_id = ?1 AND c.superseded = 0)",
            [item_id],
        )?;
        tx.execute(
            "UPDATE chunks SET superseded = 1 WHERE item_id = ?1 AND superseded = 0 AND (
                id IN (SELECT chunk_id FROM question_sources)
                OR id IN (SELECT chunk_id FROM card_sources)
                OR id IN (SELECT chunk_id FROM study_sheet_section_sources))",
            [item_id],
        )?;
        tx.execute(
            "DELETE FROM chunks WHERE item_id = ?1 AND superseded = 0",
            [item_id],
        )?;
        let mut out = Vec::with_capacity(chunks.len());
        {
            let mut stmt = tx.prepare(
                "INSERT INTO chunks (id, item_id, ordinal, text, page_from, page_to) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (i, c) in chunks.iter().enumerate() {
                let ch = Chunk {
                    id: ids::new_id("chk"),
                    item_id: item_id.to_string(),
                    ordinal: i as i64,
                    text: c.text.clone(),
                    page_from: c.page_from,
                    page_to: c.page_to,
                };
                stmt.execute(params![
                    ch.id,
                    ch.item_id,
                    ch.ordinal,
                    ch.text,
                    ch.page_from,
                    ch.page_to
                ])?;
                out.push(ch);
            }
        }
        tx.commit()?;
        Ok((out, stale))
    }

    /// Aktuelle Chunks eines Items in Reihenfolge (ohne `superseded`).
    pub fn list_chunks(&self, item_id: &str) -> Result<Vec<Chunk>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, item_id, ordinal, text, page_from, page_to FROM chunks
             WHERE item_id = ?1 AND superseded = 0 ORDER BY ordinal",
        )?;
        let rows = stmt.query_map([item_id], |r| {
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

    /// Ein Chunk (auch ersetzte) samt Titel seines Items.
    pub fn chunk_with_title(&self, chunk_id: &str) -> Result<Option<(Chunk, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT c.id, c.item_id, c.ordinal, c.text, c.page_from, c.page_to, i.title
                 FROM chunks c JOIN items i ON i.id = c.item_id WHERE c.id = ?1",
                [chunk_id],
                |r| {
                    Ok((
                        Chunk {
                            id: r.get(0)?,
                            item_id: r.get(1)?,
                            ordinal: r.get(2)?,
                            text: r.get(3)?,
                            page_from: r.get(4)?,
                            page_to: r.get(5)?,
                        },
                        r.get(6)?,
                    ))
                },
            )
            .optional()?)
    }

    // ---------- Questions ----------

    /// Speichert eine Frage samt Quellen. Ohne Quelle: Fehler, nichts gespeichert.
    pub fn insert_question(&mut self, q: &Question) -> Result<()> {
        require_sources("Frage", &q.source_chunk_ids)?;
        let tx = self.conn.transaction()?;
        insert_question_tx(&tx, q)?;
        tx.commit()?;
        Ok(())
    }

    /// Lädt eine Frage samt Quellen.
    pub fn get_question(&self, id: &str) -> Result<Option<Question>> {
        let q = self
            .conn
            .query_row(
                "SELECT id, subject_id, type, prompt, solution, points, origin, status, generator_model,
                        difficulty, choices, check_note
                 FROM questions WHERE id = ?1",
                [id],
                |r| {
                    let choices: Option<String> = r.get(10)?;
                    Ok((
                        Question {
                            id: r.get(0)?,
                            subject_id: r.get(1)?,
                            question_type: r.get(2)?,
                            prompt: r.get(3)?,
                            solution: r.get(4)?,
                            points: r.get(5)?,
                            origin: r.get(6)?,
                            status: r.get(7)?,
                            generator_model: r.get(8)?,
                            difficulty: r.get(9)?,
                            choices: Vec::new(),
                            check_note: r.get(11)?,
                            source_chunk_ids: Vec::new(),
                        },
                        choices,
                    ))
                },
            )
            .optional()?;
        match q {
            Some((mut q, choices)) => {
                if let Some(json) = choices {
                    q.choices = serde_json::from_str(&json).map_err(|e| {
                        Error::InvalidInput(format!("Antwortmöglichkeiten von {}: {e}", q.id))
                    })?;
                }
                q.source_chunk_ids = load_sources(self, "question_sources", "question_id", &q.id)?;
                Ok(Some(q))
            }
            None => Ok(None),
        }
    }

    // ---------- Exams / Übungsblätter ----------

    /// Speichert ein Übungsblatt (bzw. eine Prüfung) samt seinen Aufgaben in
    /// einer Transaktion. Jede Aufgabe braucht eine Quelle, sonst wird nichts
    /// gespeichert. `exam.question_ids` wird aus `questions` übernommen.
    pub fn insert_exam_with_questions(
        &mut self,
        exam: &Exam,
        questions: &[Question],
    ) -> Result<()> {
        if questions.is_empty() {
            return Err(Error::InvalidInput("Übungsblatt ohne Aufgaben".into()));
        }
        if exam.subject_ids.is_empty() {
            return Err(Error::InvalidInput("Übungsblatt ohne Fach".into()));
        }
        for (i, q) in questions.iter().enumerate() {
            require_sources(&format!("Aufgabe {}", i + 1), &q.source_chunk_ids)?;
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO exams (id, title, derived_from_item_id, time_limit_minutes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                exam.id,
                exam.title,
                exam.derived_from_item_id,
                exam.time_limit_minutes,
                now()
            ],
        )?;
        for sid in &exam.subject_ids {
            tx.execute(
                "INSERT INTO exam_subjects (exam_id, subject_id) VALUES (?1, ?2)",
                params![exam.id, sid],
            )?;
        }
        for (pos, q) in questions.iter().enumerate() {
            insert_question_tx(&tx, q)?;
            tx.execute(
                "INSERT INTO exam_questions (exam_id, position, question_id) VALUES (?1, ?2, ?3)",
                params![exam.id, pos as i64, q.id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Übungsblätter eines Fachs, neueste zuerst.
    pub fn list_exams(&self, subject_id: &str) -> Result<Vec<ExamSummary>> {
        let mut st = self.conn.prepare(
            "SELECT e.id, e.title, e.created_at,
                    (SELECT count(*) FROM exam_questions eq WHERE eq.exam_id = e.id),
                    EXISTS (SELECT 1 FROM exam_questions eq JOIN questions q ON q.id = eq.question_id
                            WHERE eq.exam_id = e.id AND q.stale = 1)
             FROM exams e JOIN exam_subjects es ON es.exam_id = e.id
             WHERE es.subject_id = ?1
             ORDER BY e.created_at DESC, e.rowid DESC",
        )?;
        let rows = st.query_map([subject_id], |r| {
            Ok(ExamSummary {
                id: r.get(0)?,
                title: r.get(1)?,
                created_at: r.get(2)?,
                questions: r.get(3)?,
                stale: r.get::<_, i64>(4)? == 1,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Setzt den Titel eines Übungsblatts (z. B. „Quiz: Subnetting“).
    pub fn set_exam_title(&mut self, id: &str, title: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE exams SET title = ?2 WHERE id = ?1",
            params![id, title],
        )?;
        if n == 0 {
            return Err(Error::NotFound("Prüfung".into()));
        }
        Ok(())
    }

    /// Lädt ein Übungsblatt (Aufgaben-IDs in Reihenfolge).
    pub fn get_exam(&self, id: &str) -> Result<Option<Exam>> {
        let head = self
            .conn
            .query_row(
                "SELECT id, title, derived_from_item_id, time_limit_minutes FROM exams WHERE id = ?1",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((id, title, derived_from_item_id, time_limit_minutes)) = head else {
            return Ok(None);
        };
        let mut st = self.conn.prepare(
            "SELECT subject_id FROM exam_subjects WHERE exam_id = ?1 ORDER BY subject_id",
        )?;
        let subject_ids = st
            .query_map([&id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = self.conn.prepare(
            "SELECT question_id FROM exam_questions WHERE exam_id = ?1 ORDER BY position",
        )?;
        let question_ids = st
            .query_map([&id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(Exam {
            id,
            title,
            subject_ids,
            derived_from_item_id,
            time_limit_minutes,
            question_ids,
        }))
    }

    // ---------- Cards ----------

    /// Speichert eine Karte samt Quellen. Ohne Quelle: Fehler.
    pub fn insert_card(&mut self, c: &Card) -> Result<()> {
        require_sources("Karte", &c.source_chunk_ids)?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO cards (id, subject_id, front, back, generator_model, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![c.id, c.subject_id, c.front, c.back, c.generator_model, now()],
        )?;
        link_sources(&tx, "card_sources", "card_id", &c.id, &c.source_chunk_ids)?;
        tx.commit()?;
        Ok(())
    }

    /// Löscht Karten, die noch nie gelernt wurden (kein Eintrag im Lernprotokoll).
    /// Quellen, Meldungen und Lernstand gehen per Kaskade mit. Gibt die Zahl gelöschter Karten zurück;
    /// gelernte Karten bleiben stehen.
    pub fn delete_unreviewed_cards(&mut self, ids: &[String]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut n = 0;
        for id in ids {
            n += tx.execute(
                "DELETE FROM cards WHERE id = ?1
                 AND NOT EXISTS (SELECT 1 FROM review_logs WHERE card_id = ?1)",
                [id],
            )?;
        }
        tx.commit()?;
        Ok(n)
    }

    /// Löscht einen Lernzettel samt Abschnitten und Quellen.
    pub fn delete_study_sheet(&self, id: &str) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM study_sheets WHERE id = ?1", [id])?
            > 0)
    }

    /// Ändert Vorder- und Rückseite einer Karte (Tippfehler korrigieren). Quellen bleiben.
    pub fn update_card_text(&mut self, id: &str, front: &str, back: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE cards SET front = ?2, back = ?3 WHERE id = ?1",
            rusqlite::params![id, front, back],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("Karte {id}")));
        }
        Ok(())
    }

    /// Lädt eine Karte samt Quellen.
    pub fn get_card(&self, id: &str) -> Result<Option<Card>> {
        let c = self
            .conn
            .query_row(
                "SELECT id, subject_id, front, back, generator_model FROM cards WHERE id = ?1",
                [id],
                |r| {
                    Ok(Card {
                        id: r.get(0)?,
                        subject_id: r.get(1)?,
                        front: r.get(2)?,
                        back: r.get(3)?,
                        generator_model: r.get(4)?,
                        source_chunk_ids: Vec::new(),
                    })
                },
            )
            .optional()?;
        match c {
            Some(mut c) => {
                c.source_chunk_ids = load_sources(self, "card_sources", "card_id", &c.id)?;
                Ok(Some(c))
            }
            None => Ok(None),
        }
    }

    /// Alle Karten eines Fachs (älteste zuerst), samt Quellen.
    pub fn list_cards(&self, subject_id: &str) -> Result<Vec<Card>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM cards WHERE subject_id = ?1 ORDER BY created_at, rowid")?;
        let ids: Vec<String> = stmt
            .query_map([subject_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(c) = self.get_card(&id)? {
                out.push(c);
            }
        }
        Ok(out)
    }

    // ---------- Study sheets ----------

    /// Speichert einen Lernzettel. Jeder Abschnitt braucht eine Quelle,
    /// sonst wird der ganze Lernzettel abgelehnt.
    pub fn insert_study_sheet(&mut self, s: &StudySheet) -> Result<()> {
        if s.sections.is_empty() {
            return Err(Error::InvalidInput("Lernzettel ohne Abschnitte".into()));
        }
        for sec in &s.sections {
            require_sources(
                &format!("Lernzettel-Abschnitt „{}“", sec.heading),
                &sec.source_chunk_ids,
            )?;
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO study_sheets (id, subject_id, title, generator_model, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.id, s.subject_id, s.title, s.generator_model, now()],
        )?;
        for (pos, sec) in s.sections.iter().enumerate() {
            let sec_id = ids::new_id("sec");
            tx.execute(
                "INSERT INTO study_sheet_sections (id, sheet_id, position, heading, body) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![sec_id, s.id, pos as i64, sec.heading, sec.body],
            )?;
            link_sources(
                &tx,
                "study_sheet_section_sources",
                "section_id",
                &sec_id,
                &sec.source_chunk_ids,
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Lernzettel eines Fachs (neueste zuerst): (id, Titel, erstellt, stale).
    pub fn list_study_sheets(&self, subject_id: &str) -> Result<Vec<(String, String, i64, bool)>> {
        let mut st = self.conn.prepare(
            "SELECT id, title, created_at, stale FROM study_sheets
             WHERE subject_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = st.query_map([subject_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? == 1))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Lädt einen Lernzettel samt Abschnitten und Quellen.
    pub fn get_study_sheet(&self, id: &str) -> Result<Option<StudySheet>> {
        let head = self
            .conn
            .query_row(
                "SELECT id, subject_id, title, generator_model FROM study_sheets WHERE id = ?1",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((id, subject_id, title, generator_model)) = head else {
            return Ok(None);
        };
        let mut stmt = self.conn.prepare(
            "SELECT id, heading, body FROM study_sheet_sections WHERE sheet_id = ?1 ORDER BY position",
        )?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut sections = Vec::with_capacity(rows.len());
        for (sec_id, heading, body) in rows {
            sections.push(StudySheetSection {
                heading,
                body,
                source_chunk_ids: load_sources(
                    self,
                    "study_sheet_section_sources",
                    "section_id",
                    &sec_id,
                )?,
            });
        }
        Ok(Some(StudySheet {
            id,
            subject_id,
            title,
            generator_model,
            sections,
        }))
    }
}
