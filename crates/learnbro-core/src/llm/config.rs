//! KI-Einstellungen im Datenordner (`ai.json`). Enthält **nie** den API-Key,
//! der liegt im Schlüsselbund ([`super::keys`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::claude::{self, ClaudeProvider};
use super::claude_code::{self, ClaudeCodeProvider};
use super::keys::{self, KeyProvider};
use super::ollama::{self, OllamaEmbedder, OllamaProvider};
use super::openai::{self, JsonMode, OpenAiCompatProvider};
use super::usage::Price;
use super::{LlmProvider, DEFAULT_TIMEOUT};
use crate::error::{Error, Result};
use crate::moodle::token_store::TokenStore;

pub const CONFIG_FILE: &str = "ai.json";

/// Welcher Anbieter benutzt wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProviderChoice {
    #[default]
    Ollama,
    Claude,
    /// Claude über das eigene Abo (Claude-Code-CLI).
    #[serde(rename = "claude-code")]
    ClaudeCode,
    /// OpenAI und kompatible Anbieter (#46).
    #[serde(rename = "openai")]
    OpenAi,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaSettings {
    pub url: String,
    /// Noch nicht gewählt: `None`.
    pub model: Option<String>,
    /// Embedding-Modell für die Suche im Material (P6).
    #[serde(default)]
    pub embed_model: Option<String>,
}

impl Default for OllamaSettings {
    fn default() -> Self {
        Self {
            url: ollama::DEFAULT_URL.into(),
            model: None,
            embed_model: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaudeSettings {
    pub model: String,
    pub effort: String,
}

impl Default for ClaudeSettings {
    fn default() -> Self {
        Self {
            model: claude::DEFAULT_MODEL.into(),
            effort: claude::DEFAULT_EFFORT.into(),
        }
    }
}

/// OpenAI-kompatibler Anbieter (#46). Der Key liegt im Schlüsselbund.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenAiSettings {
    /// API-Wurzel mit Versionspfad, z.B. `https://api.openai.com/v1`.
    pub base_url: String,
    /// Noch nicht gewählt: `None`.
    pub model: Option<String>,
    pub json_mode: JsonMode,
    /// OmniRoute o. Ä.: lokales Gateway, das an die Cloud weiterleitet (Key nötig, gilt als Cloud).
    pub gateway: bool,
}

impl Default for OpenAiSettings {
    fn default() -> Self {
        Self {
            base_url: openai::PRESETS[0].1.into(),
            model: None,
            json_mode: JsonMode::Schema,
            gateway: false,
        }
    }
}

/// Claude Code (Abo). `None` = Standard von Claude Code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaudeCodeSettings {
    /// Programm, Standard `claude` aus dem `PATH`.
    pub program: String,
    pub model: Option<String>,
    pub effort: Option<String>,
}

impl Default for ClaudeCodeSettings {
    fn default() -> Self {
        Self {
            program: claude_code::DEFAULT_PROGRAM.into(),
            model: None,
            effort: None,
        }
    }
}

/// Wofür eine KI benutzt wird (#47).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Fach-Chat
    Chat,
    /// Lernzettel
    Sheet,
    /// Übungsaufgaben
    Task,
    /// Kritik-Schritt bei Lernzetteln und Aufgaben
    Critic,
}

impl Purpose {
    pub const ALL: &'static [Purpose] = &[
        Purpose::Chat,
        Purpose::Sheet,
        Purpose::Task,
        Purpose::Critic,
    ];

    /// Kurzname wie in der CLI (`ai use X --for …`).
    pub fn id(self) -> &'static str {
        match self {
            Purpose::Chat => "chat",
            Purpose::Sheet => "sheet",
            Purpose::Task => "task",
            Purpose::Critic => "critic",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Purpose::Chat => "Fach-Chat",
            Purpose::Sheet => "Lernzettel",
            Purpose::Task => "Übungsaufgaben",
            Purpose::Critic => "Kritik",
        }
    }
}

/// Anbieter pro Aufgabe. `None` = Standard (`provider`); bei `critic`
/// heißt `None`: dieselbe KI wie der Generator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TaskProviders {
    pub chat: Option<ProviderChoice>,
    pub sheet: Option<ProviderChoice>,
    pub task: Option<ProviderChoice>,
    pub critic: Option<ProviderChoice>,
}

impl TaskProviders {
    pub fn get(&self, p: Purpose) -> Option<ProviderChoice> {
        match p {
            Purpose::Chat => self.chat,
            Purpose::Sheet => self.sheet,
            Purpose::Task => self.task,
            Purpose::Critic => self.critic,
        }
    }

    pub fn set(&mut self, p: Purpose, choice: Option<ProviderChoice>) {
        let slot = match p {
            Purpose::Chat => &mut self.chat,
            Purpose::Sheet => &mut self.sheet,
            Purpose::Task => &mut self.task,
            Purpose::Critic => &mut self.critic,
        };
        *slot = choice;
    }
}

