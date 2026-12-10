//! Tauri-Oberfläche. Enthält keine Logik: alles läuft über `learnbro-core`.

use learnbro_core::db::{suggest_next, Db, NextAction, SubjectOverview};
use learnbro_core::import::{self, ImportOptions, LocalFileSource, Outcome};
use learnbro_core::model::ItemKind;
use learnbro_core::paths;
use learnbro_core::study;
use serde::Serialize;

/// Fehler für das Frontend: nur Text, keine Geheimnisse.
type CmdResult<T> = Result<T, String>;

#[derive(Serialize)]
struct AppInfo {
    app_version: &'static str,
    schema_version: i64,
    data_dir: String,
}

#[derive(Serialize)]
struct SubjectDto {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct SubjectStatsDto {
    id: String,
    name: String,
    items: i64,
    chunks: i64,
    cards: i64,
    due: i64,
    sheets: i64,
}

#[derive(Serialize)]
struct HomeDto {
    subjects: Vec<SubjectStatsDto>,
    today: i64,
    streak_days: i64,
    /// `import`, `make_cards`, `study` oder `done`
    next_action: &'static str,
    next_subject: Option<String>,
    next_subject_id: Option<String>,
    next_count: i64,
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn stats_dto(s: SubjectOverview) -> SubjectStatsDto {
    SubjectStatsDto {
        id: s.id,
        name: s.name,
        items: s.items,
        chunks: s.chunks,
        cards: s.cards,
        due: s.due,
        sheets: s.sheets,
    }
}

fn home_of(db: &Db, now: i64, tz_offset_secs: i64) -> CmdResult<HomeDto> {
    let overviews = db.subject_overviews(now).map_err(|e| e.to_string())?;
    let streak = db
        .study_streak(now, tz_offset_secs)
        .map_err(|e| e.to_string())?;
    let sug = suggest_next(&overviews);
    Ok(HomeDto {
        today: streak.today,
        streak_days: streak.streak_days,
        next_action: match sug.action {
            NextAction::Import => "import",
            NextAction::MakeCards => "make_cards",
            NextAction::Study => "study",
            NextAction::Done => "done",
        },
        next_subject: sug.subject.as_ref().map(|s| s.name.clone()),
        next_subject_id: sug.subject.map(|s| s.id),
        next_count: sug.count,
        subjects: overviews.into_iter().map(stats_dto).collect(),
    })
}

/// Startseite: Fächer mit Zahlen, Lernserie und nächster Schritt.
/// `tz_offset_secs` ist der Abstand der Ortszeit zu UTC (Ost positiv).
#[tauri::command]
fn home(tz_offset_secs: i64) -> CmdResult<HomeDto> {
    let (db, _) = open_db()?;
    home_of(&db, now_secs(), tz_offset_secs)
}

#[derive(Serialize)]
struct StudyCardDto {
    id: String,
    front: String,
    back: String,
    sources: Vec<String>,
}

/// Fällige Karten eines Fachs, bis zu `limit` Stück.
#[tauri::command]
fn study_queue(subject_id: String, limit: usize) -> CmdResult<Vec<StudyCardDto>> {
    let (db, _) = open_db()?;
    queue_of(&db, &subject_id, now_secs(), limit)
}

fn queue_of(db: &Db, subject_id: &str, now: i64, limit: usize) -> CmdResult<Vec<StudyCardDto>> {
    let cards =
        study::queue(db, subject_id, now, limit.clamp(1, 200)).map_err(|e| e.to_string())?;
    Ok(cards
        .into_iter()
        .map(|c| StudyCardDto {
            id: c.id,
            front: c.front,
            back: c.back,
            sources: c.sources,
        })
        .collect())
}

/// Bewertung 1–4 speichern (Nochmal, Schwer, Gut, Einfach).
#[tauri::command]
fn study_answer(card_id: String, button: u8) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    study::answer(&mut db, &card_id, button, now_secs())
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Karte als fehlerhaft melden; sie wird nicht mehr abgefragt.
#[tauri::command]
fn study_report(card_id: String, reason: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    study::report_card(&mut db, &card_id, &reason).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct PreviewFileDto {
    title: String,
    size: Option<u64>,
}

#[derive(Serialize)]
struct PreviewSkipDto {
    title: String,
    reason: String,
}

#[derive(Serialize)]
struct PreviewDto {
    importable: Vec<PreviewFileDto>,
    skipped: Vec<PreviewSkipDto>,
    total_bytes: u64,
}

fn preview_of(path: &str) -> CmdResult<PreviewDto> {
    let src = LocalFileSource::new(std::path::Path::new(path), ItemKind::File)
        .map_err(|e| e.to_string())?;
    let p = import::preview(&src, &ImportOptions::default()).map_err(|e| e.to_string())?;
    Ok(PreviewDto {
        total_bytes: p.total_bytes(),
        importable: p
            .importable
            .into_iter()
            .map(|f| PreviewFileDto {
                title: f.title,
                size: f.size,
            })
            .collect(),
        skipped: p
            .skipped
            .into_iter()
            .map(|s| PreviewSkipDto {
                title: s.title,
                reason: s.reason,
            })
            .collect(),
    })
}

/// Datei oder Ordner wählen (System-Dialog). `None`, wenn abgebrochen.
#[tauri::command]
async fn pick_path(app: tauri::AppHandle, folder: bool) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    tauri::async_runtime::spawn_blocking(move || {
        let dialog = app.dialog().file();
        let picked = if folder {
            dialog.blocking_pick_folder()
        } else {
            dialog.blocking_pick_file()
        };
        picked
            .map(|p| p.into_path().map(|p| p.display().to_string()))
            .transpose()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Vorschau: was würde importiert, was übersprungen. Schreibt nichts.
#[tauri::command]
fn import_preview(path: String) -> CmdResult<PreviewDto> {
    preview_of(&path)
}

#[derive(Serialize)]
struct ImportEntryDto {
    title: String,
    /// `new`, `changed`, `unchanged`, `skipped` oder `failed`
    outcome: &'static str,
    detail: String,
}

#[derive(Serialize)]
struct ImportResultDto {
    entries: Vec<ImportEntryDto>,
    ignored: Vec<String>,
}

fn run_import(path: &str, subject: &str, exam: bool) -> CmdResult<ImportResultDto> {
    let (mut db, dir) = open_db()?;
    let report = import::import_path(
        &mut db,
        std::path::Path::new(path),
        subject,
        exam,
        &paths::files_dir(&dir),
    )
    .map_err(|e| e.to_string())?;
    Ok(ImportResultDto {
        ignored: report.ignored,
        entries: report
            .entries
            .into_iter()
            .map(|e| {
                let (outcome, detail) = match e.outcome {
                    Outcome::New => ("new", format!("{} Textstücke", e.chunks)),
                    Outcome::Changed => ("changed", format!("{} Textstücke", e.chunks)),
                    Outcome::Unchanged => ("unchanged", String::new()),
                    Outcome::Skipped(r) => ("skipped", r),
                    Outcome::Failed(r) => ("failed", r),
                };
                ImportEntryDto {
                    title: e.title,
                    outcome,
                    detail: match e.note {
                        Some(n) if detail.is_empty() => n,
                        Some(n) => format!("{detail}, {n}"),
                        None => detail,
                    },
                }
            })
            .collect(),
    })
}

/// Import ausführen. `exam`: als Prüfungsvorlage statt Lernmaterial.
#[tauri::command]
async fn import_run(path: String, subject: String, exam: bool) -> CmdResult<ImportResultDto> {
    tauri::async_runtime::spawn_blocking(move || run_import(&path, &subject, exam))
        .await
        .map_err(|e| e.to_string())?
}

fn open_db() -> CmdResult<(Db, std::path::PathBuf)> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let db = Db::open(&paths::db_path(&dir)).map_err(|e| e.to_string())?;
    Ok((db, dir))
}

/// Versionen und Datenordner, zeigt dass die Verbindung zum Kern steht.
#[tauri::command]
fn app_info() -> CmdResult<AppInfo> {
    let (db, dir) = open_db()?;
    Ok(AppInfo {
        app_version: env!("CARGO_PKG_VERSION"),
        schema_version: db.schema_version().map_err(|e| e.to_string())?,
        data_dir: dir.display().to_string(),
    })
}

/// Alle Fächer aus der Datenbank.
#[tauri::command]
fn list_subjects() -> CmdResult<Vec<SubjectDto>> {
    let (db, _) = open_db()?;
    subjects_of(&db)
}

fn subjects_of(db: &Db) -> CmdResult<Vec<SubjectDto>> {
    let subjects = db.list_subjects().map_err(|e| e.to_string())?;
    Ok(subjects
        .into_iter()
        .map(|s| SubjectDto {
            id: s.id,
            name: s.name,
        })
        .collect())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_subjects,
            home,
            study_queue,
            study_answer,
            study_report,
            pick_path,
            import_preview,
            import_run
        ])
        .run(tauri::generate_context!())
        .expect("LearnBro-App konnte nicht starten");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_suggests_import_when_empty_then_study() {
        let db = Db::open_in_memory().unwrap();
        let h = home_of(&db, 1000, 0).unwrap();
        assert_eq!(h.next_action, "import");
        assert!(h.subjects.is_empty());
        db.create_subject("LF7 (Testdaten)").unwrap();
        let h = home_of(&db, 1000, 0).unwrap();
        assert_eq!(h.subjects.len(), 1);
        assert_eq!(h.streak_days, 0);
    }

    #[test]
    fn preview_and_import_a_synthetic_folder() {
        let dir = std::env::temp_dir().join(format!("lb_app_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notiz.txt"), "Synthetischer Text.").unwrap();
        std::fs::write(dir.join("spiel.exe"), [0u8; 3]).unwrap();
        let p = preview_of(dir.to_str().unwrap()).unwrap();
        assert_eq!(p.importable.len(), 1);
        assert_eq!(p.skipped.len(), 1);
        assert!(preview_of("/gibt/es/nicht").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_queue_for_unknown_subject() {
        let db = Db::open_in_memory().unwrap();
        assert!(queue_of(&db, "gibt-es-nicht", 1000, 20).unwrap().is_empty());
    }

    #[test]
    fn lists_subjects_from_core() {
        let db = Db::open_in_memory().unwrap();
        db.create_subject("LF7 (Testdaten)").unwrap();
        let subjects = subjects_of(&db).unwrap();
        assert_eq!(subjects.len(), 1);
        assert_eq!(subjects[0].name, "LF7 (Testdaten)");
    }
}
