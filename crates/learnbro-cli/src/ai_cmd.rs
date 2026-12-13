//! `learnbro ai …` – KI einrichten (Ollama lokal oder Claude-API) und testen.

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::llm::claude;
use learnbro_core::llm::config::{AiConfig, ProviderChoice, Purpose};
use learnbro_core::llm::keys::{self, KeyProvider};
use learnbro_core::llm::openai::{self, JsonMode};
use learnbro_core::llm::usage::{self, Metered, Price, UsageLog};
use learnbro_core::llm::{self, ChatRequest, LlmProvider, Locality, DEFAULT_TIMEOUT};
use learnbro_core::moodle::token_store::KeyringStore;
use learnbro_core::{paths, Db, Secret};

use crate::moodle_cmd::human_size;

#[derive(Subcommand)]
pub enum AiCommand {
    /// KI einrichten
    #[command(subcommand)]
    Setup(SetupCommand),
    /// Listet die Modelle des eingerichteten OpenAI-kompatiblen Anbieters
    Models,
    /// Verbrauch (Token) und geschätzte Kosten je Anbieter und Modell
    Usage {
        /// Nur der laufende Kalendermonat (UTC)
        #[arg(long)]
        month: bool,
    },
    /// Preise pro Modell für die Kostenschätzung (von dir gepflegt)
    #[command(subcommand)]
    Price(PriceCommand),
    /// Prüft den Rechner (GPU/VRAM, RAM), ob Ollama läuft, und empfiehlt ein Modell
    Hardware {
        /// VRAM in GB von Hand angeben (wenn nicht erkannt)
        #[arg(long)]
        vram: Option<f64>,
        /// Arbeitsspeicher in GB von Hand angeben
        #[arg(long)]
        ram: Option<f64>,
        /// Modell laden (`ollama pull`): ohne Namen das empfohlene
        #[arg(long, value_name = "MODELL", num_args = 0..=1, default_missing_value = "")]
        pull: Option<String>,
    },
    /// Zeigt Anbieter, Modell, Erreichbarkeit und Cloud-Erlaubnis der Fächer
    Status,
    /// Wechselt den Anbieter (ohne neu einzurichten)
    /// Wechselt den Standard-Anbieter oder den Anbieter für eine Aufgabe (--for).
    /// `standard` mit --for setzt die Aufgabe auf den Standard zurück.
    Use {
        #[arg(value_enum)]
        provider: UseChoice,
        /// Nur für diese Aufgabe
        #[arg(long = "for", value_enum)]
        purpose: Option<PurposeArg>,
    },
    /// Testfrage an die KI. Mit --subject gilt die Cloud-Erlaubnis des Fachs.
    Ask {
        /// Die Frage
        prompt: String,
        /// Fach, dessen Datenschutz-Einstellung gilt
        #[arg(long)]
        subject: Option<String>,
    },
    /// Erlaubt Cloud-KI für ein Fach (Textausschnitte gehen an den Anbieter)
    AllowCloud { subject: String },
    /// Verbietet Cloud-KI für ein Fach wieder (Standard)
    DenyCloud { subject: String },
    /// API-Keys der Cloud-Anbieter verwalten (Schlüsselbund)
    #[command(subcommand)]
    Key(KeyCommand),
    /// Löscht den Claude-API-Key (wie `ai key forget claude`)
    #[command(hide = true)]
    ForgetKey,
}

#[derive(Subcommand)]
pub enum KeyCommand {
    /// Zeigt, für welche Anbieter ein Key gespeichert ist
    List,
    /// Fragt nach dem Key, prüft ihn beim Anbieter und speichert ihn
    Set {
        /// Anbieter, z.B. claude
        provider: String,
        /// Key nicht beim Anbieter prüfen (z.B. offline)
        #[arg(long)]
        no_check: bool,
    },
    /// Löscht den Key aus dem Schlüsselbund
    Forget {
        /// Anbieter, z.B. claude
        provider: String,
    },
}

#[derive(Subcommand)]
pub enum PriceCommand {
    /// Preis eines Modells setzen (pro Million Token, Zahlen mit Punkt: 2.5)
    Set {
        /// Modellname wie in `ai usage`
        model: String,
        /// Preis je 1 Mio. Eingabe-Token
        #[arg(long)]
        input: f64,
        /// Preis je 1 Mio. Ausgabe-Token
        #[arg(long)]
        output: f64,
        /// Währung (nur Anzeige)
        #[arg(long, default_value = "USD")]
        currency: String,
    },
    /// Zeigt die hinterlegten Preise
    List,
    /// Entfernt den Preis eines Modells
    Remove { model: String },
}

