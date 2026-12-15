//! KI-Anbindung (P5): austauschbare Sprachmodelle hinter [`LlmProvider`].
//!
//! Implementierungen:
//! - [`ollama::OllamaProvider`]: lokal über die Ollama-HTTP-API
//!   (https://github.com/ollama/ollama/blob/main/docs/api.md).
//! - [`claude::ClaudeProvider`]: Claude über die Messages-API
//!   (https://platform.claude.com/docs/en/api/messages), API-Key als
//!   [`Secret`](crate::Secret) im Schlüsselbund ([`keys`]).
//! - [`openai::OpenAiCompatProvider`]: OpenAI, OpenRouter, Mistral, Groq, Gemini,
//!   LM Studio, llama.cpp über die OpenAI-kompatible Chat-API.
//! - [`claude_code::ClaudeCodeProvider`]: Claude über das eigene Abo, per
//!   installierter Claude-Code-CLI (`claude -p`), ohne API-Key.
//!
//! Datenschutz (#34): Bei Cloud-KI gehen Textausschnitte des Materials an den
//! Anbieter. Pro Fach ist Cloud-KI deshalb standardmäßig aus und muss
//! ausdrücklich erlaubt werden ([`Db::set_cloud_ai`]). [`ensure_allowed`] prüft
//! das vor jedem Aufruf mit Material eines Fachs.
//!
//! Streaming kommt mit dem Fach-Chat (P6).

pub mod claude;
pub mod claude_code;
pub mod config;
pub mod keys;
pub mod ollama;
pub mod openai;
pub mod usage;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::Db;
use crate::error::{Error, Result};
use crate::model::Subject;

/// Rolle einer Nachricht.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// Eine Nachricht im Gespräch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
        }
    }
}

/// Anfrage an ein Sprachmodell.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRequest {
    /// Systemanweisung (Rolle, Regeln).
    pub system: Option<String>,
    pub messages: Vec<ChatMessage>,
    /// Antwort als JSON nach diesem Schema (JSON Schema, Objekte mit
    /// `additionalProperties: false`).
    pub json_schema: Option<Value>,
}

impl ChatRequest {
    /// Einzelne Frage ohne Systemanweisung.
    pub fn simple(prompt: impl Into<String>) -> Self {
        Self {
            system: None,
            messages: vec![ChatMessage::user(prompt)],
            json_schema: None,
        }
    }
}

/// Antwort eines Sprachmodells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatResponse {
    pub text: String,
    /// Modell, das tatsächlich geantwortet hat.
    pub model: String,
    /// Antwort wurde wegen des Längenlimits abgeschnitten.
    pub truncated: bool,
    /// Token-Verbrauch, falls der Anbieter ihn meldet (#48).
    pub usage: Option<Usage>,
}

/// Token-Verbrauch eines Aufrufs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl Usage {
    /// Liest zwei Zahlenfelder aus `v`; fehlen beide, gibt es keine Angabe.
    pub(crate) fn from_json(v: Option<&Value>, input: &str, output: &str) -> Option<Self> {
        let v = v?;
        let i = v.get(input).and_then(Value::as_u64);
        let o = v.get(output).and_then(Value::as_u64);
        if i.is_none() && o.is_none() {
            return None;
        }
        Some(Self {
            input_tokens: i.unwrap_or(0),
            output_tokens: o.unwrap_or(0),
        })
    }
}

/// Wo das Modell läuft – entscheidet über den Datenschutz-Check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locality {
    /// Auf diesem Rechner, nichts verlässt das Gerät.
    Local,
    /// Bei einem Anbieter bzw. auf einem anderen Rechner.
    Cloud,
}

/// Lokal oder Cloud nach dem gespeicherten Anzeigenamen einer KI (#142), z.B. `Ollama (gpt-oss:20b)`.
/// Bei Kritik-KI (`A, Kritik: B`) zählt die erste. Unbekannte Namen (z.B. OpenAI-kompatible
/// Adressen, die lokal oder Cloud sein können) ergeben `None`.
pub fn locality_of_label(label: &str) -> Option<Locality> {
    let first = label.split(", Kritik:").next().unwrap_or(label).trim();
    if first.starts_with("Ollama") {
        Some(Locality::Local)
    } else if first.starts_with("Claude") {
        Some(Locality::Cloud)
    } else {
        None
    }
}

/// Ein Sprachmodell.
pub trait LlmProvider {
    /// Anzeigename, z.B. `Ollama (gpt-oss:20b)`.
    fn name(&self) -> String;
    fn locality(&self) -> Locality;
    /// Eine Antwort erzeugen.
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse>;

