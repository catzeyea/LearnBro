//! KI-Einstellungen im Datenordner (`ai.json`). Enthält **nie** den API-Key,
//! der liegt im Schlüsselbund ([`super::claude::KEYRING_KEY`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::claude::{self, ClaudeProvider};
use super::claude_code::{self, ClaudeCodeProvider};
use super::ollama::{self, OllamaEmbedder, OllamaProvider};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiConfig {
    pub provider: ProviderChoice,
    pub ollama: OllamaSettings,
    pub claude: ClaudeSettings,
    pub claude_code: ClaudeCodeSettings,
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

    /// Claude Code (Abo) nach diesen Einstellungen.
    pub fn claude_code(&self) -> Result<ClaudeCodeProvider> {
        ClaudeCodeProvider::new(
            &self.claude_code.program,
            self.claude_code.model.as_deref(),
            self.claude_code.effort.as_deref(),
            DEFAULT_TIMEOUT,
        )
    }

    /// Den gewählten Anbieter bauen. Für Claude wird der Key aus `store` gelesen.
    pub fn provider(&self, store: &dyn TokenStore) -> Result<Box<dyn LlmProvider>> {
        match self.provider {
            ProviderChoice::Ollama => Ok(Box::new(self.ollama()?)),
            ProviderChoice::ClaudeCode => Ok(Box::new(self.claude_code()?)),
            ProviderChoice::Claude => {
                let key = store.get(claude::KEYRING_KEY)?.ok_or_else(|| {
                    Error::InvalidInput(
                        "kein Claude-API-Key gespeichert – `learnbro ai setup claude` ausführen"
                            .into(),
                    )
                })?;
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