#[derive(Subcommand)]
pub enum SetupCommand {
    /// Lokale KI über Ollama (empfohlen, nichts verlässt den Rechner)
    Ollama {
        /// Adresse von Ollama
        #[arg(long)]
        url: Option<String>,
        /// Modell (Standard: gpt-oss:20b, falls vorhanden, sonst das erste)
        #[arg(long)]
        model: Option<String>,
        /// Embedding-Modell für den Fach-Chat (Standard: erstes Modell mit „embed“ im Namen)
        #[arg(long)]
        embed_model: Option<String>,
    },
    /// Claude über die Anthropic-API (braucht einen API-Key, kein Claude.ai-Abo)
    Claude {
        #[arg(long, default_value = claude::DEFAULT_MODEL)]
        model: String,
        /// Denktiefe: low, medium, high, xhigh, max
        #[arg(long, default_value = claude::DEFAULT_EFFORT)]
        effort: String,
        /// Gespeicherten API-Key ersetzen
        #[arg(long)]
        new_key: bool,
    },
    /// OpenAI und kompatible Anbieter (OpenRouter, OmniRoute, Mistral, Groq, Gemini, LM Studio, llama.cpp)
    Openai {
        /// Bekannter Anbieter: openai, openrouter, omniroute, mistral, groq, gemini, lmstudio, llamacpp
        #[arg(long, conflicts_with = "base_url")]
        preset: Option<String>,
        /// API-Wurzel mit Versionspfad, z.B. https://api.openai.com/v1
        #[arg(long)]
        base_url: Option<String>,
        /// Modell (ohne Angabe: Liste der Modelle des Anbieters ansehen)
        #[arg(long)]
        model: Option<String>,
        /// Statt json_schema nur json_object anfordern (für Anbieter ohne Schema-Unterstützung)
        #[arg(long)]
        json_object: bool,
        /// Lokales Gateway, das an die Cloud weiterleitet (OmniRoute): Key nötig, zählt als Cloud
        #[arg(long)]
        gateway: bool,
        /// Gespeicherten API-Key ersetzen
        #[arg(long)]
        new_key: bool,
    },
    /// Claude über dein eigenes Abo: nutzt das installierte, angemeldete Claude Code (kein API-Key)
    ClaudeCode {
        /// Programm (Standard: claude aus dem PATH)
        #[arg(long)]
        program: Option<String>,
        /// Modell, z.B. sonnet, opus, haiku (Standard: Einstellung von Claude Code)
        #[arg(long)]
        model: Option<String>,
        /// Denktiefe: low, medium, high, xhigh, max (Standard: Einstellung von Claude Code)
        #[arg(long)]
        effort: Option<String>,
    },
}

/// Anbieter auf der Kommandozeile (auch `--ai` bei chat, sheet new, task new).
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Choice {
    Ollama,
    Claude,
    ClaudeCode,
    Openai,
}