    /// Wie [`chat`](Self::chat), gibt den Text aber stückweise an `on_text`,
    /// sobald er ankommt. Standard: alles auf einmal am Ende.
    fn chat_stream(
        &self,
        req: &ChatRequest,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<ChatResponse> {
        let resp = self.chat(req)?;
        on_text(&resp.text);
        Ok(resp)
    }

    /// Antwort als JSON nach `schema` erzeugen und parsen.
    fn chat_json(&self, req: &ChatRequest, schema: &Value) -> Result<Value> {
        let mut req = req.clone();
        req.json_schema = Some(schema.clone());
        let resp = self.chat(&req)?;
        if resp.truncated {
            return Err(Error::Llm(
                "Antwort wurde abgeschnitten (Längenlimit), JSON unvollständig".into(),
            ));
        }
        serde_json::from_str(resp.text.trim())
            .map_err(|e| Error::Llm(format!("Antwort ist kein gültiges JSON: {e}")))
    }
}

/// Erzeugt Vektoren (Embeddings) für Texte.
pub trait Embedder {
    /// Eindeutiger Modellname, z.B. `ollama:qwen3-embedding:4b`.
    fn model_id(&self) -> String;
    fn locality(&self) -> Locality;
    /// Ein Vektor je Text, in derselben Reihenfolge.
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

/// Modelle für einen Generator: `main` schreibt Entwurf und Überarbeitung,
/// `critic` prüft (#47). Ohne eigene Kritik-KI ist beides dasselbe Modell.
#[derive(Clone, Copy)]
pub struct Models<'a> {
    pub main: &'a dyn LlmProvider,
    pub critic: &'a dyn LlmProvider,
}

impl<'a> Models<'a> {
    /// Ein Modell für alles.
    pub fn single(model: &'a dyn LlmProvider) -> Self {
        Self {
            main: model,
            critic: model,
        }
    }

    /// Eigene Kritik-KI, falls angegeben.
    pub fn with_critic(main: &'a dyn LlmProvider, critic: Option<&'a dyn LlmProvider>) -> Self {
        Self {
            main,
            critic: critic.unwrap_or(main),
        }
    }

    /// Anzeigename, z.B. `Ollama (gpt-oss:20b), Kritik: Claude Code (Abo)`.
    pub fn label(&self) -> String {
        let (m, c) = (self.main.name(), self.critic.name());
        if m == c {
            m
        } else {
            format!("{m}, Kritik: {c}")
        }
    }

    /// Datenschutz-Check für beide Modelle.
    pub fn ensure_allowed(&self, db: &Db, subject: &Subject) -> Result<()> {
        ensure_allowed(db, subject, self.main)?;
        ensure_allowed(db, subject, self.critic)
    }
}

/// Prüft, ob Material von `subject` an `provider` gehen darf.
/// Lokale Modelle dürfen immer, Cloud nur mit Erlaubnis für das Fach.
pub fn ensure_allowed(db: &Db, subject: &Subject, provider: &dyn LlmProvider) -> Result<()> {
    ensure_locality(db, subject, provider.locality())
}

/// Wie [`ensure_allowed`], für beliebige Dienste (z.B. [`Embedder`]).
pub fn ensure_locality(db: &Db, subject: &Subject, locality: Locality) -> Result<()> {
    if locality == Locality::Local || db.cloud_ai_allowed(&subject.id)? {
        return Ok(());
    }
    Err(Error::CloudNotAllowed(subject.name.clone()))
}

/// Zeitlimit für KI-Anfragen. Lokale Modelle brauchen bei langen Texten
/// mehrere Minuten.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// Größte akzeptierte Antwort (Bytes).
pub(crate) const MAX_RESPONSE_BYTES: u64 = 16 * 1024 * 1024;

/// HTTP-Client. `env_proxy = false` für Verbindungen zu diesem Rechner, damit
/// ein System-Proxy lokale Anfragen nicht umleitet.
fn agent(timeout: Duration, env_proxy: bool) -> ureq::Agent {
    let mut b = ureq::Agent::config_builder()
        .user_agent(concat!("LearnBro/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .max_redirects(0);
    if !env_proxy {
        b = b.proxy(None);
    }
    b.build().into()
}

fn http_err(e: ureq::Error) -> Error {
    Error::Http(crate::redact::redact(&e.to_string()))
}

/// Liest eine JSON-Antwort (auch bei Fehlerstatus) und gibt Status + JSON zurück.
fn read_json(mut resp: ureq::http::Response<ureq::Body>) -> Result<(u16, Option<Value>)> {
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE_BYTES)
        .read_to_vec()
        .map_err(http_err)?;
    Ok((status, serde_json::from_slice(&body).ok()))
}

#[cfg(test)]
mod tests;
