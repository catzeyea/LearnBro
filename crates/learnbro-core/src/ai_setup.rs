//! KI einrichten für die Oberfläche (#76): lokales Ollama (Modelle ansehen,
//! empfohlenes Modell laden, wählen) und Claude-API-Key. Dieselbe Logik wie
//! `learnbro ai setup`, ohne Terminal.
//!
//! API-Keys gehen nur in den Schlüsselbund ([`TokenStore`]), nie in Dateien oder Fehlertexte.

use std::path::Path;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::hardware::{self, Placement};
use crate::llm::config::{AiConfig, ProviderChoice};
use crate::llm::keys::{self, KeyProvider};
use crate::llm::ollama::OllamaProvider;
use crate::llm::DEFAULT_TIMEOUT;
use crate::moodle::token_store::TokenStore;
use crate::secret::Secret;

/// Bevorzugte lokale Modelle, in dieser Reihenfolge (wie in der CLI).
const PREFERRED: &[&str] = &["gpt-oss:20b", "qwen3:8b"];

/// Ein Modell in Ollama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub name: String,
    pub size_bytes: u64,
    /// Sieht nach einem Embedding-Modell aus (für „Fragen stellen“).
    pub embedding: bool,
}

/// Zustand von Rechner und Ollama.
#[derive(Debug, Clone, PartialEq)]
pub struct OllamaInfo {
    pub url: String,
    pub reachable: bool,
    /// Wenn nicht erreichbar: warum, in Alltagssprache.
    pub error: Option<String>,
    pub models: Vec<ModelInfo>,
    pub chat_model: Option<String>,
    pub embed_model: Option<String>,
    pub ram_gb: Option<f64>,
    pub vram_gb: Option<f64>,
    pub gpu: Option<String>,
    /// Empfohlenes Chat-Modell für diesen Rechner.
    pub recommended: Option<String>,
    pub recommendation_reason: String,
    /// Ohne passende GPU: Hinweis, dass Cloud-KI sinnvoller sein kann.
    pub slow_warning: bool,
}

fn is_embed(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("embed") || n.contains("bge") || n.contains("minilm")
}

/// Liest Hardware und Ollama-Zustand. Fehler beim Erreichen von Ollama sind
/// kein Fehler dieser Funktion, sondern stehen im Ergebnis.
pub fn ollama_info(data_dir: &Path) -> Result<OllamaInfo> {
    let cfg = AiConfig::load(data_dir)?;
    let hw = hardware::detect();
    let vram_mb = hw.best_vram_mb();
    let rec = hardware::recommend(vram_mb, hw.ram_mb);
    let probe = OllamaProvider::new(&cfg.ollama.url, "-", Duration::from_secs(5))?;
    let (reachable, error, models) = match probe.list_models() {
        Ok(m) => (
            true,
            None,
            m.into_iter()
                .map(|m| ModelInfo {
                    embedding: is_embed(&m.name),
                    name: m.name,
                    size_bytes: m.size,
                })
                .collect(),
        ),
        Err(e) => (false, Some(e.to_string()), Vec::new()),
    };
    Ok(OllamaInfo {
        url: cfg.ollama.url.clone(),
        reachable,
        error,
        models,
        chat_model: cfg.ollama.model.clone(),
        embed_model: cfg.ollama.embed_model.clone(),
        ram_gb: hw.ram_mb.map(|r| r as f64 / 1024.0),
        vram_gb: vram_mb.map(|v| v as f64 / 1024.0),
        gpu: hw.gpus.first().map(|g| g.name.clone()),
        recommended: rec.model.map(|m| m.tag.to_string()),
        recommendation_reason: rec.reason,
        slow_warning: rec.placement == Some(Placement::Cpu),
    })
}

/// Wählt Chat- und (optional) Embedding-Modell und macht Ollama zum Standard.
/// Beide Modelle müssen in Ollama vorhanden sein.
pub fn ollama_apply(data_dir: &Path, model: &str, embed_model: Option<&str>) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    let probe = OllamaProvider::new(&cfg.ollama.url, "-", Duration::from_secs(5))?;
    let have = probe.list_models()?;
    let has = |m: &str| have.iter().any(|x| x.name == m);
    if !has(model) {
        return Err(Error::InvalidInput(format!(
            "Modell „{model}“ ist nicht in Ollama, lade es zuerst herunter."
        )));
    }
    if let Some(e) = embed_model.filter(|e| !e.is_empty()) {
        if !has(e) {
            return Err(Error::InvalidInput(format!(
                "Modell „{e}“ ist nicht in Ollama, lade es zuerst herunter."
            )));
        }
        cfg.ollama.embed_model = Some(e.to_string());
    }
    cfg.ollama.model = Some(model.to_string());
    cfg.provider = ProviderChoice::Ollama;
    cfg.save(data_dir)
}