impl From<Choice> for ProviderChoice {
    fn from(c: Choice) -> Self {
        match c {
            Choice::Ollama => ProviderChoice::Ollama,
            Choice::Claude => ProviderChoice::Claude,
            Choice::ClaudeCode => ProviderChoice::ClaudeCode,
            Choice::Openai => ProviderChoice::OpenAi,
        }
    }
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum UseChoice {
    Ollama,
    Claude,
    ClaudeCode,
    Openai,
    /// Nur mit --for: zurück zum Standard
    Standard,
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum PurposeArg {
    Chat,
    Sheet,
    Task,
    Critic,
}

impl From<PurposeArg> for Purpose {
    fn from(p: PurposeArg) -> Self {
        match p {
            PurposeArg::Chat => Purpose::Chat,
            PurposeArg::Sheet => Purpose::Sheet,
            PurposeArg::Task => Purpose::Task,
            PurposeArg::Critic => Purpose::Critic,
        }
    }
}

/// Zeitlimit für die Key-Prüfung.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

/// Bevorzugte lokale Modelle, in dieser Reihenfolge.
const PREFERRED: &[&str] = &["gpt-oss:20b", "qwen3:8b"];

pub fn run(cmd: AiCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        AiCommand::Setup(SetupCommand::Ollama {
            url,
            model,
            embed_model,
        }) => setup_ollama(data_dir, url, model, embed_model),
        AiCommand::Setup(SetupCommand::Claude {
            model,
            effort,
            new_key,
        }) => setup_claude(data_dir, model, effort, new_key),
        AiCommand::Setup(SetupCommand::ClaudeCode {
            program,
            model,
            effort,
        }) => setup_claude_code(data_dir, program, model, effort),
        AiCommand::Setup(SetupCommand::Openai {
            preset,
            base_url,
            model,
            json_object,
            gateway,
            new_key,
        }) => setup_openai(
            data_dir,
            preset,
            base_url,
            model,
            json_object,
            gateway,
            new_key,
        ),
        AiCommand::Models => models(data_dir),
        AiCommand::Usage { month } => show_usage(data_dir, month),
        AiCommand::Price(cmd) => price_cmd(data_dir, cmd),
        AiCommand::Hardware { vram, ram, pull } => hardware(data_dir, vram, ram, pull),
        AiCommand::Status => status(data_dir),
        AiCommand::Use { provider, purpose } => use_provider(data_dir, provider, purpose),
        AiCommand::Ask { prompt, subject } => ask(data_dir, &prompt, subject),
        AiCommand::AllowCloud { subject } => set_cloud(data_dir, &subject, true),
        AiCommand::DenyCloud { subject } => set_cloud(data_dir, &subject, false),
        AiCommand::Key(cmd) => key_cmd(cmd),
        AiCommand::ForgetKey => forget(KeyProvider::Claude),
    }
}

fn open_db(data_dir: &Path) -> Result<Db> {
    let path = paths::db_path(data_dir);
    Db::open(&path)
        .with_context(|| format!("Datenbank {} konnte nicht geöffnet werden", path.display()))
}

fn setup_ollama(
    data_dir: &Path,
    url: Option<String>,
    model: Option<String>,
    embed_model: Option<String>,
) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    if let Some(u) = url {
        cfg.ollama.url = u;
    }
    // Erst mit Platzhalter verbinden, um die Modelle zu sehen.
    let probe = llm::ollama::OllamaProvider::new(&cfg.ollama.url, "-", DEFAULT_TIMEOUT)?;
    let models = probe.list_models()?;
    if models.is_empty() {
        bail!("Ollama läuft, hat aber keine Modelle – z.B. `ollama pull qwen3:8b`");
    }
    println!("Modelle in Ollama:");
    for m in &models {
        println!("  {}  ({})", m.name, human_size(m.size));
    }
    let is_embed = |n: &str| {
        let n = n.to_lowercase();
        n.contains("embed") || n.contains("bge") || n.contains("minilm")
    };
    let chosen_embed = match embed_model {
        Some(m) => {
            if !models.iter().any(|x| x.name == m) {
                bail!("Modell „{m}“ ist nicht in Ollama – erst `ollama pull {m}`");
            }
            Some(m)
        }
        None => models
            .iter()
            .find(|m| is_embed(&m.name))
            .map(|m| m.name.clone())
            .or(cfg.ollama.embed_model.clone()),
    };
    let chosen = match model {
        Some(m) => {
            if !models.iter().any(|x| x.name == m) {
                bail!("Modell „{m}“ ist nicht in Ollama – erst `ollama pull {m}`");
            }
            m
        }
        None => PREFERRED
            .iter()
            .find(|p| models.iter().any(|m| m.name == **p))
            .map(|p| p.to_string())
            .or_else(|| {
                models
                    .iter()
                    .find(|m| !is_embed(&m.name))
                    .map(|m| m.name.clone())
            })
            .unwrap_or_else(|| models[0].name.clone()),
    };
    cfg.ollama.embed_model = chosen_embed;
    cfg.ollama.model = Some(chosen);
    cfg.provider = ProviderChoice::Ollama;
    let p = cfg.ollama()?;
    cfg.save(data_dir)?;
    println!("\nKI: {}", p.name());
    match &cfg.ollama.embed_model {
        Some(e) => println!("Embeddings (Fach-Chat): {e}"),
        None => println!(
            "Für den Fach-Chat fehlt noch ein Embedding-Modell, z.B.:\n  ollama pull qwen3-embedding\n  learnbro ai setup ollama"
        ),
    }
    if p.locality() == Locality::Cloud {
        println!("Achtung: Ollama läuft nicht auf diesem Rechner, es gilt als Cloud-KI.");
    }
    println!("Test: learnbro ai ask \"Erkläre OPC UA in einem Satz.\"");
    Ok(())
}

fn key_cmd(cmd: KeyCommand) -> Result<()> {
    match cmd {
        KeyCommand::List => {
            for p in KeyProvider::ALL {
                let state = match keys::has_key(&KeyringStore, *p) {
                    Ok(true) => "gespeichert".to_string(),
                    Ok(false) => format!("fehlt – learnbro ai key set {}", p.id()),
                    Err(e) => e.to_string(),
                };
                println!("{}: {state}", p.label());
            }
            Ok(())
        }
        KeyCommand::Set { provider, no_check } => {
            set_key(KeyProvider::parse(&provider)?, !no_check)
        }
        KeyCommand::Forget { provider } => forget(KeyProvider::parse(&provider)?),
    }
}