impl ProviderChoice {
    /// Kurzname wie in der CLI.
    pub fn id(self) -> &'static str {
        match self {
            ProviderChoice::Ollama => "ollama",
            ProviderChoice::Claude => "claude",
            ProviderChoice::ClaudeCode => "claude-code",
            ProviderChoice::OpenAi => "openai",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ProviderChoice::Ollama => "Ollama (lokal)",
            ProviderChoice::Claude => "Claude (API-Key)",
            ProviderChoice::ClaudeCode => "Claude Code (Abo)",
            ProviderChoice::OpenAi => "OpenAI-kompatibel",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiConfig {
    /// Standard-Anbieter.
    pub provider: ProviderChoice,
    pub ollama: OllamaSettings,
    pub claude: ClaudeSettings,
    pub claude_code: ClaudeCodeSettings,
    pub openai: OpenAiSettings,
    /// Preise pro Modell für die Kostenschätzung (vom Nutzer gepflegt, #48).
    pub prices: Vec<Price>,
    /// Abweichende Anbieter pro Aufgabe.
    pub tasks: TaskProviders,
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE)
}

impl AiConfig {
    /// Lädt `ai.json`, sonst Standardwerte (Ollama lokal).
    pub fn load(data_dir: &Path) -> Result<Self> {
        let p = config_path(data_dir);
        if !p.exists() {
            return Ok(Self::default());
        }
        let s = std::fs::read_to_string(&p)?;
        serde_json::from_str(&s)
            .map_err(|e| Error::InvalidInput(format!("{} ist ungültig: {e}", p.display())))
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let s =
            serde_json::to_string_pretty(self).map_err(|e| Error::InvalidInput(e.to_string()))?;
        std::fs::write(config_path(data_dir), s)?;
        Ok(())
    }

    /// Ollama-Anbindung nach diesen Einstellungen.
    pub fn ollama(&self) -> Result<OllamaProvider> {
        let model = self.ollama.model.as_deref().ok_or_else(|| {
            Error::InvalidInput(
                "kein Ollama-Modell gewählt – `learnbro ai setup ollama` ausführen".into(),
            )
        })?;
        OllamaProvider::new(&self.ollama.url, model, DEFAULT_TIMEOUT)
    }

    /// Embedding-Modell (immer über Ollama).
    pub fn embedder(&self) -> Result<OllamaEmbedder> {
        let model = self.ollama.embed_model.as_deref().ok_or_else(|| {
            Error::InvalidInput(
                "kein Embedding-Modell gewählt – z.B. `ollama pull qwen3-embedding`, dann `learnbro ai setup ollama`".into(),
            )
        })?;
        OllamaEmbedder::new(&self.ollama.url, model, DEFAULT_TIMEOUT)
    }

    /// OpenAI-kompatiblen Anbieter bauen. Lokale Server brauchen keinen Key.
    pub fn openai(&self, store: &dyn TokenStore) -> Result<OpenAiCompatProvider> {
        let model = self.openai.model.as_deref().ok_or_else(|| {
            Error::InvalidInput(
                "kein Modell gewählt – `learnbro ai setup openai --model …` ausführen".into(),
            )
        })?;
        let key = keys::get_key(store, KeyProvider::OpenAi)?;
        let p = OpenAiCompatProvider::new(
            &self.openai.base_url,
            key,
            model,
            self.openai.json_mode,
            DEFAULT_TIMEOUT,
        )?;
        if self.openai.gateway {
            p.into_gateway()
        } else {
            Ok(p)
        }
    }

    /// Claude Code (Abo) nach diesen Einstellungen.
    pub fn claude_code(&self) -> Result<ClaudeCodeProvider> {
        ClaudeCodeProvider::new(
            &self.claude_code.program,
            self.claude_code.model.as_deref(),
            self.claude_code.effort.as_deref(),
            DEFAULT_TIMEOUT,
        )
    }

    /// Den Standard-Anbieter bauen. Für Claude wird der Key aus `store` gelesen.
    pub fn provider(&self, store: &dyn TokenStore) -> Result<Box<dyn LlmProvider>> {
        self.build(self.provider, store)
    }

    /// Welcher Anbieter für `purpose` gilt. `override_` (z.B. `--ai`) geht vor.
    /// Kritik ohne eigene Einstellung: wie Lernzettel bzw. Aufgaben, also
    /// hier der Standard.
    pub fn choice_for(
        &self,
        purpose: Purpose,
        override_: Option<ProviderChoice>,
    ) -> ProviderChoice {
        override_
            .or(self.tasks.get(purpose))
            .unwrap_or(self.provider)
    }

    /// Anbieter für `purpose` bauen.
    pub fn provider_for(
        &self,
        purpose: Purpose,
        override_: Option<ProviderChoice>,
        store: &dyn TokenStore,
    ) -> Result<Box<dyn LlmProvider>> {
        self.build(self.choice_for(purpose, override_), store)
    }

    /// Eigene Kritik-KI, falls eingestellt und anders als `generator`.
    pub fn critic_for(
        &self,
        generator: ProviderChoice,
        store: &dyn TokenStore,
    ) -> Result<Option<Box<dyn LlmProvider>>> {
        match self.tasks.critic {
            Some(c) if c != generator => Ok(Some(self.build(c, store)?)),
            _ => Ok(None),
        }
    }

    /// Einen bestimmten Anbieter bauen.
    pub fn build(
        &self,
        choice: ProviderChoice,
        store: &dyn TokenStore,
    ) -> Result<Box<dyn LlmProvider>> {
        match choice {
            ProviderChoice::Ollama => Ok(Box::new(self.ollama()?)),
            ProviderChoice::ClaudeCode => Ok(Box::new(self.claude_code()?)),
            ProviderChoice::OpenAi => Ok(Box::new(self.openai(store)?)),
            ProviderChoice::Claude => {
                let key = keys::require_key(store, KeyProvider::Claude)?;
                Ok(Box::new(ClaudeProvider::new(
                    key,
                    &self.claude.model,
                    &self.claude.effort,
                    DEFAULT_TIMEOUT,
                )?))
            }
        }
    }
}