/// Schlägt ein Modell vor, wenn noch keines gewählt ist: bevorzugte zuerst,
/// sonst das erste, das kein Embedding-Modell ist.
pub fn suggest_chat_model(models: &[ModelInfo]) -> Option<String> {
    PREFERRED
        .iter()
        .find(|p| models.iter().any(|m| m.name == **p))
        .map(|p| p.to_string())
        .or_else(|| models.iter().find(|m| !m.embedding).map(|m| m.name.clone()))
}

/// Lädt ein Modell in Ollama (`ollama pull`). `on_progress(Text, Prozent)`.
/// Nur Namen, die wie Modellnamen aussehen, werden angenommen.
pub fn ollama_pull(
    data_dir: &Path,
    model: &str,
    on_progress: &mut dyn FnMut(&str, Option<f64>),
) -> Result<()> {
    let valid = !model.is_empty()
        && model.len() <= 100
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '-' | '_' | '/'));
    if !valid {
        return Err(Error::InvalidInput("Ungültiger Modellname.".into()));
    }
    let cfg = AiConfig::load(data_dir)?;
    // Downloads dauern: großzügiges Zeitlimit statt des Standards.
    let puller = OllamaProvider::new(&cfg.ollama.url, "-", Duration::from_secs(4 * 3600))?;
    puller.pull(model, &mut |p| {
        let pct = match (p.completed, p.total) {
            (Some(c), Some(t)) if t > 0 => Some(100.0 * c as f64 / t as f64),
            _ => None,
        };
        on_progress(&p.status, pct);
    })
}

/// Speichert einen Claude-API-Key im Schlüsselbund, wenn er bei Anthropic gültig
/// ist, und macht Claude zum Standard. `verify_base` nur für Tests mit Mock-Server.
pub fn claude_connect(
    data_dir: &Path,
    store: &dyn TokenStore,
    key: Secret<String>,
    verify_base: Option<&str>,
) -> Result<String> {
    if key.expose().trim().is_empty() {
        return Err(Error::InvalidInput("Bitte den API-Key eingeben.".into()));
    }
    let trimmed = Secret::new(key.expose().trim().to_string());
    match verify_base {
        Some(base) => keys::verify_key_at(KeyProvider::Claude, base, &trimmed, DEFAULT_TIMEOUT)?,
        None => keys::verify_key(KeyProvider::Claude, &trimmed, Duration::from_secs(30))?,
    }
    keys::store_key(store, KeyProvider::Claude, &trimmed)?;
    let mut cfg = AiConfig::load(data_dir)?;
    cfg.provider = ProviderChoice::Claude;
    let name = cfg.provider(store)?.name();
    cfg.save(data_dir)?;
    Ok(name)
}

/// Ist ein Claude-Key gespeichert?
pub fn claude_has_key(store: &dyn TokenStore) -> Result<bool> {
    keys::has_key(store, KeyProvider::Claude)
}

/// Entfernt den gespeicherten Claude-Key.
pub fn claude_forget(store: &dyn TokenStore) -> Result<()> {
    keys::forget_key(store, KeyProvider::Claude)
}

/// Modelle, die Claude Code laut Doku als Alias versteht (`--model`). Die Aliase zeigen auf die
/// jeweils neueste Version; vollständige Modellnamen sind ebenfalls erlaubt, aber nicht in der Liste.
/// Quelle: https://code.claude.com/docs/en/model-config#model-aliases
pub const CLAUDE_CODE_ALIASES: &[(&str, &str)] = &[
    ("sonnet", "Sonnet: für leichtere, klar umrissene Aufgaben"),
    (
        "opus",
        "Opus: Empfehlung für schwierige, mehrstufige Aufgaben",
    ),
    ("haiku", "Haiku: schnell und sparsam, für einfache Aufgaben"),
    (
        "fable",
        "Fable: das stärkste Modell, für sehr große Aufgaben",
    ),
];