/// Fragt nach dem Key, prüft ihn (optional) und speichert ihn.
fn set_key(p: KeyProvider, check: bool) -> Result<()> {
    println!("{}\n", p.key_help());
    let key = Secret::new(
        rpassword::prompt_password("API-Key: ")
            .context("Key-Eingabe braucht ein Terminal")?
            .trim()
            .to_string(),
    );
    if key.expose().is_empty() {
        bail!("API-Key ist leer");
    }
    if check {
        eprintln!("Prüfe den Key bei {} (kostenlos) …", p.label());
        keys::verify_key(p, &key, CHECK_TIMEOUT)
            .context("Key wurde nicht gespeichert (ohne Prüfung: --no-check)")?;
    }
    keys::store_key(&KeyringStore, p, &key)?;
    println!("API-Key für {} gespeichert.", p.label());
    Ok(())
}

fn forget(p: KeyProvider) -> Result<()> {
    keys::forget_key(&KeyringStore, p)?;
    println!("API-Key für {} gelöscht.", p.label());
    Ok(())
}

fn setup_claude(data_dir: &Path, model: String, effort: String, new_key: bool) -> Result<()> {
    if !claude::EFFORTS.contains(&effort.as_str()) {
        bail!(
            "effort „{effort}“ unbekannt, erlaubt: {}",
            claude::EFFORTS.join(", ")
        );
    }
    if new_key || !keys::has_key(&KeyringStore, KeyProvider::Claude)? {
        set_key(KeyProvider::Claude, true)?;
    } else {
        println!("Gespeicherter API-Key wird benutzt (ersetzen: --new-key).");
    }
    let mut cfg = AiConfig::load(data_dir)?;
    cfg.claude.model = model;
    cfg.claude.effort = effort;
    cfg.provider = ProviderChoice::Claude;
    let p = cfg.provider(&KeyringStore)?;
    cfg.save(data_dir)?;
    println!("KI: {}", p.name());
    println!("Hinweis: Material eines Fachs geht erst an Claude, wenn du es erlaubst:");
    println!("  learnbro ai allow-cloud <FACH>");
    Ok(())
}

fn setup_openai(
    data_dir: &Path,
    preset: Option<String>,
    base_url: Option<String>,
    model: Option<String>,
    json_object: bool,
    gateway: bool,
    new_key: bool,
) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    let old_base = openai::normalize_base(&cfg.openai.base_url).ok();
    let base = match (&preset, base_url) {
        (Some(p), _) => openai::preset_url(p)
            .with_context(|| {
                format!(
                    "Anbieter „{p}“ unbekannt, möglich: {}",
                    openai::PRESETS
                        .iter()
                        .map(|p| p.0)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })?
            .to_string(),
        (None, Some(u)) => u,
        (None, None) => cfg.openai.base_url.clone(),
    };
    let url = openai::normalize_base(&base)?;
    // OmniRoute läuft lokal, leitet aber an die Cloud weiter: Key nötig, gilt als Cloud.
    let gateway = gateway || openai::is_gateway_url(&url);
    let local = learnbro_core::llm::ollama::is_loopback(&url) && !gateway;
    if !local {
        // Ein gespeicherter Key gehört zu einem Host und geht nie an einen anderen.
        let same_host = old_base.as_ref().and_then(|u| u.host_str()) == url.host_str();
        if gateway {
            println!(
                "OmniRoute: starten mit `omniroute`, im Dashboard unter API Keys einen Key anlegen\nund Anbieter verbinden (Gratis-Angebote: https://github.com/diegosouzapw/OmniRoute).\n"
            );
        }
        if new_key || !same_host || !keys::has_key(&KeyringStore, KeyProvider::OpenAi)? {
            println!("{}\n", KeyProvider::OpenAi.key_help());
            let key = Secret::new(
                rpassword::prompt_password("API-Key: ")
                    .context("Key-Eingabe braucht ein Terminal")?
                    .trim()
                    .to_string(),
            );
            if key.expose().is_empty() {
                bail!("API-Key ist leer");
            }
            eprintln!(
                "Prüfe den Key bei {} (kostenlos) …",
                url.host_str().unwrap_or("?")
            );
            keys::verify_key_at(KeyProvider::OpenAi, url.as_str(), &key, CHECK_TIMEOUT)
                .context("Key wurde nicht gespeichert")?;
            keys::store_key(&KeyringStore, KeyProvider::OpenAi, &key)?;
        } else {
            println!("Gespeicherter API-Key wird benutzt (ersetzen: --new-key).");
        }
    }
    cfg.openai.base_url = url.to_string();
    cfg.openai.gateway = gateway;
    if model.is_some() {
        cfg.openai.model = model;
    }
    cfg.openai.json_mode = if json_object {
        JsonMode::Object
    } else {
        JsonMode::Schema
    };
    if cfg.openai.model.is_none() {
        cfg.save(data_dir)?;
        println!("Adresse gespeichert. Modell fehlt noch: `learnbro ai models` zeigt die Liste,");
        println!("dann `learnbro ai setup openai --model <NAME>`.");
        return Ok(());
    }
    cfg.provider = ProviderChoice::OpenAi;
    let p = cfg.build(ProviderChoice::OpenAi, &KeyringStore)?;
    cfg.save(data_dir)?;
    println!("KI: {}", p.name());
    if p.locality() == Locality::Cloud {
        println!("Hinweis: Material eines Fachs geht erst an den Anbieter, wenn du es erlaubst:");
        println!("  learnbro ai allow-cloud <FACH>");
    }
    Ok(())
}

