//! API-Keys der Cloud-Anbieter (#45).
//!
//! Jeder Anbieter hat einen eigenen Eintrag im Schlüsselbund
//! (`<anbieter>:api-key`). Keys sind immer [`Secret`]s und stehen nie in
//! `ai.json`, Logs, Fehlermeldungen oder der DB.
//!
//! Abo ≠ API-Zugang (Stand 2026-12-08): Ein Claude.ai-Abo enthält keinen
//! API-Zugang, die API wird über die Claude Console abgerechnet
//! (https://support.claude.com/en/articles/9876003). Max und Ultra enthalten
//! monatliches API-Guthaben, das man mit einer Console-Organisation verknüpft
//! (https://platform.claude.com/docs/about-claude/api-credits-for-subscribers).
//! Ein Claude.ai-Login in LearnBro ist nicht erlaubt
//! (https://code.claude.com/docs/en/legal-and-compliance), deshalb nur API-Keys.

use std::time::Duration;

use super::{claude, openai};
use crate::error::{Error, Result};
use crate::moodle::token_store::TokenStore;
use crate::secret::Secret;

/// Anbieter, die einen API-Key brauchen. Weitere kommen mit #46.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyProvider {
    Claude,
    /// OpenAI und kompatible Anbieter (ein Key für den gewählten Anbieter).
    OpenAi,
}

impl KeyProvider {
    pub const ALL: &'static [KeyProvider] = &[KeyProvider::Claude, KeyProvider::OpenAi];

    /// Kurzname für die CLI, z.B. `claude`.
    pub fn id(self) -> &'static str {
        match self {
            KeyProvider::Claude => "claude",
            KeyProvider::OpenAi => "openai",
        }
    }

    /// Anzeigename.
    pub fn label(self) -> &'static str {
        match self {
            KeyProvider::Claude => "Claude (Anthropic)",
            KeyProvider::OpenAi => "OpenAI-kompatibel",
        }
    }

    /// Eintrag im Schlüsselbund. Für Claude unverändert seit P5.
    pub fn keyring_key(self) -> &'static str {
        match self {
            KeyProvider::Claude => claude::KEYRING_KEY,
            KeyProvider::OpenAi => openai::KEYRING_KEY,
        }
    }

    /// Erklärung für die Einrichtung: woher der Key kommt und was er kostet.
    pub fn key_help(self) -> &'static str {
        match self {
            KeyProvider::Claude => CLAUDE_KEY_HELP,
            KeyProvider::OpenAi => OPENAI_KEY_HELP,
        }
    }

    /// Kurzname oder Alias (`claude`, `anthropic`) → Anbieter.
    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_lowercase().as_str() {
            "claude" | "anthropic" => Ok(KeyProvider::Claude),
            "openai" | "openrouter" | "omniroute" | "mistral" | "groq" | "gemini" => {
                Ok(KeyProvider::OpenAi)
            }
            other => Err(Error::InvalidInput(format!(
                "Anbieter „{other}“ unbekannt, möglich: {}",
                Self::ALL
                    .iter()
                    .map(|p| p.id())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }
}

const OPENAI_KEY_HELP: &str = "\
Für OpenAI-kompatible Anbieter (OpenAI, OpenRouter, Mistral, Groq, Gemini) braucht
LearnBro einen API-Key des Anbieters, z.B. von https://platform.openai.com/api-keys.
Abgerechnet wird pro Anfrage. Es wird ein Key für den Anbieter gespeichert, den du
mit `learnbro ai setup openai` gewählt hast. Lokale Server (LM Studio, llama.cpp)
brauchen keinen Key.

Der Key wird nur im Schlüsselbund gespeichert, nie in Dateien.";

const CLAUDE_KEY_HELP: &str = "\
Für Claude braucht LearnBro einen API-Key aus der Claude Console
(https://platform.claude.com, beginnt mit sk-ant-). Abgerechnet wird pro Anfrage.

Ein Claude.ai-Abo allein reicht nicht: Pro enthält keinen API-Zugang.
Max und Ultra enthalten monatliches API-Guthaben (verfällt am Monatsende):
claude.ai → Einstellungen → Abrechnung → „API credits“ mit einer
Console-Organisation verknüpfen, dort einen API-Key erstellen.
Mehr: https://platform.claude.com/docs/about-claude/api-credits-for-subscribers

Der Key wird nur im Schlüsselbund gespeichert, nie in Dateien.";

/// Gespeicherter Key, falls vorhanden.
pub fn get_key(store: &dyn TokenStore, p: KeyProvider) -> Result<Option<Secret<String>>> {
    store.get(p.keyring_key())
}

/// Gespeicherter Key oder eine Meldung, wie man ihn setzt.
pub fn require_key(store: &dyn TokenStore, p: KeyProvider) -> Result<Secret<String>> {
    get_key(store, p)?.ok_or_else(|| {
        Error::InvalidInput(format!(
            "kein API-Key für {} gespeichert – `learnbro ai key set {}` ausführen",
            p.label(),
            p.id()
        ))
    })
}

/// Ist ein Key gespeichert?
pub fn has_key(store: &dyn TokenStore, p: KeyProvider) -> Result<bool> {
    Ok(get_key(store, p)?.is_some())
}

/// Key ohne Kosten beim Anbieter prüfen.
pub fn verify_key(p: KeyProvider, key: &Secret<String>, timeout: Duration) -> Result<()> {
    match p {
        KeyProvider::Claude => verify_key_at(p, claude::API_URL, key, timeout),
        KeyProvider::OpenAi => verify_key_at(p, openai::PRESETS[0].1, key, timeout),
    }
}

/// Wie [`verify_key`], mit anderer Basis-URL (Tests mit Mock-Server).
pub fn verify_key_at(
    p: KeyProvider,
    base: &str,
    key: &Secret<String>,
    timeout: Duration,
) -> Result<()> {
    match p {
        KeyProvider::Claude => claude::check_key(base, key, timeout),
        KeyProvider::OpenAi => openai::check_key(base, key, timeout),
    }
}

/// Key speichern. Leerzeichen am Rand werden entfernt, leere Keys abgelehnt.
pub fn store_key(store: &dyn TokenStore, p: KeyProvider, key: &Secret<String>) -> Result<()> {
    let trimmed = key.expose().trim();
    if trimmed.is_empty() {
        return Err(Error::InvalidInput("API-Key ist leer".into()));
    }
    store.set(p.keyring_key(), &Secret::new(trimmed.to_string()))
}

/// Key löschen. Fehlt er, passiert nichts.
pub fn forget_key(store: &dyn TokenStore, p: KeyProvider) -> Result<()> {
    store.delete(p.keyring_key())
}