/// Zustand von Claude Code (Abo) für die Einstellungen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeCodeInfo {
    pub program: String,
    /// Programm ließ sich starten (installiert und im `PATH`).
    pub installed: bool,
    pub version: Option<String>,
    /// Fehlertext, wenn es sich nicht starten ließ.
    pub error: Option<String>,
    pub logged_in: bool,
    /// Anmeldeart laut `claude auth status`, z.B. `claude.ai`.
    pub method: Option<String>,
    /// Angemeldet mit einem Claude-Abo (nicht mit API-Key).
    pub subscription: bool,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Claude Code ist der Standard-Anbieter.
    pub active: bool,
}

/// Prüft, ob Claude Code installiert und angemeldet ist. Fasst keine Zugangsdaten an.
pub fn claude_code_info(data_dir: &Path) -> Result<ClaudeCodeInfo> {
    let cfg = AiConfig::load(data_dir)?;
    let mut info = ClaudeCodeInfo {
        program: cfg.claude_code.program.clone(),
        installed: false,
        version: None,
        error: None,
        logged_in: false,
        method: None,
        subscription: false,
        model: cfg.claude_code.model.clone(),
        effort: cfg.claude_code.effort.clone(),
        active: cfg.provider == ProviderChoice::ClaudeCode,
    };
    let p = match cfg.claude_code() {
        Ok(p) => p,
        Err(e) => {
            info.error = Some(e.to_string());
            return Ok(info);
        }
    };
    match p.version() {
        Ok(v) => {
            info.installed = true;
            info.version = Some(v);
        }
        Err(e) => {
            info.error = Some(e.to_string());
            return Ok(info);
        }
    }
    if let Ok(a) = p.auth_status() {
        info.logged_in = a.logged_in;
        info.subscription = a.uses_subscription();
        info.method = a.method;
    }
    Ok(info)
}

/// Übernimmt Modell (Alias oder Name) und Denktiefe für Claude Code und macht es zum Standard.
/// Verlangt, dass Claude Code läuft und angemeldet ist. `None`/leer = Standard von Claude Code.
pub fn claude_code_apply(data_dir: &Path, model: Option<&str>, effort: Option<&str>) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    cfg.claude_code.model = model
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .map(str::to_string);
    cfg.claude_code.effort = effort.filter(|e| !e.is_empty()).map(str::to_string);
    let p = cfg.claude_code()?;
    p.version()?;
    if !p.auth_status()?.logged_in {
        return Err(Error::InvalidInput(
            "Claude Code ist nicht angemeldet. Starte `claude` im Terminal und melde dich mit deinem Claude-Abo an.".into(),
        ));
    }
    cfg.provider = ProviderChoice::ClaudeCode;
    cfg.save(data_dir)
}

#[cfg(test)]
mod tests {
    use mockito::Server;

    use super::*;
    use crate::moodle::token_store::MemoryTokenStore;

    /// Alle Antworten SYNTHETISCH.
    fn temp_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lb_aisetup_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn cfg_with_url(dir: &Path, url: &str) {
        let mut cfg = AiConfig::default();
        cfg.ollama.url = url.into();
        cfg.save(dir).unwrap();
    }