fn models(data_dir: &Path) -> Result<()> {
    let cfg = AiConfig::load(data_dir)?;
    let key = keys::get_key(&KeyringStore, KeyProvider::OpenAi)?;
    // Die Liste braucht kein Modell, ein Platzhalter genügt.
    let p = openai::OpenAiCompatProvider::new(
        &cfg.openai.base_url,
        key,
        cfg.openai.model.as_deref().unwrap_or("-"),
        cfg.openai.json_mode,
        DEFAULT_TIMEOUT,
    )?;
    let p = if cfg.openai.gateway {
        p.into_gateway()?
    } else {
        p
    };
    let mut ms = p.list_models()?;
    ms.sort();
    for m in ms {
        println!("{m}");
    }
    Ok(())
}

fn setup_claude_code(
    data_dir: &Path,
    program: Option<String>,
    model: Option<String>,
    effort: Option<String>,
) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    if let Some(p) = program {
        cfg.claude_code.program = p;
    }
    cfg.claude_code.model = model.or(cfg.claude_code.model);
    cfg.claude_code.effort = effort.or(cfg.claude_code.effort);
    let p = cfg.claude_code()?;
    println!("Claude Code: {}", p.version()?);
    let auth = p.auth_status()?;
    if !auth.logged_in {
        bail!("Claude Code ist nicht angemeldet – im Terminal `claude` starten und mit deinem Claude-Abo anmelden, dann nochmal");
    }
    if !auth.uses_subscription() {
        println!(
            "Hinweis: Claude Code ist mit „{}“ angemeldet, nicht mit einem Abo. Abgerechnet wird dann darüber.",
            auth.method.as_deref().unwrap_or("unbekannt")
        );
    }
    cfg.provider = ProviderChoice::ClaudeCode;
    cfg.save(data_dir)?;
    println!("KI: {}", p.name());
    println!("Kein API-Key nötig. Anfragen zählen gegen die Limits deines Claude-Abos.");
    println!("Hinweis: Material eines Fachs geht erst an Claude, wenn du es erlaubst:");
    println!("  learnbro ai allow-cloud <FACH>");
    Ok(())
}

fn use_provider(data_dir: &Path, provider: UseChoice, purpose: Option<PurposeArg>) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    let choice = match provider {
        UseChoice::Ollama => Some(ProviderChoice::Ollama),
        UseChoice::Claude => Some(ProviderChoice::Claude),
        UseChoice::ClaudeCode => Some(ProviderChoice::ClaudeCode),
        UseChoice::Openai => Some(ProviderChoice::OpenAi),
        UseChoice::Standard => None,
    };
    match (purpose.map(Purpose::from), choice) {
        (None, None) => {
            bail!("`standard` geht nur mit --for, z.B. `learnbro ai use standard --for sheet`")
        }
        (None, Some(c)) => {
            let p = cfg.build(c, &KeyringStore)?;
            cfg.provider = c;
            cfg.save(data_dir)?;
            println!("Standard-KI: {}", p.name());
        }
        (Some(purpose), Some(c)) => {
            let p = cfg.build(c, &KeyringStore)?;
            cfg.tasks.set(purpose, Some(c));
            cfg.save(data_dir)?;
            println!("{}: {}", purpose.label(), p.name());
        }
        (Some(purpose), None) => {
            cfg.tasks.set(purpose, None);
            cfg.save(data_dir)?;
            let rest = if purpose == Purpose::Critic {
                "dieselbe KI wie Lernzettel bzw. Aufgaben"
            } else {
                "Standard-KI"
            };
            println!("{}: {rest}", purpose.label());
        }
    }
    Ok(())
}

/// Generator- und (optional) Kritik-KI für Lernzettel bzw. Aufgaben.
pub(crate) type GenModels = (Box<dyn LlmProvider>, Option<Box<dyn LlmProvider>>);

