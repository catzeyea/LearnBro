//! Tauri-Oberfläche. Enthält keine Logik: alles läuft über `learnbro-core`.

use learnbro_core::db::Db;
use learnbro_core::paths;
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
        .invoke_handler(tauri::generate_handler![app_info, list_subjects])
        .run(tauri::generate_context!())
        .expect("LearnBro-App konnte nicht starten");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_subjects_from_core() {
        let db = Db::open_in_memory().unwrap();
        db.create_subject("LF7 (Testdaten)").unwrap();
        let subjects = subjects_of(&db).unwrap();
        assert_eq!(subjects.len(), 1);
        assert_eq!(subjects[0].name, "LF7 (Testdaten)");
    }
}