    #[test]
    fn ollama_info_reports_unreachable_without_failing() {
        let dir = temp_dir();
        cfg_with_url(&dir, "http://127.0.0.1:1");
        let i = ollama_info(&dir).unwrap();
        assert!(!i.reachable);
        assert!(i.error.is_some());
        assert!(i.models.is_empty());
        assert!(!i.recommendation_reason.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_checks_models_and_sets_ollama_as_default() {
        let mut server = Server::new();
        let _m = server
            .mock("GET", "/api/tags")
            .with_body(r#"{"models":[{"name":"synth-chat:8b","size":5200000000},{"name":"synth-embed","size":600000000}]}"#)
            .expect_at_least(1)
            .create();
        let dir = temp_dir();
        cfg_with_url(&dir, &server.url());
        let info = ollama_info(&dir).unwrap();
        assert!(info.reachable);
        assert_eq!(info.models.len(), 2);
        assert!(info.models[1].embedding);
        assert_eq!(suggest_chat_model(&info.models).unwrap(), "synth-chat:8b");

        assert!(ollama_apply(&dir, "gibt-es-nicht", None).is_err());
        assert!(ollama_apply(&dir, "synth-chat:8b", Some("fehlt")).is_err());
        ollama_apply(&dir, "synth-chat:8b", Some("synth-embed")).unwrap();
        let cfg = AiConfig::load(&dir).unwrap();
        assert_eq!(cfg.ollama.model.as_deref(), Some("synth-chat:8b"));
        assert_eq!(cfg.ollama.embed_model.as_deref(), Some("synth-embed"));
        assert_eq!(cfg.provider, ProviderChoice::Ollama);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pull_rejects_odd_model_names() {
        let dir = temp_dir();
        for bad in ["", "a b", "x;rm -rf", "../../etc"] {
            assert!(ollama_pull(&dir, bad, &mut |_, _| {}).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn claude_key_is_verified_stored_in_keyring_only_and_not_leaked() {
        let mut server = Server::new();
        let _ok = server
            .mock("GET", "/v1/models?limit=1")
            .match_header("x-api-key", "SYNTH-key-ok")
            .with_body(r#"{"data":[]}"#)
            .create();
        let _bad = server
            .mock("GET", "/v1/models?limit=1")
            .match_header("x-api-key", "SYNTH-key-bad")
            .with_status(401)
            .with_body(r#"{"error":{"type":"authentication_error","message":"invalid x-api-key"}}"#)
            .create();
        let dir = temp_dir();
        let store = MemoryTokenStore::default();
        let e = claude_connect(
            &dir,
            &store,
            Secret::new("SYNTH-key-bad".into()),
            Some(&server.url()),
        )
        .unwrap_err();
        assert!(!e.to_string().contains("SYNTH-key-bad"));
        assert!(!claude_has_key(&store).unwrap());

        let name = claude_connect(
            &dir,
            &store,
            Secret::new("  SYNTH-key-ok ".into()),
            Some(&server.url()),
        )
        .unwrap();
        assert!(name.to_lowercase().contains("claude"), "{name}");
        assert!(claude_has_key(&store).unwrap());
        let cfg_file = std::fs::read_to_string(crate::llm::config::config_path(&dir)).unwrap();
        assert!(!cfg_file.contains("SYNTH-key-ok"));
        assert_eq!(
            AiConfig::load(&dir).unwrap().provider,
            ProviderChoice::Claude
        );
        claude_forget(&store).unwrap();
        assert!(!claude_has_key(&store).unwrap());
        assert!(claude_connect(&dir, &store, Secret::new(" ".into()), None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ein „claude“-Ersatz, der Version und Anmeldestatus nach Vorgabe ausgibt.
    fn fake_claude(dir: &Path, auth_json: &str) {
        use std::os::unix::fs::PermissionsExt;
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n--version) echo '9.9.9 (Claude Code)';;\nauth) echo '{auth_json}';;\nesac\n"
        );
        let p = dir.join("claude");
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut cfg = AiConfig::load(dir).unwrap();
        cfg.claude_code.program = p.display().to_string();
        cfg.save(dir).unwrap();
    }

    #[test]
    fn claude_code_info_tells_missing_login_and_subscription() {
        let dir = temp_dir();
        let mut cfg = AiConfig::default();
        cfg.claude_code.program = dir.join("gibt-es-nicht").display().to_string();
        cfg.save(&dir).unwrap();
        let i = claude_code_info(&dir).unwrap();
        assert!(!i.installed && i.error.is_some() && !i.logged_in);
        assert!(claude_code_apply(&dir, None, None).is_err());
        assert_eq!(
            AiConfig::load(&dir).unwrap().provider,
            ProviderChoice::Ollama
        );

        fake_claude(&dir, r#"{"authMethod":"none"}"#);
        let i = claude_code_info(&dir).unwrap();
        assert!(i.installed && !i.logged_in);
        assert_eq!(i.version.as_deref(), Some("9.9.9 (Claude Code)"));
        let e = claude_code_apply(&dir, Some("sonnet"), None).unwrap_err();
        assert!(e.to_string().contains("nicht angemeldet"));

        fake_claude(&dir, r#"{"authMethod":"claude.ai"}"#);
        let i = claude_code_info(&dir).unwrap();
        assert!(i.logged_in && i.subscription && !i.active);
        assert!(claude_code_apply(&dir, Some("--evil"), None).is_err());
        claude_code_apply(&dir, Some(" sonnet "), Some("high")).unwrap();
        let cfg = AiConfig::load(&dir).unwrap();
        assert_eq!(cfg.provider, ProviderChoice::ClaudeCode);
        assert_eq!(cfg.claude_code.model.as_deref(), Some("sonnet"));
        assert_eq!(cfg.claude_code.effort.as_deref(), Some("high"));
        assert!(claude_code_apply(&dir, None, Some("riesig")).is_err());
        // Standard von Claude Code: leere Auswahl
        claude_code_apply(&dir, Some(""), Some("")).unwrap();
        let cfg = AiConfig::load(&dir).unwrap();
        assert!(cfg.claude_code.model.is_none() && cfg.claude_code.effort.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
