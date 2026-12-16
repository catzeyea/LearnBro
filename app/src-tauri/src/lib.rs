//! Tauri-Oberfläche. Enthält keine Logik: alles läuft über `learnbro-core`.

use learnbro_core::ai_setup;
use learnbro_core::assistant;
use learnbro_core::db::{suggest_next, Db, NextAction, SubjectOverview};
use learnbro_core::examgen;
use learnbro_core::import::{self, ImportOptions, LocalFileSource, Outcome};
use learnbro_core::model::ItemKind;
use learnbro_core::moodle::session as moodle_session;
use learnbro_core::moodle::token_store::KeyringStore;
use learnbro_core::paths;
use learnbro_core::settings;
use learnbro_core::study;
use learnbro_core::weakness;
use learnbro_core::Secret;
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
    /// Tagesziel in Karten (0 = keins), inklusive Beitrag des Lernplans.
    daily_goal: u32,
    /// Davon kommen aus dem Lernplan der nächsten Arbeit (#139).
    goal_boost: u32,
    today: i64,
    streak_days: i64,
    /// Lernserie anzeigen (Einstellung)
    show_streak: bool,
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

fn home_of(db: &Db, now: i64, tz_offset_secs: i64, daily_goal: u32) -> CmdResult<HomeDto> {
    let overviews = db.subject_overviews(now).map_err(|e| e.to_string())?;
    let streak = db
        .study_streak(now, tz_offset_secs)
        .map_err(|e| e.to_string())?;
    let sug = suggest_next(&overviews);
    Ok(HomeDto {
        daily_goal,
        goal_boost: 0,
        today: streak.today,
        streak_days: streak.streak_days,
        show_streak: true,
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
    let (db, dir) = open_db()?;
    let cfg = settings::AppSettings::load(&dir).map_err(|e| e.to_string())?;
    let boost = if cfg.goal_from_plan && cfg.daily_goal > 0 {
        next_assessment_of(&db, tz_offset_secs)?
            .map(|n| {
                learnbro_core::plan::goal_with_plan(cfg.daily_goal, n.today.len()) - cfg.daily_goal
            })
            .unwrap_or(0)
    } else {
        0
    };
    let mut h = home_of(&db, now_secs(), tz_offset_secs, cfg.daily_goal + boost)?;
    h.goal_boost = boost;
    h.show_streak = cfg.show_streak;
    Ok(h)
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
fn study_answer(card_id: String, button: u8) -> CmdResult<UndoDto> {
    let (mut db, _) = open_db()?;
    let (_, prev) =
        study::answer_undoable(&mut db, &card_id, button, now_secs()).map_err(|e| e.to_string())?;
    Ok(match prev {
        Some((algo, st)) => UndoDto {
            algo: Some(algo),
            due: st.due,
            last_review: st.last_review,
            algo_state: st.algo_state,
        },
        None => UndoDto {
            algo: None,
            due: 0,
            last_review: None,
            algo_state: String::new(),
        },
    })
}

/// Rückgabe von `study_answer`: Zustand vor der Bewertung, nötig für `study_undo`.
#[derive(Serialize, serde::Deserialize, Clone)]
struct UndoDto {
    algo: Option<String>,
    due: i64,
    last_review: Option<i64>,
    algo_state: String,
}

/// Nimmt die letzte Bewertung einer Karte zurück (Taste Z in der Lernsitzung).
#[tauri::command]
fn study_undo(card_id: String, undo: Option<UndoDto>) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    let prev = undo.and_then(|u| {
        u.algo.map(|algo| {
            (
                algo,
                learnbro_core::scheduler::ReviewState {
                    due: u.due,
                    last_review: u.last_review,
                    algo_state: u.algo_state,
                },
            )
        })
    });
    study::undo_answer(&mut db, &card_id, prev).map_err(|e| e.to_string())
}

/// Tippfehler in einer Karte korrigieren.
#[tauri::command]
fn card_edit(card_id: String, front: String, back: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    study::edit_card(&mut db, &card_id, &front, &back).map_err(|e| e.to_string())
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
    let p = import::preview(&src, &ImportOptions::local()).map_err(|e| e.to_string())?;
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
    Ok(result_dto(report))
}

fn result_dto(report: import::ImportReport) -> ImportResultDto {
    ImportResultDto {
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
    }
}

/// Import ausführen. `exam`: als Prüfungsvorlage statt Lernmaterial.
#[tauri::command]
async fn import_run(path: String, subject: String, exam: bool) -> CmdResult<ImportResultDto> {
    tauri::async_runtime::spawn_blocking(move || run_import(&path, &subject, exam))
        .await
        .map_err(|e| e.to_string())?
}

/// Lokal oder Cloud nach dem gespeicherten Anzeigenamen der KI (#142).
fn model_kind(model: Option<&str>) -> Option<&'static str> {
    match model.and_then(learnbro_core::llm::locality_of_label)? {
        learnbro_core::llm::Locality::Local => Some("local"),
        learnbro_core::llm::Locality::Cloud => Some("cloud"),
    }
}

#[derive(Serialize)]
struct SheetListDto {
    id: String,
    title: String,
    created_at: i64,
    stale: bool,
}

#[derive(Serialize)]
struct SheetSectionDto {
    heading: String,
    /// Markdown schon in HTML gewandelt; der Core maskiert dabei alle Zeichen (kein Roh-HTML).
    body_html: String,
    sources: Vec<String>,
}

#[derive(Serialize)]
struct SheetDto {
    id: String,
    title: String,
    model: Option<String>,
    /// `local`, `cloud` oder `None` (unbekannt), nach dem Anzeigenamen der KI (#142).
    model_kind: Option<&'static str>,
    sections: Vec<SheetSectionDto>,
}

/// Lernzettel eines Fachs, neueste zuerst.
#[tauri::command]
fn sheet_list(subject_id: String) -> CmdResult<Vec<SheetListDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .list_study_sheets(&subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(id, title, created_at, stale)| SheetListDto {
            id,
            title,
            created_at,
            stale,
        })
        .collect())
}

