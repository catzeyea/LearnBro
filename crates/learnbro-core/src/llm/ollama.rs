//! Ollama (lokal). API: https://github.com/ollama/ollama/blob/main/docs/api.md
//! - `POST /api/chat` mit `model`, `messages`, `stream: false`, optional
//!   `format` (JSON Schema). Antwort: `message.content`, `done_reason`.
//! - `GET /api/tags`: lokal vorhandene Modelle (`models[].name`, `size`).
//!
//! Läuft Ollama nicht auf diesem Rechner (Host ist nicht localhost), gilt es
//! für den Datenschutz-Check als Cloud.

use std::net::IpAddr;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use super::{agent, http_err, read_json, ChatRequest, ChatResponse, LlmProvider, Locality};
use crate::error::{Error, Result};

/// Standardadresse von Ollama.
pub const DEFAULT_URL: &str = "http://localhost:11434";

/// Ein lokal vorhandenes Modell.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OllamaModel {
    pub name: String,
    #[serde(default)]
    pub size: u64,
}

pub struct OllamaProvider {
    base: Url,
    model: String,
    agent: ureq::Agent,
}

/// Prüft und normalisiert die Ollama-Adresse (nur http/https).
pub fn parse_url(input: &str) -> Result<Url> {
    let url = Url::parse(input.trim())
        .map_err(|_| Error::InvalidInput(format!("Ollama-Adresse „{input}“ ist ungültig")))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::InvalidInput(
            "Ollama-Adresse muss mit http:// oder https:// beginnen".into(),
        ));
    }
    Ok(url)
}

/// `true`, wenn die Adresse auf diesen Rechner zeigt.
pub fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}

impl OllamaProvider {
    pub fn new(url: &str, model: &str, timeout: Duration) -> Result<Self> {
        if model.trim().is_empty() {
            return Err(Error::InvalidInput("kein Ollama-Modell gewählt".into()));
        }
        let base = parse_url(url)?;
        let local = is_loopback(&base);
        Ok(Self {
            base,
            model: model.trim().to_string(),
            agent: agent(timeout, !local),
        })
    }

    fn endpoint(&self, path: &str) -> Result<Url> {
        self.base
            .join(path)
            .map_err(|e| Error::InvalidInput(e.to_string()))
    }

    /// Lokal vorhandene Modelle (`ollama list`).
    pub fn list_models(&self) -> Result<Vec<OllamaModel>> {
        let resp = self
            .agent
            .get(self.endpoint("/api/tags")?.as_str())
            .call()
            .map_err(|e| {
                Error::Llm(format!(
                    "Ollama unter {} nicht erreichbar ({}) – läuft `ollama serve`?",
                    self.base,
                    http_err(e)
                ))
            })?;
        let (status, v) = read_json(resp)?;
        let v = check(status, v)?;
        #[derive(Deserialize)]
        struct Tags {
            #[serde(default)]
            models: Vec<OllamaModel>,
        }
        let tags: Tags = serde_json::from_value(v)
            .map_err(|e| Error::Llm(format!("unerwartete Antwort von /api/tags: {e}")))?;
        Ok(tags.models)
    }
}

/// Ollama meldet Fehler als `{"error": "..."}`.
fn check(status: u16, v: Option<Value>) -> Result<Value> {
    if let Some(msg) = v
        .as_ref()
        .and_then(|v| v.get("error"))
        .and_then(Value::as_str)
    {
        return Err(Error::Llm(format!("Ollama: {msg}")));
    }
    if !(200..300).contains(&status) {
        return Err(Error::Llm(format!("Ollama: HTTP-Status {status}")));
    }
    v.ok_or_else(|| Error::Llm("Ollama: Antwort ist kein JSON".into()))
}

impl LlmProvider for OllamaProvider {
    fn name(&self) -> String {
        format!("Ollama ({})", self.model)
    }

    fn locality(&self) -> Locality {
        if is_loopback(&self.base) {
            Locality::Local
        } else {
            Locality::Cloud
        }
    }

    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        let mut messages = Vec::with_capacity(req.messages.len() + 1);
        if let Some(s) = &req.system {
            messages.push(json!({"role": "system", "content": s}));
        }
        for m in &req.messages {
            messages.push(json!({"role": m.role, "content": m.content}));
        }
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "stream": false,
        });
        if let Some(schema) = &req.json_schema {
            body["format"] = schema.clone();
        }
        let resp = self
            .agent
            .post(self.endpoint("/api/chat")?.as_str())
            .send_json(&body)
            .map_err(|e| {
                Error::Llm(format!(
                    "Ollama unter {} nicht erreichbar ({})",
                    self.base,
                    http_err(e)
                ))
            })?;
        let (status, v) = read_json(resp)?;
        let v = check(status, v)?;
        let text = v
            .pointer("/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Llm("Ollama: Antwort ohne message.content".into()))?;
        Ok(ChatResponse {
            text: text.to_string(),
            model: v
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_string(),
            truncated: v.get("done_reason").and_then(Value::as_str) == Some("length"),
        })
    }
}
