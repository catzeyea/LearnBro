//! LearnBro-App: nur Oberfläche. Die Logik liegt vollständig in `learnbro-core`.

use serde::Serialize;

/// Angaben für die Statuszeile der Oberfläche.
#[derive(Serialize)]
struct AppInfo {
    core_version: &'static str,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        core_version: learnbro_core::VERSION,
    }
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("LearnBro-App konnte nicht starten");
}
