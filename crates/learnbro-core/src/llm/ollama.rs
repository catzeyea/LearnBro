//! Ollama (lokal). API: https://github.com/ollama/ollama/blob/main/docs/api.md
//! - `POST /api/chat` mit `model`, `messages`, `stream: false`, optional
//!   `format` (JSON Schema). Antwort: `message.content`, `done_reason`.
//! - `GET /api/tags`: lokal vorhandene Modelle (`models[].name`, `size`).
//! - Streaming: `stream: true` liefert eine JSON-Zeile je Stück
//!   (`message.content`), die letzte mit `done: true`.
//! - `POST /api/pull` mit `model`, `stream: true`: eine JSON-Zeile je Schritt
//!   (`status`, bei Downloads `total`/`completed` in Bytes), am Ende
//!   `status: "success"`; Fehler als `{"error": ...}`.
//! - `POST /api/embed` mit `model`, `input` (Liste) → `embeddings` (Liste).
//!
//! Läuft Ollama nicht auf diesem Rechner (Host ist nicht localhost), gilt es
//! für den Datenschutz-Check als Cloud.

use std::io::{BufRead, BufReader};
use std::net::IpAddr;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use super::{
    agent, http_err, read_json, ChatRequest, ChatResponse, Embedder, LlmProvider, Locality, Usage,
};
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
        let resp = self.post_chat(req, false)?;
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
            usage: Usage::from_json(Some(&v), "prompt_eval_count", "eval_count"),
        })
    }

    fn chat_stream(
        &self,
        req: &ChatRequest,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<ChatResponse> {
        let mut resp = self.post_chat(req, true)?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let (_, v) = read_json(resp)?;
            check(status, v)?;
            return Err(Error::Llm(format!("Ollama: HTTP-Status {status}")));
        }
        let reader = BufReader::new(
            resp.body_mut()
                .with_config()
                .limit(super::MAX_RESPONSE_BYTES)
                .reader(),
        );
        let mut text = String::new();
        let mut truncated = false;
        let mut model = self.model.clone();
        let mut usage = None;
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(&line)
                .map_err(|e| Error::Llm(format!("Ollama: ungültige Stream-Zeile: {e}")))?;
            let v = check(200, Some(v))?;
            if let Some(piece) = v.pointer("/message/content").and_then(Value::as_str) {
                if !piece.is_empty() {
                    on_text(piece);
                    text.push_str(piece);
                }
            }
            if v.get("done").and_then(Value::as_bool) == Some(true) {
                truncated = v.get("done_reason").and_then(Value::as_str) == Some("length");
                if let Some(m) = v.get("model").and_then(Value::as_str) {
                    model = m.to_string();
                }
                usage = Usage::from_json(Some(&v), "prompt_eval_count", "eval_count");
                break;
            }
        }
        Ok(ChatResponse {
            text,
            model,
            truncated,
            usage,
        })
    }
}

/// Fortschritt eines Modell-Downloads (`/api/pull`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullProgress {
    pub status: String,
    pub completed: Option<u64>,
    pub total: Option<u64>,
}

impl OllamaProvider {
    /// Lädt ein Modell (`ollama pull`) und meldet den Fortschritt.
    /// Das Zeitlimit des Providers gilt für den ganzen Download; für große
    /// Modelle mit einem langen Limit anlegen.
    pub fn pull(&self, model: &str, on_progress: &mut dyn FnMut(&PullProgress)) -> Result<()> {
        if model.trim().is_empty() {
            return Err(Error::InvalidInput("kein Modellname angegeben".into()));
        }
        let mut resp = self
            .agent
            .post(self.endpoint("/api/pull")?.as_str())
            .send_json(json!({"model": model.trim(), "stream": true}))
            .map_err(|e| {
                Error::Llm(format!(
                    "Ollama unter {} nicht erreichbar ({})",
                    self.base,
                    http_err(e)
                ))
            })?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let (_, v) = read_json(resp)?;
            check(status, v)?;
            return Err(Error::Llm(format!("Ollama: HTTP-Status {status}")));
        }
        let reader = BufReader::new(
            resp.body_mut()
                .with_config()
                .limit(super::MAX_RESPONSE_BYTES)
                .reader(),
        );
        let mut done = false;
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(&line)
                .map_err(|e| Error::Llm(format!("Ollama: ungültige Stream-Zeile: {e}")))?;
            let v = check(200, Some(v))?;
            let p = PullProgress {
                status: v
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                completed: v.get("completed").and_then(Value::as_u64),
                total: v.get("total").and_then(Value::as_u64),
            };
            done |= p.status == "success";
            on_progress(&p);
        }
        if done {
            Ok(())
        } else {
            Err(Error::Llm(
                "Ollama: Download ohne Abschluss (kein „success“)".into(),
            ))
        }
    }

    fn post_chat(
        &self,
        req: &ChatRequest,
        stream: bool,
    ) -> Result<ureq::http::Response<ureq::Body>> {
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
            "stream": stream,
        });
        if let Some(schema) = &req.json_schema {
            body["format"] = schema.clone();
        }
        self.agent
            .post(self.endpoint("/api/chat")?.as_str())
            .send_json(&body)
            .map_err(|e| {
                Error::Llm(format!(
                    "Ollama unter {} nicht erreichbar ({})",
                    self.base,
                    http_err(e)
                ))
            })
    }
}

/// Embeddings über Ollama (`/api/embed`).
pub struct OllamaEmbedder {
    inner: OllamaProvider,
}

impl OllamaEmbedder {
    pub fn new(url: &str, model: &str, timeout: Duration) -> Result<Self> {
        Ok(Self {
            inner: OllamaProvider::new(url, model, timeout)?,
        })
    }
}

impl Embedder for OllamaEmbedder {
    fn model_id(&self) -> String {
        format!("ollama:{}", self.inner.model)
    }

    fn locality(&self) -> Locality {
        self.inner.locality()
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let body = json!({"model": self.inner.model, "input": texts});
        let resp = self
            .inner
            .agent
            .post(self.inner.endpoint("/api/embed")?.as_str())
            .send_json(&body)
            .map_err(|e| {
                Error::Llm(format!(
                    "Ollama unter {} nicht erreichbar ({})",
                    self.inner.base,
                    http_err(e)
                ))
            })?;
        let (status, v) = read_json(resp)?;
        let v = check(status, v)?;
        let out: Vec<Vec<f32>> = v
            .get("embeddings")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| Error::Llm(format!("Ollama: unerwartete Embeddings: {e}")))?
            .ok_or_else(|| Error::Llm("Ollama: Antwort ohne embeddings".into()))?;
        if out.len() != texts.len() {
            return Err(Error::Llm(format!(
                "Ollama: {} Vektoren für {} Texte",
                out.len(),
                texts.len()
            )));
        }
        Ok(out)
    }
}