/// Anbieter für `purpose`, umhüllt mit Verbrauchszählung ([`UsageLog`]).
pub(crate) fn metered_for(
    cfg: &AiConfig,
    purpose: Purpose,
    ai: Option<ProviderChoice>,
    log: &UsageLog,
) -> Result<Box<dyn LlmProvider>> {
    let choice = cfg.choice_for(purpose, ai);
    let p = cfg.build(choice, &KeyringStore)?;
    Ok(Box::new(Metered::new(
        p,
        choice.id(),
        purpose_id(purpose),
        log,
    )))
}

fn purpose_id(p: Purpose) -> &'static str {
    match p {
        Purpose::Chat => "chat",
        Purpose::Sheet => "sheet",
        Purpose::Task => "task",
        Purpose::Critic => "critic",
    }
}

pub(crate) fn generator_models(
    cfg: &AiConfig,
    purpose: Purpose,
    ai: Option<Choice>,
    critic: bool,
    log: &UsageLog,
) -> Result<GenModels> {
    let choice = cfg.choice_for(purpose, ai.map(Into::into));
    let main: Box<dyn LlmProvider> = Box::new(Metered::new(
        cfg.build(choice, &KeyringStore)?,
        choice.id(),
        purpose_id(purpose),
        log,
    ));
    let critic = if critic {
        cfg.critic_for(choice, &KeyringStore)?.map(|c| {
            let id = cfg.tasks.critic.unwrap_or(choice).id();
            Box::new(Metered::new(c, id, "critic", log)) as Box<dyn LlmProvider>
        })
    } else {
        None
    };
    Ok((main, critic))
}

fn show_usage(data_dir: &Path, month: bool) -> Result<()> {
    let db = open_db(data_dir)?;
    let cfg = AiConfig::load(data_dir)?;
    let since = month.then(|| usage::month_start(now_secs()));
    let rows = db.usage_summary(since)?;
    println!(
        "KI-Verbrauch {}",
        if month {
            "im laufenden Monat (UTC)"
        } else {
            "gesamt"
        }
    );
    if rows.is_empty() {
        println!("  noch nichts aufgezeichnet.");
        return Ok(());
    }
    println!(
        "  {:<12} {:<28} {:>7} {:>12} {:>12}  Kosten",
        "Anbieter", "Modell", "Aufr.", "Eingabe", "Ausgabe"
    );
    let mut totals: Vec<(String, f64)> = Vec::new();
    let mut missing = false;
    for r in &rows {
        let cost = if !r.cloud {
            "– (lokal)".to_string()
        } else if let Some(p) = usage::find_price(&cfg.prices, &r.model) {
            let c = p.cost(r);
            match totals.iter_mut().find(|t| t.0 == p.currency) {
                Some(t) => t.1 += c,
                None => totals.push((p.currency.clone(), c)),
            }
            format!("{c:.4} {}", p.currency)
        } else {
            missing = true;
            "? (kein Preis)".to_string()
        };
        println!(
            "  {:<12} {:<28} {:>7} {:>12} {:>12}  {cost}",
            r.provider, r.model, r.calls, r.input_tokens, r.output_tokens
        );
    }
    for (cur, c) in totals {
        println!("  Summe geschätzt: {c:.4} {cur}");
    }
    if missing {
        println!(
            "  Preis hinterlegen: learnbro ai price set MODELL --input 1.0 --output 3.0 (je 1 Mio. Token, laut Preisliste des Anbieters)"
        );
    }
    println!("  Kosten sind Schätzungen aus deiner Preistabelle, maßgeblich ist die Rechnung des Anbieters.");
    Ok(())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn price_cmd(data_dir: &Path, cmd: PriceCommand) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    match cmd {
        PriceCommand::Set {
            model,
            input,
            output,
            currency,
        } => {
            if !(input.is_finite() && output.is_finite() && input >= 0.0 && output >= 0.0) {
                bail!("Preise müssen Zahlen ab 0 sein");
            }
            let model = model.trim().to_string();
            cfg.prices.retain(|p| p.model != model);
            cfg.prices.push(Price {
                model: model.clone(),
                input_per_mtok: input,
                output_per_mtok: output,
                currency: currency.trim().to_uppercase(),
            });
            cfg.save(data_dir)?;
            println!("Preis für {model} gespeichert.");
        }
        PriceCommand::List => {
            if cfg.prices.is_empty() {
                println!(
                    "Keine Preise hinterlegt. `learnbro ai price set MODELL --input X --output Y`"
                );
            }
            for p in &cfg.prices {
                println!(
                    "{}: {} / {} {} je 1 Mio. Token (Eingabe / Ausgabe)",
                    p.model, p.input_per_mtok, p.output_per_mtok, p.currency
                );
            }
        }
        PriceCommand::Remove { model } => {
            let n = cfg.prices.len();
            cfg.prices.retain(|p| p.model != model.trim());
            if cfg.prices.len() == n {
                bail!("kein Preis für „{model}“ hinterlegt");
            }
            cfg.save(data_dir)?;
            println!("Preis für {model} entfernt.");
        }
    }
    Ok(())
}