fn sheet_of(db: &Db, id: &str) -> CmdResult<SheetDto> {
    let sheet = db
        .get_study_sheet(id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Lernzettel nicht gefunden.".to_string())?;
    let mut sections = Vec::new();
    for s in sheet.sections {
        sections.push(SheetSectionDto {
            sources: study::source_labels(db, &s.source_chunk_ids).map_err(|e| e.to_string())?,
            heading: s.heading,
            body_html: learnbro_core::sheet::html::md_to_html(&s.body),
        });
    }
    Ok(SheetDto {
        id: sheet.id,
        title: sheet.title,
        model_kind: model_kind(sheet.generator_model.as_deref()),
        model: sheet.generator_model,
        sections,
    })
}

/// Ein Lernzettel mit Abschnitten und lesbaren Quellenangaben.
#[tauri::command]
fn sheet_get(id: String) -> CmdResult<SheetDto> {
    let (db, _) = open_db()?;
    sheet_of(&db, &id)
}

/// Lernzettel als HTML-Datei speichern (zum Drucken oder als PDF drucken).
/// Liefert den Speicherort oder `None`, wenn abgebrochen.
#[tauri::command]
async fn sheet_export(app: tauri::AppHandle, id: String) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    tauri::async_runtime::spawn_blocking(move || {
        let (db, _) = open_db()?;
        let sheet = db
            .get_study_sheet(&id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Lernzettel nicht gefunden.".to_string())?;
        let html = learnbro_core::sheet::html::to_html(&db, &sheet).map_err(|e| e.to_string())?;
        let target = app
            .dialog()
            .file()
            .add_filter("Webseite", &["html"])
            .set_file_name("Lernzettel.html")
            .blocking_save_file();
        let Some(target) = target else {
            return Ok(None);
        };
        let path = target.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&path, html).map_err(|e| e.to_string())?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct ChatSourceDto {
    n: usize,
    title: String,
    pages: String,
}

#[derive(Serialize)]
struct ChatAnswerDto {
    text: String,
    sources: Vec<ChatSourceDto>,
    uncited: bool,
}

/// Frage an das Material eines Fachs. `history`: Paare aus (vom Nutzer?, Text).
#[tauri::command]
async fn chat_ask(
    subject_id: String,
    question: String,
    history: Vec<(bool, String)>,
    ai: Option<String>,
) -> CmdResult<ChatAnswerDto> {
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let a = assistant::ask_subject(&dir, &subject_id, &question, &history, ai)
            .map_err(|e| e.to_string())?;
        Ok(ChatAnswerDto {
            text: a.text,
            uncited: a.uncited,
            sources: a
                .sources
                .into_iter()
                .map(|s| ChatSourceDto {
                    n: s.n,
                    title: s.title,
                    pages: s.pages,
                })
                .collect(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct ProviderDto {
    id: &'static str,
    label: &'static str,
    active: bool,
    ready: bool,
    problem: Option<String>,
}

#[derive(Serialize)]
struct SubjectCloudDto {
    id: String,
    name: String,
    cloud_allowed: bool,
}

#[derive(Serialize)]
struct PurposeAiDto {
    purpose: &'static str,
    label: &'static str,
    provider_id: &'static str,
    provider_label: &'static str,
    custom: bool,
    ready: bool,
    problem: Option<String>,
    model: Option<String>,
    local: Option<bool>,
}

#[derive(Serialize)]
struct AiStatusDto {
    providers: Vec<ProviderDto>,
    ready: bool,
    problem: Option<String>,
    model: Option<String>,
    local: Option<bool>,
    embedder_ready: bool,
    subjects: Vec<SubjectCloudDto>,
    purposes: Vec<PurposeAiDto>,
    data_dir: String,
}

fn purpose_dto(p: assistant::PurposeAi) -> PurposeAiDto {
    PurposeAiDto {
        purpose: p.purpose,
        label: p.label,
        provider_id: p.provider_id,
        provider_label: p.provider_label,
        custom: p.custom,
        ready: p.ready,
        problem: p.problem,
        model: p.model,
        local: p.local,
    }
}

/// KI-Zustand für die Einstellungen.
#[tauri::command]
fn ai_status() -> CmdResult<AiStatusDto> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let s = assistant::ai_status(&dir).map_err(|e| e.to_string())?;
    Ok(AiStatusDto {
        providers: s
            .providers
            .into_iter()
            .map(|p| ProviderDto {
                id: p.id,
                label: p.label,
                active: p.active,
                ready: p.ready,
                problem: p.problem,
            })
            .collect(),
        ready: s.ready,
        problem: s.problem,
        model: s.model,
        local: s.local,
        embedder_ready: s.embedder_ready,
        subjects: s
            .subjects
            .into_iter()
            .map(|c| SubjectCloudDto {
                id: c.id,
                name: c.name,
                cloud_allowed: c.cloud_allowed,
            })
            .collect(),
        purposes: s.purposes.into_iter().map(purpose_dto).collect(),
        data_dir: dir.display().to_string(),
    })
}

/// Zustand eines bestimmten Anbieters (für „KI nur für diesen Lauf“).
#[tauri::command]
fn ai_provider_status(id: String) -> CmdResult<PurposeAiDto> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let p = assistant::provider_status(&dir, &id).map_err(|e| e.to_string())?;
    Ok(purpose_dto(p))
}

#[derive(Serialize)]
struct ClaudeCodeDto {
    program: String,
    installed: bool,
    version: Option<String>,
    error: Option<String>,
    logged_in: bool,
    method: Option<String>,
    subscription: bool,
    model: Option<String>,
    effort: Option<String>,
    active: bool,
    /// Aliase aus der Claude-Code-Doku: (Name, Beschreibung).
    aliases: Vec<(&'static str, &'static str)>,
    efforts: Vec<&'static str>,
}

/// Ist Claude Code installiert und angemeldet? (startet `claude --version` und `claude auth status`)
#[tauri::command]
async fn claude_code_info() -> CmdResult<ClaudeCodeDto> {
    tauri::async_runtime::spawn_blocking(|| {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let i = learnbro_core::ai_setup::claude_code_info(&dir).map_err(|e| e.to_string())?;
        Ok(ClaudeCodeDto {
            program: i.program,
            installed: i.installed,
            version: i.version,
            error: i.error,
            logged_in: i.logged_in,
            method: i.method,
            subscription: i.subscription,
            model: i.model,
            effort: i.effort,
            active: i.active,
            aliases: learnbro_core::ai_setup::CLAUDE_CODE_ALIASES.to_vec(),
            efforts: learnbro_core::llm::claude_code::EFFORTS.to_vec(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Claude Code mit Modell und Denktiefe übernehmen und als Standard-KI setzen.
#[tauri::command]
async fn claude_code_apply(model: Option<String>, effort: Option<String>) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        learnbro_core::ai_setup::claude_code_apply(&dir, model.as_deref(), effort.as_deref())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Standard-KI wählen.
#[tauri::command]
fn ai_set_provider(id: String) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    assistant::set_provider(&dir, &id).map_err(|e| e.to_string())
}

/// KI für eine Aufgabe wählen (`chat`, `sheet`, `task`, `critic`); leer = Standard.
#[tauri::command]
fn ai_set_task(purpose: String, provider: Option<String>) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    learnbro_core::ai_usage::set_task_provider(&dir, &purpose, provider.as_deref())
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct UsageLineDto {
    provider: String,
    model: String,
    cloud: bool,
    calls: u64,
    input_tokens: u64,
    output_tokens: u64,
    cost: Option<f64>,
    currency: Option<String>,
    missing_price: bool,
}

#[derive(Serialize)]
struct PriceDto {
    model: String,
    input_per_mtok: f64,
    output_per_mtok: f64,
    currency: String,
}

#[derive(Serialize)]
struct UsageDto {
    month: bool,
    lines: Vec<UsageLineDto>,
    totals: Vec<(String, f64)>,
    prices: Vec<PriceDto>,
}

/// Verbrauch und geschätzte Kosten (`month`: laufender Monat, sonst gesamt).
#[tauri::command]
fn ai_usage(month: bool) -> CmdResult<UsageDto> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let r = learnbro_core::ai_usage::usage_report(&dir, month, now_secs())
        .map_err(|e| e.to_string())?;
    Ok(UsageDto {
        month: r.month,
        lines: r
            .lines
            .into_iter()
            .map(|l| UsageLineDto {
                provider: l.provider,
                model: l.model,
                cloud: l.cloud,
                calls: l.calls,
                input_tokens: l.input_tokens,
                output_tokens: l.output_tokens,
                cost: l.cost,
                currency: l.currency,
                missing_price: l.missing_price,
            })
            .collect(),
        totals: r.totals,
        prices: r
            .prices
            .into_iter()
            .map(|p| PriceDto {
                model: p.model,
                input_per_mtok: p.input_per_mtok,
                output_per_mtok: p.output_per_mtok,
                currency: p.currency,
            })
            .collect(),
    })
}

/// Preis eines Modells setzen (je 1 Mio. Token, laut Preisliste des Anbieters).
#[tauri::command]
fn ai_price_set(model: String, input: f64, output: f64, currency: String) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    learnbro_core::ai_usage::set_price(&dir, &model, input, output, &currency)
        .map_err(|e| e.to_string())
}

/// Preis eines Modells entfernen.
#[tauri::command]
fn ai_price_remove(model: String) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    learnbro_core::ai_usage::remove_price(&dir, &model).map_err(|e| e.to_string())
}

/// Testfrage an die gewählte KI (ohne Material).
#[tauri::command]
async fn ai_test() -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(|| {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        assistant::test_provider(&dir).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cloud-KI für ein Fach erlauben oder verbieten.
#[tauri::command]
fn ai_set_cloud(subject_id: String, allowed: bool) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    assistant::set_cloud(&dir, &subject_id, allowed).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ItemDto {
    id: String,
    title: String,
    section: Option<String>,
}

/// Lesbare Materialien eines Fachs (für die Auswahl beim Erzeugen).
#[tauri::command]
fn items_of(subject_id: String) -> CmdResult<Vec<ItemDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .list_items(&subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|i| i.status == learnbro_core::model::ItemStatus::Parsed)
        .map(|i| ItemDto {
            id: i.id,
            title: i.title,
            section: i.section,
        })
        .collect())
}

/// Themenvorschläge aus Abschnitten und Titeln des Materials eines Fachs (#128).
#[tauri::command]
fn topic_suggestions(subject_id: String) -> CmdResult<Vec<String>> {
    let (db, _) = open_db()?;
    let items = db.list_items(&subject_id).map_err(|e| e.to_string())?;
    Ok(learnbro_core::assessment::topic_suggestions(&items, 12))
}

#[derive(Serialize)]
struct RunUsageDto {
    calls: usize,
    input_tokens: u64,
    output_tokens: u64,
    cloud: bool,
    /// Kosten laut eigener Preistabelle und Währung.
    cost: Option<(f64, String)>,
    unpriced: bool,
}

#[derive(Serialize)]
struct MadeDto {
    count: usize,
    dropped: Vec<String>,
    fixed: usize,
    /// Neue Karten-IDs bzw. die ID des neuen Lernzettels.
    ids: Vec<String>,
    model: String,
    usage: RunUsageDto,
}

fn made_dto(m: assistant::Made) -> MadeDto {
    MadeDto {
        count: m.count,
        dropped: m.dropped,
        fixed: m.fixed,
        ids: m.ids,
        model: m.model,
        usage: RunUsageDto {
            calls: m.usage.calls,
            input_tokens: m.usage.input_tokens,
            output_tokens: m.usage.output_tokens,
            cloud: m.usage.cloud,
            cost: m.usage.cost,
            unpriced: m.usage.unpriced,
        },
    }
}

/// `kind`: `subject`, `item`, `items` oder `topic`; `value`: Material-ID bzw. Thema,
/// `items`: Material-IDs bei `items`.
fn source_of(kind: &str, value: &str, items: &[String]) -> CmdResult<assistant::Source> {
    match kind {
        "subject" => Ok(assistant::Source::Subject),
        "item" => Ok(assistant::Source::Item(value.to_string())),
        "items" if items.is_empty() => Err("Bitte mindestens ein Material auswählen.".into()),
        "items" => Ok(assistant::Source::Items(items.to_vec())),
        "topic" if !value.trim().is_empty() => Ok(assistant::Source::Topic(value.trim().into())),
        "topic" => Err("Bitte ein Thema eingeben.".into()),
        other => Err(format!("unbekannte Auswahl „{other}“")),
    }
}

#[derive(Serialize)]
struct EstimateDto {
    chunks: usize,
    chars: usize,
    approx_tokens: usize,
    calls_min: usize,
    calls_max: usize,
    approximate: bool,
    blocker: Option<String>,
    model: Option<String>,
    local: Option<bool>,
    ready: bool,
    problem: Option<String>,
    cloud_allowed: bool,
    /// Eingabekosten (von, bis) und Währung aus der eigenen Preistabelle.
    input_cost: Option<(f64, f64, String)>,
}

/// Vorab-Schätzung für „Karten erzeugen“ (`purpose` = `task`) bzw. „Lernzettel“ (`sheet`).
/// Ruft die KI nicht auf.
#[tauri::command]
fn estimate_run(
    subject_id: String,
    kind: String,
    value: String,
    items: Option<Vec<String>>,
    purpose: String,
    ai: Option<String>,
) -> CmdResult<EstimateDto> {
    let source = match kind.as_str() {
        "topic" => assistant::Source::Topic(value),
        _ => source_of(&kind, &value, &items.unwrap_or_default())?,
    };
    let ai = provider_of(ai)?;
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let e =
        assistant::estimate(&dir, &subject_id, &source, &purpose, ai).map_err(|e| e.to_string())?;
    Ok(EstimateDto {
        chunks: e.chunks,
        chars: e.chars,
        approx_tokens: e.approx_tokens,
        calls_min: e.calls_min,
        calls_max: e.calls_max,
        approximate: e.approximate,
        blocker: e.blocker,
        model: e.model,
        local: e.local,
        ready: e.ready,
        problem: e.problem,
        cloud_allowed: e.cloud_allowed,
        input_cost: e.input_cost,
    })
}

/// KI nur für einen Lauf: Kurzname (`ollama`, `claude`, …) oder leer für die Einstellung.
fn provider_of(
    ai: Option<String>,
) -> CmdResult<Option<learnbro_core::llm::config::ProviderChoice>> {
    match ai.as_deref() {
        None | Some("") => Ok(None),
        Some(id) => assistant::parse_provider(id)
            .map(Some)
            .map_err(|e| e.to_string()),
    }
}

/// Karten erzeugen. Sendet je Schritt das Ereignis `gen-step` (draft, critique, revise).
#[allow(clippy::too_many_arguments)] // flache Argumente, wie sie die Oberfläche schickt
#[tauri::command]
async fn make_cards(
    app: tauri::AppHandle,
    subject_id: String,
    kind: String,
    value: String,
    items: Option<Vec<String>>,
    count: usize,
    difficulty: String,
    card_type: String,
    ai: Option<String>,
) -> CmdResult<MadeDto> {
    use tauri::Emitter;
    let source = source_of(&kind, &value, &items.unwrap_or_default())?;
    let req = assistant::CardRequest {
        count,
        difficulty: learnbro_core::cards::Difficulty::parse(&difficulty)
            .map_err(|e| e.to_string())?,
        card_type: learnbro_core::cards::CardType::parse(&card_type).map_err(|e| e.to_string())?,
        ai: provider_of(ai)?,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::make_cards(&dir, &subject_id, &source, &req, &mut |step| {
            let _ = app.emit("gen-step", step);
        })
        .map_err(|e| e.to_string())?;
        Ok(made_dto(made))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lernzettel erzeugen (Format `standard`, `glossary`, `cheatsheet`, `mindmap`,
/// `comparison`, `beginner`; Länge `short`, `normal`, `long`).
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn make_sheet(
    app: tauri::AppHandle,
    subject_id: String,
    kind: String,
    value: String,
    items: Option<Vec<String>>,
    style: String,
    length: String,
    ai: Option<String>,
) -> CmdResult<MadeDto> {
    use tauri::Emitter;
    let source = source_of(&kind, &value, &items.unwrap_or_default())?;
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::make_sheet(
            &dir,
            &subject_id,
            &source,
            &style,
            &length,
            ai,
            &mut |step| {
                let _ = app.emit("gen-step", step);
            },
        )
        .map_err(|e| e.to_string())?;
        Ok(made_dto(made))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Lernzettel mit einer anderen KI neu erzeugen (#142). Der alte bleibt bis zum bewussten Löschen.
#[tauri::command]
async fn sheet_regenerate(
    app: tauri::AppHandle,
    id: String,
    ai: Option<String>,
) -> CmdResult<MadeDto> {
    use tauri::Emitter;
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::regenerate_sheet(&dir, &id, ai, &mut |step| {
            let _ = app.emit("gen-step", step);
        })
        .map_err(|e| e.to_string())?;
        Ok(made_dto(made))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct PartnerDto {
    /// Die KI, die normalerweise antwortet.
    first: PurposeAiDto,
    /// Die andere KI (lokal ↔ Cloud), falls eingerichtet.
    partner: Option<PurposeAiDto>,
}

fn purpose_of(id: &str) -> CmdResult<learnbro_core::llm::config::Purpose> {
    use learnbro_core::llm::config::Purpose;
    match id {
        "chat" => Ok(Purpose::Chat),
        "sheet" => Ok(Purpose::Sheet),
        "task" => Ok(Purpose::Task),
        "critic" => Ok(Purpose::Critic),
        other => Err(format!("unbekannter Zweck „{other}“")),
    }
}

/// Welche KI die „Zweite Meinung“ gibt (#137): zur lokalen die Cloud-KI und umgekehrt.
#[tauri::command]
async fn ai_partner(purpose: String, ai: Option<String>) -> CmdResult<PartnerDto> {
    let ai = provider_of(ai)?;
    let purpose = purpose_of(&purpose)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let cfg = learnbro_core::llm::config::AiConfig::load(&dir).map_err(|e| e.to_string())?;
        let first = assistant::provider_status(&dir, cfg.choice_for(purpose, ai).id())
            .map_err(|e| e.to_string())?;
        let partner =
            assistant::second_opinion_partner(&dir, purpose, ai).map_err(|e| e.to_string())?;
        Ok(PartnerDto {
            first: purpose_dto(first),
            partner: partner.map(purpose_dto),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct SegmentDto {
    text: String,
    differs: bool,
}

#[derive(Serialize)]
struct ComparisonDto {
    a: Vec<SegmentDto>,
    b: Vec<SegmentDto>,
}

/// Zwei Antworten satzweise vergleichen, Unterschiede markieren (#137).
#[tauri::command]
fn opinion_compare(a: String, b: String) -> ComparisonDto {
    let c = learnbro_core::opinion::compare(&a, &b);
    let conv = |v: Vec<learnbro_core::opinion::Segment>| {
        v.into_iter()
            .map(|s| SegmentDto {
                text: s.text,
                differs: s.differs,
            })
            .collect()
    };
    ComparisonDto {
        a: conv(c.a),
        b: conv(c.b),
    }
}

/// Speichert „Welche war besser?“ (`a`, `b`, `same`) und gibt die Empfehlung zurück, falls es
/// schon genug Vergleiche gibt (#137).
#[tauri::command]
fn opinion_feedback(
    subject_id: String,
    purpose: String,
    model_a: String,
    model_b: String,
    better: String,
) -> CmdResult<Option<String>> {
    let (mut db, _) = open_db()?;
    db.opinion_feedback_add(&subject_id, &purpose, &model_a, &model_b, &better)
        .map_err(|e| e.to_string())?;
    opinion_summary_of(&db, &purpose)
}

/// Empfehlung aus den bisherigen Vergleichen (#137), `None` bei zu wenigen.
#[tauri::command]
fn opinion_summary(purpose: String) -> CmdResult<Option<String>> {
    let (db, _) = open_db()?;
    opinion_summary_of(&db, &purpose)
}

fn opinion_summary_of(db: &Db, purpose: &str) -> CmdResult<Option<String>> {
    let rows = db.opinion_feedback_list().map_err(|e| e.to_string())?;
    let label = match purpose {
        "chat" => "Fragen",
        "sheet" => "Lernzettel",
        _ => "diese Aufgabe",
    };
    Ok(learnbro_core::opinion::recommendation(
        &rows, purpose, label,
    ))
}

#[derive(Serialize)]
struct ReviewDto {
    problems: Vec<String>,
    model: String,
}

/// Eine andere KI prüft einen Lernzettel gegen seine Quellen (#137). Ändert nichts.
#[tauri::command]
async fn sheet_review(id: String, ai: Option<String>) -> CmdResult<ReviewDto> {
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let (problems, model) =
            assistant::critique_sheet(&dir, &id, ai).map_err(|e| e.to_string())?;
        Ok(ReviewDto { problems, model })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct FlagStatDto {
    model: String,
    model_kind: Option<&'static str>,
    /// `question`, `card` oder `section`
    kind: String,
    flagged: i64,
    total: i64,
}

/// Wie viele Inhalte je KI als fehlerhaft gemeldet sind (#142).
#[tauri::command]
fn flag_stats() -> CmdResult<Vec<FlagStatDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .flag_stats()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|s| FlagStatDto {
            model_kind: model_kind(Some(&s.model)),
            model: s.model,
            kind: s.kind,
            flagged: s.flagged,
            total: s.total,
        })
        .collect())
}

#[derive(Serialize)]
struct MoodleStatusDto {
    logged_in: bool,
    base_url: String,
    username: String,
}

fn moodle_opts() -> learnbro_core::moodle::ClientOptions {
    learnbro_core::moodle::ClientOptions::default()
}

/// Ist ein Moodle-Zugang gespeichert?
#[tauri::command]
fn moodle_status() -> CmdResult<MoodleStatusDto> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let s = moodle_session::status(&dir, &KeyringStore).map_err(|e| e.to_string())?;
    Ok(MoodleStatusDto {
        logged_in: s.logged_in,
        base_url: s.base_url,
        username: s.username,
    })
}

/// Anmelden. Das Passwort wird sofort in ein `Secret` gepackt, nie gespeichert
/// und nie geloggt; gespeichert wird nur der Token im Schlüsselbund.
#[tauri::command]
async fn moodle_login(base_url: String, username: String, password: String) -> CmdResult<String> {
    let password = Secret::new(password);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        moodle_session::login(
            &dir,
            &KeyringStore,
            &base_url,
            &username,
            password,
            &moodle_opts(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Abmelden (Token aus dem Schlüsselbund entfernen).
#[tauri::command]
fn moodle_logout() -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    moodle_session::logout(&dir, &KeyringStore).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct CourseDto {
    id: i64,
    name: String,
    fullname: String,
}

/// Kurse der angemeldeten Person.
#[tauri::command]
async fn moodle_courses() -> CmdResult<Vec<CourseDto>> {
    tauri::async_runtime::spawn_blocking(|| {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        Ok(moodle_session::courses(&dir, &KeyringStore, &moodle_opts())
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|c| CourseDto {
                id: c.id,
                name: c.name,
                fullname: c.fullname,
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moodle-Kurs in ein Fach importieren.
#[tauri::command]
async fn moodle_import(course_id: i64, subject: String) -> CmdResult<ImportResultDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let report =
            moodle_session::import_course(&dir, &KeyringStore, &moodle_opts(), course_id, &subject)
                .map_err(|e| e.to_string())?;
        Ok(result_dto(report))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct WeakDto {
    subject_id: String,
    subject: String,
    item_id: String,
    title: String,
    reviews: i64,
    failures: i64,
    /// Anteil verfehlter Antworten in Prozent (gerundet).
    percent: i64,
}

fn weak_of(db: &Db, limit: usize) -> CmdResult<Vec<WeakDto>> {
    let mut all = Vec::new();
    for s in db.list_subjects().map_err(|e| e.to_string())? {
        let a = weakness::analyze_subject(db, &s.id).map_err(|e| e.to_string())?;
        for t in a.weak {
            all.push((
                t.failure_rate,
                WeakDto {
                    subject_id: s.id.clone(),
                    subject: s.name.clone(),
                    item_id: t.stats.item_id,
                    title: t.stats.title,
                    reviews: t.stats.reviews,
                    failures: t.stats.failures,
                    percent: (t.failure_rate * 100.0).round() as i64,
                },
            ));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(all.into_iter().take(limit).map(|(_, d)| d).collect())
}

/// Themen (Materialien), bei denen die meisten Karten verfehlt werden.
#[tauri::command]
fn weak_topics(limit: usize) -> CmdResult<Vec<WeakDto>> {
    let (db, _) = open_db()?;
    weak_of(&db, limit)
}

#[derive(Serialize)]
struct MaterialDto {
    id: String,
    title: String,
    section: Option<String>,
    kind: String,
    status: String,
    reason: Option<String>,
    chunks: i64,
}

/// Alle Materialien eines Fachs mit Status.
#[tauri::command]
fn material_list(subject_id: String) -> CmdResult<Vec<MaterialDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .material_rows(&subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|r| MaterialDto {
            id: r.id,
            title: r.title,
            section: r.section,
            kind: r.kind,
            status: r.status,
            reason: r.reason,
            chunks: r.chunks,
        })
        .collect())
}

/// Anfang des gelesenen Texts eines Materials (zum Prüfen der Textqualität).
#[tauri::command]
fn material_preview(item_id: String) -> CmdResult<String> {
    let (db, _) = open_db()?;
    db.material_preview(&item_id, 3000)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct SyncDto {
    new: Vec<String>,
    changed: Vec<String>,
    no_course: bool,
}

/// Gibt es in den Moodle-Kursen des Fachs Neues? Lädt nichts herunter.
#[tauri::command]
async fn moodle_check(subject_id: String) -> CmdResult<SyncDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let r =
            moodle_session::check_subject_updates(&dir, &KeyringStore, &moodle_opts(), &subject_id)
                .map_err(|e| e.to_string())?;
        Ok(SyncDto {
            new: r.new,
            changed: r.changed,
            no_course: r.no_course,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Neues und Geändertes aus den Moodle-Kursen des Fachs übernehmen.
#[tauri::command]
async fn moodle_update(subject_id: String) -> CmdResult<ImportResultDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let r = moodle_session::update_subject(&dir, &KeyringStore, &moodle_opts(), &subject_id)
            .map_err(|e| e.to_string())?;
        Ok(result_dto(r))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct ExamListDto {
    id: String,
    title: String,
    questions: i64,
    stale: bool,
    created_at: i64,
}

/// Übungsblätter und Prüfungen eines Fachs.
#[tauri::command]
fn exam_list(subject_id: String) -> CmdResult<Vec<ExamListDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .list_exams(&subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|e| ExamListDto {
            id: e.id,
            title: e.title,
            questions: e.questions,
            stale: e.stale,
            created_at: e.created_at,
        })
        .collect())
}

#[derive(Serialize)]
struct TaskDto {
    id: String,
    kind: String,
    prompt: String,
    points: f64,
    choices: Vec<String>,
}

#[derive(Serialize)]
struct ExamDto {
    title: String,
    time_limit_minutes: Option<i64>,
    total_points: f64,
    tasks: Vec<TaskDto>,
}

/// Prüfung zum Bearbeiten (ohne Lösungen).
#[tauri::command]
fn exam_load(exam_id: String) -> CmdResult<ExamDto> {
    let (db, _) = open_db()?;
    let v = examgen::session::load(&db, &exam_id).map_err(|e| e.to_string())?;
    Ok(ExamDto {
        title: v.title,
        time_limit_minutes: v.time_limit_minutes,
        total_points: v.total_points,
        tasks: v
            .tasks
            .into_iter()
            .map(|t| TaskDto {
                id: t.id,
                kind: t.kind,
                prompt: t.prompt,
                points: t.points,
                choices: t.choices,
            })
            .collect(),
    })
}

#[derive(Serialize)]
struct SolutionDto {
    solution: String,
    note: Option<String>,
    sources: Vec<String>,
    max_points: f64,
    auto_points: Option<f64>,
    correct_choice: Option<usize>,
}

/// Lösung, Quelle und bei Multiple Choice die Punkte zur Antwort.
#[tauri::command]
fn exam_solution(question_id: String, answer: String) -> CmdResult<SolutionDto> {
    let (db, _) = open_db()?;
    let v = examgen::session::solution(&db, &question_id, &answer).map_err(|e| e.to_string())?;
    Ok(SolutionDto {
        solution: v.solution,
        note: v.note,
        sources: v.sources,
        max_points: v.max_points,
        auto_points: v.auto_points,
        correct_choice: v.correct_choice,
    })
}

#[derive(serde::Deserialize)]
struct GivenAnswerDto {
    question_id: String,
    answer: String,
    points: f64,
}

#[derive(Serialize)]
struct SavedResultDto {
    attempt_id: String,
    got: f64,
    total: f64,
    percent: f64,
    grade: u8,
}

/// Ergebnis eines Durchlaufs speichern (Verlauf, Schwachstellen).
#[tauri::command]
fn exam_save_result(
    exam_id: String,
    duration_secs: i64,
    timed_out: bool,
    answers: Vec<GivenAnswerDto>,
) -> CmdResult<SavedResultDto> {
    let (mut db, _) = open_db()?;
    let given: Vec<examgen::session::GivenAnswer> = answers
        .into_iter()
        .map(|a| examgen::session::GivenAnswer {
            question_id: a.question_id,
            answer: a.answer,
            points: a.points,
        })
        .collect();
    let r = examgen::session::save_result(&mut db, &exam_id, duration_secs, timed_out, &given)
        .map_err(|e| e.to_string())?;
    Ok(SavedResultDto {
        attempt_id: r.attempt_id,
        got: r.got,
        total: r.total,
        percent: r.percent,
        grade: r.grade,
    })
}

#[derive(Serialize)]
struct AttemptDto {
    id: String,
    exam_id: String,
    exam_title: String,
    finished_at: i64,
    duration_secs: i64,
    timed_out: bool,
    got: f64,
    total: f64,
    grade: i64,
}

/// Verlauf gespeicherter Durchläufe eines Fachs, neueste zuerst.
#[tauri::command]
fn exam_history(subject_id: String) -> CmdResult<Vec<AttemptDto>> {
    let (db, _) = open_db()?;
    Ok(db
        .list_attempts(&subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|a| AttemptDto {
            id: a.id,
            exam_id: a.exam_id,
            exam_title: a.exam_title,
            finished_at: a.finished_at,
            duration_secs: a.duration_secs,
            timed_out: a.timed_out,
            got: a.got,
            total: a.total,
            grade: a.grade,
        })
        .collect())
}

/// Aus falsch beantworteten Aufgaben Karten machen; gibt die Zahl neuer Karten zurück.
#[tauri::command]
fn exam_to_cards(question_ids: Vec<String>) -> CmdResult<usize> {
    let (mut db, _) = open_db()?;
    examgen::session::cards_from_questions(&mut db, &question_ids).map_err(|e| e.to_string())
}

/// Aufgabe als fehlerhaft melden (wie bei Karten).
#[tauri::command]
fn exam_flag(question_id: String, reason: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.flag(learnbro_core::db::FlagKind::Question, &question_id, &reason)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct GradeDto {
    percent: f64,
    grade: u8,
}

/// Prozent und Note (üblicher IHK-Schlüssel).
#[tauri::command]
fn exam_grade(got: f64, total: f64) -> GradeDto {
    let (percent, grade) = examgen::session::result(got, total);
    GradeDto { percent, grade }
}

#[derive(Serialize)]
struct ModelDto {
    name: String,
    size_bytes: u64,
    embedding: bool,
}

#[derive(Serialize)]
struct OllamaDto {
    url: String,
    reachable: bool,
    error: Option<String>,
    models: Vec<ModelDto>,
    chat_model: Option<String>,
    embed_model: Option<String>,
    suggested_chat: Option<String>,
    ram_gb: Option<f64>,
    vram_gb: Option<f64>,
    gpu: Option<String>,
    recommended: Option<String>,
    recommendation_reason: String,
    slow_warning: bool,
}

/// Rechner und lokales Ollama ansehen.
#[tauri::command]
async fn ollama_info() -> CmdResult<OllamaDto> {
    tauri::async_runtime::spawn_blocking(|| {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let i = ai_setup::ollama_info(&dir).map_err(|e| e.to_string())?;
        Ok(OllamaDto {
            suggested_chat: ai_setup::suggest_chat_model(&i.models),
            url: i.url,
            reachable: i.reachable,
            error: i.error,
            models: i
                .models
                .into_iter()
                .map(|m| ModelDto {
                    name: m.name,
                    size_bytes: m.size_bytes,
                    embedding: m.embedding,
                })
                .collect(),
            chat_model: i.chat_model,
            embed_model: i.embed_model,
            ram_gb: i.ram_gb,
            vram_gb: i.vram_gb,
            gpu: i.gpu,
            recommended: i.recommended,
            recommendation_reason: i.recommendation_reason,
            slow_warning: i.slow_warning,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Chat- und Embedding-Modell wählen und Ollama zum Standard machen.
#[tauri::command]
async fn ollama_apply(model: String, embed_model: Option<String>) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        ai_setup::ollama_apply(&dir, &model, embed_model.as_deref()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Clone)]
struct PullProgressDto {
    status: String,
    percent: Option<f64>,
}

/// Modell in Ollama laden. Sendet `pull-progress`.
#[tauri::command]
async fn ollama_pull(app: tauri::AppHandle, model: String) -> CmdResult<()> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        ai_setup::ollama_pull(&dir, &model, &mut |status, percent| {
            let _ = app.emit(
                "pull-progress",
                PullProgressDto {
                    status: status.to_string(),
                    percent,
                },
            );
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Claude-API-Key prüfen und im Schlüsselbund speichern. Der Key wird sofort
/// in ein `Secret` gepackt und nie geloggt.
#[tauri::command]
async fn claude_connect(key: String) -> CmdResult<String> {
    let key = Secret::new(key);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        ai_setup::claude_connect(&dir, &KeyringStore, key, None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ist ein Claude-Key gespeichert?
#[tauri::command]
fn claude_has_key() -> CmdResult<bool> {
    ai_setup::claude_has_key(&KeyringStore).map_err(|e| e.to_string())
}

/// Gespeicherten Claude-Key löschen.
#[tauri::command]
fn claude_forget() -> CmdResult<()> {
    ai_setup::claude_forget(&KeyringStore).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct OpenAiPresetDto {
    name: &'static str,
    base_url: &'static str,
    hint: &'static str,
    local: bool,
}

#[derive(Serialize)]
struct OpenAiDto {
    base_url: String,
    preset: Option<&'static str>,
    model: Option<String>,
    json_mode: &'static str,
    has_key: bool,
    local: bool,
    active: bool,
    presets: Vec<OpenAiPresetDto>,
}

/// Zustand der OpenAI-kompatiblen Anbindung (ohne Key).
#[tauri::command]
fn openai_info() -> CmdResult<OpenAiDto> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    let i = ai_setup::openai_info(&dir, &KeyringStore).map_err(|e| e.to_string())?;
    Ok(OpenAiDto {
        base_url: i.base_url,
        preset: i.preset,
        model: i.model,
        json_mode: i.json_mode,
        has_key: i.has_key,
        local: i.local,
        active: i.active,
        presets: i
            .presets
            .into_iter()
            .map(|p| OpenAiPresetDto {
                name: p.name,
                base_url: p.base_url,
                hint: p.hint,
                local: p.local,
            })
            .collect(),
    })
}

/// Adresse und Key prüfen, Key im Schlüsselbund speichern, Modelle des Anbieters liefern.
/// Der Key wird sofort in ein `Secret` gepackt und nie geloggt.
#[tauri::command]
async fn openai_connect(
    base_url: String,
    key: Option<String>,
    json_object: bool,
) -> CmdResult<Vec<String>> {
    let key = key.map(Secret::new);
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        ai_setup::openai_connect(&dir, &KeyringStore, &base_url, key, json_object)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Modell wählen und den Anbieter zum Standard machen.
#[tauri::command]
fn openai_apply(model: String) -> CmdResult<String> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    ai_setup::openai_apply(&dir, &KeyringStore, &model).map_err(|e| e.to_string())
}

/// Gespeicherten Key der OpenAI-kompatiblen Anbieter löschen.
#[tauri::command]
fn openai_forget() -> CmdResult<()> {
    ai_setup::openai_forget(&KeyringStore).map_err(|e| e.to_string())
}

/// Tagesziel (Karten pro Tag, 0 = keins).
#[tauri::command]
fn settings_get_goal() -> CmdResult<u32> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    Ok(settings::AppSettings::load(&dir)
        .map_err(|e| e.to_string())?
        .daily_goal)
}

/// Tagesziel setzen (0 bis 500).
#[tauri::command]
fn settings_set_goal(goal: u32) -> CmdResult<u32> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    settings::set_daily_goal(&dir, goal)
        .map(|s| s.daily_goal)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct DayStatDto {
    /// Tage seit 1970 in Ortszeit.
    day: i64,
    cards: i64,
    secs: i64,
}

#[derive(Serialize)]
struct StatsDto {
    days: Vec<DayStatDto>,
    streak_days: i64,
    show_streak: bool,
    due_now: i64,
    learned_cards: i64,
    total_cards: i64,
}

/// Lernstatistik der letzten 30 Tage (alles lokal).
#[tauri::command]
fn stats_overview(tz_offset_secs: i64) -> CmdResult<StatsDto> {
    let (db, dir) = open_db()?;
    let s = db
        .learning_stats(now_secs(), tz_offset_secs)
        .map_err(|e| e.to_string())?;
    let show_streak = settings::AppSettings::load(&dir)
        .map_err(|e| e.to_string())?
        .show_streak;
    Ok(StatsDto {
        days: s
            .days
            .into_iter()
            .map(|d| DayStatDto {
                day: d.day,
                cards: d.cards,
                secs: d.secs,
            })
            .collect(),
        streak_days: s.streak_days,
        show_streak,
        due_now: s.due_now,
        learned_cards: s.learned_cards,
        total_cards: s.total_cards,
    })
}

/// Lernzeit einer Sitzung speichern (aktive Zeit, von der Oberfläche gemessen).
#[tauri::command]
fn study_session_save(
    subject_id: Option<String>,
    started_at: i64,
    duration_secs: i64,
    cards: i64,
) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.record_study_session(subject_id.as_deref(), started_at, duration_secs, cards)
        .map_err(|e| e.to_string())
}

/// Lernserie anzeigen?
#[tauri::command]
fn settings_get_streak() -> CmdResult<bool> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    Ok(settings::AppSettings::load(&dir)
        .map_err(|e| e.to_string())?
        .show_streak)
}

/// Lernserie ein- oder ausblenden.
#[tauri::command]
fn settings_set_streak(show: bool) -> CmdResult<bool> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    settings::set_show_streak(&dir, show)
        .map(|s| s.show_streak)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct BrowseCardDto {
    id: String,
    front: String,
    back: String,
    sources: Vec<String>,
    flagged: Option<String>,
    model: Option<String>,
    model_kind: Option<&'static str>,
}

/// Alle Karten eines Fachs, auch gemeldete.
#[tauri::command]
fn cards_list(subject_id: String) -> CmdResult<Vec<BrowseCardDto>> {
    let (db, _) = open_db()?;
    Ok(study::browse(&db, &subject_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|c| BrowseCardDto {
            id: c.id,
            front: c.front,
            back: c.back,
            sources: c.sources,
            flagged: c.flagged,
            model_kind: model_kind(c.generator_model.as_deref()),
            model: c.generator_model,
        })
        .collect())
}

/// Karten mit diesen IDs (z.B. frisch erzeugte) samt Quellen.
#[tauri::command]
fn cards_by_ids(ids: Vec<String>) -> CmdResult<Vec<BrowseCardDto>> {
    let (db, _) = open_db()?;
    Ok(study::cards_by_ids(&db, &ids)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|c| BrowseCardDto {
            id: c.id,
            front: c.front,
            back: c.back,
            sources: c.sources,
            flagged: c.flagged,
            model_kind: model_kind(c.generator_model.as_deref()),
            model: c.generator_model,
        })
        .collect())
}

/// Noch nicht gelernte Karten verwerfen. Gibt die Zahl gelöschter Karten zurück.
#[tauri::command]
fn cards_discard(ids: Vec<String>) -> CmdResult<usize> {
    let (mut db, _) = open_db()?;
    study::discard_cards(&mut db, &ids).map_err(|e| e.to_string())
}

/// Frisch erzeugten Lernzettel verwerfen.
#[tauri::command]
fn sheet_discard(id: String) -> CmdResult<()> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    assistant::discard_sheet(&dir, &id).map_err(|e| e.to_string())
}

/// Meldung einer Karte zurücknehmen.
#[tauri::command]
fn cards_restore(card_id: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    study::restore_card(&mut db, &card_id).map_err(|e| e.to_string())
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

#[derive(Serialize)]
struct ProbeRefDto {
    id: String,
    title: String,
    minutes: Option<i64>,
}

#[derive(Serialize)]
struct AssessmentDto {
    id: String,
    subject_id: String,
    subject: String,
    title: String,
    kind: String,
    kind_label: String,
    due_date: Option<String>,
    /// Tage bis zum Termin (negativ = vorbei), `None` ohne Datum.
    days_left: Option<i64>,
    topics: Vec<String>,
    notes: String,
    status: String,
    done_topics: Vec<String>,
    grade: Option<String>,
    result_notes: String,
    /// Titel der Fotos/Materialien, die zur Arbeit gehören.
    materials: Vec<String>,
    /// Probearbeiten dieser Arbeit (ID, Titel).
    probes: Vec<ProbeRefDto>,
}

#[derive(serde::Deserialize)]
struct AssessmentInputDto {
    subject_id: String,
    title: String,
    kind: String,
    due_date: Option<String>,
    topics: Vec<String>,
    notes: String,
    status: Option<String>,
}

fn assessment_dto(db: &Db, a: learnbro_core::assessment::Assessment, today: i64) -> AssessmentDto {
    let subject = db
        .list_subjects()
        .ok()
        .and_then(|l| l.into_iter().find(|s| s.id == a.subject_id))
        .map(|s| s.name)
        .unwrap_or_default();
    let materials = db.assessment_items(&a.id).unwrap_or_default();
    let a_id = a.id.clone();
    AssessmentDto {
        days_left: a
            .due_date
            .as_deref()
            .and_then(|d| learnbro_core::assessment::days_until(d, today).ok()),
        kind_label: learnbro_core::assessment::kind_label(&a.kind).to_string(),
        id: a.id,
        subject_id: a.subject_id,
        subject,
        title: a.title,
        kind: a.kind,
        due_date: a.due_date,
        topics: a.topics,
        notes: a.notes,
        status: a.status,
        done_topics: a.done_topics,
        grade: a.grade,
        result_notes: a.result_notes,
        materials: materials.into_iter().map(|(_, t)| t).collect(),
        probes: db
            .assessment_exams(&a_id)
            .unwrap_or_default()
            .into_iter()
            .map(|(id, title, minutes)| ProbeRefDto { id, title, minutes })
            .collect(),
    }
}

fn input_of(i: AssessmentInputDto) -> learnbro_core::assessment::AssessmentInput {
    learnbro_core::assessment::AssessmentInput {
        subject_id: i.subject_id,
        title: i.title,
        kind: i.kind,
        due_date: i.due_date,
        topics: i.topics,
        notes: i.notes,
        status: i.status,
    }
}

/// Arbeiten, nach Datum sortiert, optional eines Fachs.
#[tauri::command]
fn assessment_list(
    subject_id: Option<String>,
    tz_offset_secs: i64,
) -> CmdResult<Vec<AssessmentDto>> {
    let (db, _) = open_db()?;
    let today = (now_secs() + tz_offset_secs).div_euclid(86_400);
    Ok(db
        .assessment_list(subject_id.as_deref())
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|a| assessment_dto(&db, a, today))
        .collect())
}

/// Arbeit anlegen.
#[tauri::command]
fn assessment_create(input: AssessmentInputDto) -> CmdResult<String> {
    let (mut db, _) = open_db()?;
    db.assessment_create(&input_of(input))
        .map(|a| a.id)
        .map_err(|e| e.to_string())
}

/// Arbeit ändern.
#[tauri::command]
fn assessment_update(id: String, input: AssessmentInputDto) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.assessment_update(&id, &input_of(input))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Arbeit löschen.
#[tauri::command]
fn assessment_delete(id: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.assessment_delete(&id).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ProbeMadeDto {
    exam_id: String,
    title: String,
    questions: usize,
    dropped: Vec<String>,
    fixed: usize,
    time_limit_minutes: Option<i64>,
    model: String,
}

/// Probearbeit aus den Themen einer Arbeit erzeugen. Sendet `gen-step` wie die Generatoren.
#[allow(clippy::too_many_arguments)] // flache Argumente, wie sie die Oberfläche schickt
#[tauri::command]
async fn probe_make(
    app: tauri::AppHandle,
    id: String,
    count: usize,
    types: Vec<String>,
    difficulty: String,
    minutes: Option<i64>,
    points: Option<u32>,
    ai: Option<String>,
) -> CmdResult<ProbeMadeDto> {
    use learnbro_core::model::{Difficulty, QuestionType};
    use tauri::Emitter;
    let ai = provider_of(ai)?;
    let types = types
        .iter()
        .map(|t| QuestionType::parse(t).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let opts = learnbro_core::probe::ProbeOptions {
        count,
        types,
        difficulty: Difficulty::parse(&difficulty).map_err(|e| e.to_string())?,
        time_limit_minutes: minutes.filter(|m| *m > 0),
        total_points: points,
        critic: true,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::make_probe(&dir, &id, &opts, ai, &mut |step| {
            let _ = app.emit("gen-step", step);
        })
        .map_err(|e| e.to_string())?;
        Ok(ProbeMadeDto {
            exam_id: made.exam_id,
            title: made.title,
            questions: made.questions,
            dropped: made.dropped,
            fixed: made.fixed,
            time_limit_minutes: made.time_limit_minutes,
            model: made.model,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Übungsblatt („Arbeit“) aus Fach, Material oder Thema erzeugen, ohne eingetragene Arbeit (#175).
/// Sendet `gen-step` wie die Generatoren.
#[allow(clippy::too_many_arguments)] // flache Argumente, wie sie die Oberfläche schickt
#[tauri::command]
async fn exam_make(
    app: tauri::AppHandle,
    subject_id: String,
    kind: String,
    value: String,
    items: Option<Vec<String>>,
    count: usize,
    types: Vec<String>,
    difficulty: String,
    minutes: Option<i64>,
    ai: Option<String>,
    title: Option<String>,
) -> CmdResult<ProbeMadeDto> {
    use learnbro_core::model::{Difficulty, QuestionType};
    use tauri::Emitter;
    let source = source_of(&kind, &value, &items.unwrap_or_default())?;
    let types = types
        .iter()
        .map(|t| QuestionType::parse(t).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let req = assistant::ExamRequest {
        count,
        types,
        difficulty: Difficulty::parse(&difficulty).map_err(|e| e.to_string())?,
        time_limit_minutes: minutes.filter(|m| *m > 0),
        ai: provider_of(ai)?,
        title,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::make_exam(&dir, &subject_id, &source, &req, &mut |step| {
            let _ = app.emit("gen-step", step);
        })
        .map_err(|e| e.to_string())?;
        Ok(ProbeMadeDto {
            exam_id: made.exam_id,
            title: made.title,
            questions: made.questions,
            dropped: made.dropped,
            fixed: made.fixed,
            time_limit_minutes: made.time_limit_minutes,
            model: made.model,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct QuestionCheckDto {
    question_id: String,
    prompt: String,
    /// `match`, `differs` oder `unclear`
    verdict: &'static str,
    other_answer: String,
    reference: String,
    note: String,
}

#[derive(Serialize)]
struct CrossCheckDto {
    checks: Vec<QuestionCheckDto>,
    model: String,
    local: bool,
}

/// Eine zweite KI löst jede Aufgabe selbst und vergleicht mit der Musterlösung (#175).
/// Sendet je Aufgabe das Ereignis `crosscheck-progress` mit `[fertig, gesamt]`.
#[tauri::command]
async fn exam_crosscheck(
    app: tauri::AppHandle,
    exam_id: String,
    ai: Option<String>,
) -> CmdResult<CrossCheckDto> {
    use tauri::Emitter;
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let r = assistant::crosscheck_exam(&dir, &exam_id, ai, &mut |done, total| {
            let _ = app.emit("crosscheck-progress", (done, total));
        })
        .map_err(|e| e.to_string())?;
        Ok(CrossCheckDto {
            model: r.model,
            local: r.local,
            checks: r
                .checks
                .into_iter()
                .map(|c| QuestionCheckDto {
                    question_id: c.question_id,
                    prompt: c.prompt,
                    verdict: c.verdict.as_str(),
                    other_answer: c.other_answer,
                    reference: c.reference,
                    note: c.note,
                })
                .collect(),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct LightDto {
    topic: String,
    /// `green`, `yellow`, `red` oder `gray`
    light: &'static str,
    label: &'static str,
    cards: i64,
    answers: i64,
    failures: i64,
    explanation: String,
}

/// Fortschritts-Ampel je Thema einer Arbeit (Schätzung aus Karten- und Prüfungsantworten).
#[tauri::command]
fn assessment_lights(id: String) -> CmdResult<Vec<LightDto>> {
    let (db, _) = open_db()?;
    Ok(learnbro_core::ampel::for_assessment(&db, &id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|l| LightDto {
            topic: l.topic,
            light: l.light.as_str(),
            label: l.light.label(),
            cards: l.cards,
            answers: l.answers,
            failures: l.failures,
            explanation: l.explanation,
        })
        .collect())
}

#[derive(Serialize)]
struct PhotoDto {
    text: String,
    warning: Option<String>,
}

/// Foto lesen (OCR). Speichert nichts: der Text wird zuerst gezeigt und kann korrigiert werden.
#[tauri::command]
async fn photo_recognize(path: String) -> CmdResult<PhotoDto> {
    tauri::async_runtime::spawn_blocking(move || {
        let r = learnbro_core::import::photo::recognize(
            std::path::Path::new(&path),
            &learnbro_core::parse::ocr::TesseractCli::default(),
            learnbro_core::import::photo::MAX_PHOTO_BYTES,
        )
        .map_err(|e| e.to_string())?;
        Ok(PhotoDto {
            text: r.text,
            warning: r.warning,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Den (korrigierten) Text als Material der Arbeit speichern.
#[tauri::command]
fn photo_save(id: String, title: String, text: String) -> CmdResult<String> {
    let (mut db, _) = open_db()?;
    learnbro_core::import::photo::save(&mut db, &id, &title, &text).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct NextAssessmentDto {
    id: String,
    title: String,
    kind_label: String,
    subject: String,
    subject_id: String,
    due_date: String,
    days_left: i64,
    /// Themen, die heute im Lernplan stehen (Anzeigetext, „wiederholen“ markiert).
    today: Vec<String>,
    open_topics: usize,
    /// Sachlicher Hinweis zum Stand des Plans, ohne Vorwurf.
    note: Option<String>,
}

fn next_assessment_of(db: &Db, tz_offset_secs: i64) -> CmdResult<Option<NextAssessmentDto>> {
    let today = (now_secs() + tz_offset_secs).div_euclid(86_400);
    let list = db.assessment_list(None).map_err(|e| e.to_string())?;
    let Some(a) = learnbro_core::assessment::next_upcoming(&list, today) else {
        return Ok(None);
    };
    let analysis =
        learnbro_core::weakness::analyze_subject(db, &a.subject_id).map_err(|e| e.to_string())?;
    let plan =
        learnbro_core::plan::for_assessment(a, &analysis, today).map_err(|e| e.to_string())?;
    let due = a.due_date.clone().unwrap_or_default();
    let days_left =
        learnbro_core::assessment::days_until(&due, today).map_err(|e| e.to_string())?;
    let subject = db
        .list_subjects()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|s| s.id == a.subject_id)
        .map(|s| s.name)
        .unwrap_or_default();
    Ok(Some(NextAssessmentDto {
        today: plan
            .today()
            .iter()
            .map(|e| match e.phase {
                learnbro_core::plan::Phase::Learn => e.topic.clone(),
                learnbro_core::plan::Phase::Review => format!("{} (wiederholen)", e.topic),
            })
            .collect(),
        note: learnbro_core::plan::pace_note(&plan, days_left),
        open_topics: plan.open_topics,
        kind_label: learnbro_core::assessment::kind_label(&a.kind).to_string(),
        id: a.id.clone(),
        title: a.title.clone(),
        subject,
        subject_id: a.subject_id.clone(),
        due_date: due,
        days_left,
    }))
}

/// Nächste Arbeit mit Countdown und dem heutigen Teil des Lernplans (für „Heute“).
#[tauri::command]
fn assessment_next(tz_offset_secs: i64) -> CmdResult<Option<NextAssessmentDto>> {
    let (db, _) = open_db()?;
    next_assessment_of(&db, tz_offset_secs)
}

#[derive(Serialize)]
struct UpcomingDto {
    id: String,
    title: String,
    kind_label: String,
    subject: String,
    days_left: i64,
    topics_total: usize,
    topics_done: usize,
}

/// Die nächsten Arbeiten mit Countdown und Fortschritt der Themen (für „Heute“, #135).
#[tauri::command]
fn assessment_upcoming(tz_offset_secs: i64, limit: usize) -> CmdResult<Vec<UpcomingDto>> {
    let (db, _) = open_db()?;
    let today = (now_secs() + tz_offset_secs).div_euclid(86_400);
    let list = db.assessment_list(None).map_err(|e| e.to_string())?;
    let subjects = db.list_subjects().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for a in learnbro_core::assessment::upcoming(&list, today, limit.clamp(1, 10)) {
        let due = a.due_date.clone().unwrap_or_default();
        let done = a
            .topics
            .iter()
            .filter(|t| {
                a.done_topics
                    .iter()
                    .any(|d| d.trim().eq_ignore_ascii_case(t.trim()))
            })
            .count();
        out.push(UpcomingDto {
            id: a.id.clone(),
            title: a.title.clone(),
            kind_label: learnbro_core::assessment::kind_label(&a.kind).to_string(),
            subject: subjects
                .iter()
                .find(|s| s.id == a.subject_id)
                .map(|s| s.name.clone())
                .unwrap_or_default(),
            days_left: learnbro_core::assessment::days_until(&due, today)
                .map_err(|e| e.to_string())?,
            topics_total: a.topics.len(),
            topics_done: done,
        });
    }
    Ok(out)
}

/// Erhöht der Lernplan das Tagesziel?
#[tauri::command]
fn settings_get_goal_from_plan() -> CmdResult<bool> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    Ok(settings::AppSettings::load(&dir)
        .map_err(|e| e.to_string())?
        .goal_from_plan)
}

/// Lernplan-Beitrag zum Tagesziel ein- oder ausschalten.
#[tauri::command]
fn settings_set_goal_from_plan(on: bool) -> CmdResult<bool> {
    let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
    settings::set_goal_from_plan(&dir, on)
        .map(|s| s.goal_from_plan)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct PlanEntryDto {
    topic: String,
    /// `learn` oder `review`
    phase: &'static str,
}

#[derive(Serialize)]
struct PlanDayDto {
    offset: i64,
    date: String,
    entries: Vec<PlanEntryDto>,
}

#[derive(Serialize)]
struct PlanDto {
    days: Vec<PlanDayDto>,
    open_topics: usize,
    tight: bool,
    no_time: bool,
}

/// Lernplan einer Arbeit bis zum Datum (abgeleitet, wird bei jedem Aufruf neu berechnet).
#[tauri::command]
fn assessment_plan(id: String, tz_offset_secs: i64) -> CmdResult<PlanDto> {
    let (db, _) = open_db()?;
    let a = db
        .assessment_get(&id)
        .map_err(|e| e.to_string())?
        .ok_or("Arbeit nicht gefunden")?;
    let today = (now_secs() + tz_offset_secs).div_euclid(86_400);
    let analysis =
        learnbro_core::weakness::analyze_subject(&db, &a.subject_id).map_err(|e| e.to_string())?;
    let plan =
        learnbro_core::plan::for_assessment(&a, &analysis, today).map_err(|e| e.to_string())?;
    Ok(PlanDto {
        open_topics: plan.open_topics,
        tight: plan.tight,
        no_time: plan.no_time,
        days: plan
            .days
            .into_iter()
            .map(|d| PlanDayDto {
                offset: d.offset,
                date: learnbro_core::assessment::format_date(today + d.offset),
                entries: d
                    .entries
                    .into_iter()
                    .map(|e| PlanEntryDto {
                        topic: e.topic,
                        phase: match e.phase {
                            learnbro_core::plan::Phase::Learn => "learn",
                            learnbro_core::plan::Phase::Review => "review",
                        },
                    })
                    .collect(),
            })
            .collect(),
    })
}

#[derive(Serialize)]
struct SpotsMadeDto {
    recommendations: usize,
    gaps: usize,
    dropped: Vec<String>,
    fixed: usize,
    model: String,
}

/// KI-Themensuche für eine Arbeit (optional nur ein Thema). Sendet `gen-step` wie die Generatoren.
#[tauri::command]
async fn topic_search(
    app: tauri::AppHandle,
    id: String,
    topic: Option<String>,
    ai: Option<String>,
) -> CmdResult<SpotsMadeDto> {
    use tauri::Emitter;
    let ai = provider_of(ai)?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = paths::data_dir(None).map_err(|e| e.to_string())?;
        let made = assistant::find_study_spots(&dir, &id, topic.as_deref(), ai, &mut |step| {
            let _ = app.emit("gen-step", step);
        })
        .map_err(|e| e.to_string())?;
        Ok(SpotsMadeDto {
            recommendations: made.recommendations,
            gaps: made.gaps,
            dropped: made.dropped,
            fixed: made.fixed,
            model: made.model,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct HitDto {
    id: String,
    topic: String,
    /// `must`, `should` oder `could`
    priority: &'static str,
    priority_label: &'static str,
    reason: String,
    done: bool,
    model_kind: Option<&'static str>,
    model: String,
    sources: Vec<String>,
}

#[derive(Serialize)]
struct GapDto {
    topic: String,
    hint: String,
}

#[derive(Serialize)]
struct SpotsDto {
    hits: Vec<HitDto>,
    gaps: Vec<GapDto>,
}

/// Gespeicherte Lernstellen einer Arbeit.
#[tauri::command]
fn topic_hits(id: String) -> CmdResult<SpotsDto> {
    let (db, _) = open_db()?;
    let mut hits = Vec::new();
    for h in db.topic_hits_list(&id).map_err(|e| e.to_string())? {
        hits.push(HitDto {
            sources: learnbro_core::study::source_labels(&db, &h.chunk_ids)
                .map_err(|e| e.to_string())?,
            priority: h.priority.as_str(),
            priority_label: h.priority.label(),
            id: h.id,
            topic: h.topic,
            reason: h.reason,
            done: h.done,
            model_kind: model_kind(Some(&h.model)),
            model: h.model,
        });
    }
    let gaps = db
        .topic_gaps_list(&id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|g| GapDto {
            topic: g.topic,
            hint: g.hint,
        })
        .collect();
    Ok(SpotsDto { hits, gaps })
}

/// Lernstelle abhaken oder wieder öffnen.
#[tauri::command]
fn topic_hit_done(hit_id: String, done: bool) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.topic_hit_set_done(&hit_id, done)
        .map_err(|e| e.to_string())
}

/// Thema einer Arbeit abhaken oder wieder öffnen.
#[tauri::command]
fn assessment_topic_done(id: String, topic: String, done: bool) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.assessment_set_topic_done(&id, &topic, done)
        .map_err(|e| e.to_string())
}

/// Note/Ergebnis und Notizen nach der Arbeit eintragen.
#[tauri::command]
fn assessment_result(id: String, grade: Option<String>, notes: String) -> CmdResult<()> {
    let (mut db, _) = open_db()?;
    db.assessment_set_result(&id, grade.as_deref(), &notes)
        .map_err(|e| e.to_string())
}

/// Neues Fach anlegen.
#[tauri::command]
fn subject_create(name: String) -> CmdResult<SubjectDto> {
    let (db, _) = open_db()?;
    let s = db.create_subject(&name).map_err(|e| e.to_string())?;
    Ok(SubjectDto {
        id: s.id,
        name: s.name,
    })
}

/// Fach umbenennen.
#[tauri::command]
fn subject_rename(subject_id: String, name: String) -> CmdResult<()> {
    let (db, _) = open_db()?;
    db.rename_subject(&subject_id, &name)
        .map_err(|e| e.to_string())
}

/// Leeres Fach löschen (mit Material nicht möglich).
#[tauri::command]
fn subject_delete(subject_id: String) -> CmdResult<()> {
    let (db, _) = open_db()?;
    db.delete_subject(&subject_id).map_err(|e| e.to_string())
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
            assessment_list,
            assessment_create,
            assessment_update,
            assessment_delete,
            assessment_plan,
            assessment_next,
            assessment_upcoming,
            topic_suggestions,
            settings_get_goal_from_plan,
            settings_set_goal_from_plan,
            assessment_lights,
            probe_make,
            photo_recognize,
            photo_save,
            topic_search,
            topic_hits,
            topic_hit_done,
            assessment_topic_done,
            assessment_result,
            subject_create,
            subject_rename,
            subject_delete,
            home,
            study_queue,
            study_answer,
            study_report,
            study_undo,
            card_edit,
            pick_path,
            import_preview,
            import_run,
            sheet_list,
            sheet_get,
            sheet_export,
            chat_ask,
            ai_status,
            ai_provider_status,
            estimate_run,
            ai_set_provider,
            ai_set_task,
            ai_usage,
            ai_price_set,
            ai_price_remove,
            ai_test,
            ai_set_cloud,
            items_of,
            make_cards,
            make_sheet,
            sheet_regenerate,
            ai_partner,
            opinion_compare,
            opinion_feedback,
            opinion_summary,
            sheet_review,
            flag_stats,
            moodle_status,
            moodle_login,
            moodle_logout,
            moodle_courses,
            moodle_import,
            weak_topics,
            material_list,
            material_preview,
            moodle_check,
            moodle_update,
            exam_list,
            exam_make,
            exam_crosscheck,
            exam_load,
            exam_solution,
            exam_grade,
            exam_save_result,
            exam_history,
            exam_to_cards,
            exam_flag,
            ollama_info,
            ollama_apply,
            ollama_pull,
            claude_connect,
            claude_has_key,
            claude_code_info,
            claude_code_apply,
            openai_info,
            openai_connect,
            openai_apply,
            openai_forget,
            claude_forget,
            settings_get_goal,
            settings_set_goal,
            stats_overview,
            study_session_save,
            settings_get_streak,
            settings_set_streak,
            cards_list,
            cards_restore,
            cards_by_ids,
            cards_discard,
            sheet_discard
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
        let h = home_of(&db, 1000, 0, 20).unwrap();
        assert_eq!(h.next_action, "import");
        assert!(h.subjects.is_empty());
        db.create_subject("LF7 (Testdaten)").unwrap();
        let h = home_of(&db, 1000, 0, 20).unwrap();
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
    fn sheet_body_is_escaped_html() {
        let html = learnbro_core::sheet::html::md_to_html("- <script>alert(1)</script> **fett**");
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("<strong>fett</strong>") || html.contains("<b>fett</b>"));
    }

    #[test]
    fn generation_source_is_validated() {
        assert!(source_of("topic", "  ", &[]).is_err());
        assert!(source_of("quatsch", "", &[]).is_err());
        assert!(matches!(
            source_of("topic", " OPC UA ", &[]),
            Ok(assistant::Source::Topic(t)) if t == "OPC UA"
        ));
        assert!(matches!(
            source_of("subject", "", &[]),
            Ok(assistant::Source::Subject)
        ));
        assert!(source_of("items", "", &[]).is_err());
        let ids = vec!["a".to_string(), "b".to_string()];
        assert!(matches!(
            source_of("items", "", &ids),
            Ok(assistant::Source::Items(v)) if v == ids
        ));
        assert!(provider_of(Some("quatsch".into())).is_err());
        assert!(provider_of(Some(String::new())).unwrap().is_none());
        assert!(provider_of(Some("claude".into())).unwrap().is_some());
    }

    #[test]
    fn no_weak_topics_without_reviews() {
        let db = Db::open_in_memory().unwrap();
        db.create_subject("Testfach").unwrap();
        assert!(weak_of(&db, 5).unwrap().is_empty());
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