/// Zeile für `ai status`: welche KI für welche Aufgabe.
fn print_task_mapping(cfg: &AiConfig) {
    println!("Pro Aufgabe:");
    for p in Purpose::ALL {
        let v = match cfg.tasks.get(*p) {
            Some(c) => c.label().to_string(),
            None if *p == Purpose::Critic => "wie Lernzettel/Aufgaben".into(),
            None => format!("Standard: {}", cfg.provider.label()),
        };
        println!("  {:<15} {v}", p.label());
    }
}

fn status(data_dir: &Path) -> Result<()> {
    let cfg = AiConfig::load(data_dir)?;
    println!("Standard: {}", cfg.provider.label());
    print_task_mapping(&cfg);
    match cfg.ollama.model.as_deref() {
        Some(m) => println!("Ollama: {} – Modell {m}", cfg.ollama.url),
        None => println!("Ollama: {} – noch kein Modell gewählt", cfg.ollama.url),
    }
    println!(
        "        Embeddings: {}",
        cfg.ollama
            .embed_model
            .as_deref()
            .unwrap_or("noch keins gewählt")
    );
    let probe = llm::ollama::OllamaProvider::new(&cfg.ollama.url, "-", DEFAULT_TIMEOUT)?;
    match probe.list_models() {
        Ok(ms) => println!(
            "        erreichbar, Modelle: {}",
            ms.iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(e) => println!("        {e}"),
    }
    let has_key = keys::has_key(&KeyringStore, KeyProvider::Claude).unwrap_or(false);
    println!(
        "Claude: {} (effort {}) – API-Key {}",
        cfg.claude.model,
        cfg.claude.effort,
        if has_key { "gespeichert" } else { "fehlt" }
    );
    println!(
        "OpenAI-kompatibel: {} – Modell {} – API-Key {}",
        cfg.openai.base_url,
        cfg.openai.model.as_deref().unwrap_or("noch keins gewählt"),
        if keys::has_key(&KeyringStore, KeyProvider::OpenAi).unwrap_or(false) {
            "gespeichert"
        } else {
            "fehlt (bei lokalen Servern nicht nötig)"
        }
    );
    match cfg.claude_code() {
        Ok(cc) => {
            let state = match (cc.version(), cc.auth_status()) {
                (Ok(v), Ok(a)) if a.logged_in => format!(
                    "{v}, angemeldet ({})",
                    a.method.as_deref().unwrap_or("unbekannt")
                ),
                (Ok(v), Ok(_)) => format!("{v}, nicht angemeldet"),
                (Err(e), _) | (_, Err(e)) => e.to_string(),
            };
            println!("Claude Code (Abo): {state}");
        }
        Err(e) => println!("Claude Code (Abo): {e}"),
    }
    let db = open_db(data_dir)?;
    let subjects = db.list_subjects()?;
    if !subjects.is_empty() {
        println!("\nCloud-KI pro Fach:");
        for s in subjects {
            let ok = db.cloud_ai_allowed(&s.id)?;
            println!("  {}: {}", s.name, if ok { "erlaubt" } else { "nur lokal" });
        }
    }
    Ok(())
}

fn ask(data_dir: &Path, prompt: &str, subject: Option<String>) -> Result<()> {
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let p = Metered::new(cfg.provider(&KeyringStore)?, cfg.provider.id(), "ask", &log);
    if let Some(name) = subject {
        let db = open_db(data_dir)?;
        let s = db
            .subject_by_name(&name)?
            .with_context(|| format!("Fach „{name}“ gibt es nicht"))?;
        llm::ensure_allowed(&db, &s, &p)?;
    }
    eprintln!("{} denkt nach …", p.name());
    let resp = p.chat(&ChatRequest::simple(prompt));
    log.flush(&open_db(data_dir)?)?;
    let resp = resp?;
    println!("{}", resp.text.trim());
    if resp.truncated {
        eprintln!("(Antwort wurde abgeschnitten)");
    }
    Ok(())
}

fn set_cloud(data_dir: &Path, name: &str, allowed: bool) -> Result<()> {
    let db = open_db(data_dir)?;
    let s = db
        .subject_by_name(name)?
        .with_context(|| format!("Fach „{name}“ gibt es nicht"))?;
    db.set_cloud_ai(&s.id, allowed)?;
    if allowed {
        println!(
            "Cloud-KI für {} erlaubt. Textausschnitte aus dem Material dieses Fachs gehen",
            s.name
        );
        println!(
            "an den gewählten Anbieter (z.B. Anthropic). Zurücknehmen: learnbro ai deny-cloud {}",
            s.name
        );
    } else {
        println!(
            "Cloud-KI für {} verboten, es wird nur lokal gearbeitet.",
            s.name
        );
    }
    Ok(())
}

/// `learnbro ai hardware`: Hardware lesen, Ollama prüfen, Modell empfehlen (#15).
fn hardware(
    data_dir: &Path,
    vram_gb: Option<f64>,
    ram_gb: Option<f64>,
    pull: Option<String>,
) -> Result<()> {
    use learnbro_core::hardware::{self, Placement};
    let mut hw = hardware::detect();
    if let Some(r) = ram_gb {
        hw.ram_mb = Some((r * 1024.0) as u64);
    }
    println!("Rechner:");
    match hw.ram_mb {
        Some(r) => println!("  Arbeitsspeicher: {:.1} GB", r as f64 / 1024.0),
        None => println!("  Arbeitsspeicher: nicht erkannt (--ram GB angeben)"),
    }
    if let Some(t) = hw.threads {
        println!("  CPU-Threads:     {t}");
    }
    let vram_mb = match vram_gb {
        Some(v) => {
            println!("  VRAM:            {v:.1} GB (angegeben)");
            Some((v * 1024.0) as u64)
        }
        None if hw.gpus.is_empty() => {
            println!("  Grafikkarte:     keine erkannt (--vram GB angeben)");
            None
        }
        None => {
            for g in &hw.gpus {
                println!(
                    "  Grafikkarte:     {} – {:.1} GB VRAM",
                    g.name,
                    g.vram_mb as f64 / 1024.0
                );
            }
            hw.best_vram_mb()
        }
    };

    let cfg = AiConfig::load(data_dir)?;
    println!("\nOllama ({}):", cfg.ollama.url);
    let probe = llm::ollama::OllamaProvider::new(&cfg.ollama.url, "-", DEFAULT_TIMEOUT)?;
    let have = match probe.list_models() {
        Ok(models) => {
            println!(
                "  läuft, {} Modelle: {}",
                models.len(),
                models
                    .iter()
                    .map(|m| m.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            Some(models)
        }
        Err(e) => {
            println!("  nicht erreichbar: {e}");
            println!("  Installieren: https://ollama.com/download, danach `ollama serve`.");
            None
        }
    };

    let rec = hardware::recommend(vram_mb, hw.ram_mb);
    println!("\nEmpfehlung (Faustregel, kein Benchmark):");
    println!("  {}", rec.reason);
    if rec.fitting.len() > 1 {
        println!(
            "  Passen würden auch: {}",
            rec.fitting
                .iter()
                .map(|c| c.tag)
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if rec.placement == Some(Placement::Cpu) {
        println!("  Hinweis: ohne passende GPU ist lokale KI langsam – eine Cloud-KI kann sinnvoller sein.");
    }

    let Some(want) = pull else {
        if let Some(m) = rec.model {
            let installed = have
                .as_ref()
                .is_some_and(|h| h.iter().any(|x| x.name == m.tag));
            if !installed {
                println!(
                    "\nLaden: `learnbro ai hardware --pull` (oder `ollama pull {}`)",
                    m.tag
                );
            }
        }
        return Ok(());
    };
    let model = if want.is_empty() {
        match rec.model {
            Some(m) => m.tag.to_string(),
            None => bail!("Kein Modell empfohlen – Namen angeben: --pull MODELL"),
        }
    } else {
        want
    };
    if have.is_none() {
        bail!("Ollama ist nicht erreichbar – erst starten (`ollama serve`)");
    }
    println!("\nLade {model} …");
    // Downloads dauern: großzügiges Zeitlimit statt des Standards.
    let puller =
        llm::ollama::OllamaProvider::new(&cfg.ollama.url, "-", Duration::from_secs(4 * 3600))?;
    let mut last = String::new();
    puller.pull(&model, &mut |p| {
        let line = match (p.completed, p.total) {
            (Some(c), Some(t)) if t > 0 => format!(
                "  {}: {:.0} % ({:.1} von {:.1} GB)",
                p.status,
                100.0 * c as f64 / t as f64,
                c as f64 / 1e9,
                t as f64 / 1e9
            ),
            _ => format!("  {}", p.status),
        };
        if line != last {
            print!("\r{line:<70}");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            last = line;
        }
    })?;
    println!("\nFertig. Einrichten: `learnbro ai setup ollama --model {model}`");
    Ok(())
}
