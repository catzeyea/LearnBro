//! Claude über die Messages-API (raw HTTP, es gibt kein offizielles Rust-SDK).
//! Doku: https://platform.claude.com/docs/en/api/messages
//!
//! - `POST /v1/messages`, Header `x-api-key`, `anthropic-version: 2026-10-21`.
//! - JSON-Ausgabe über `output_config.format = {type: "json_schema", schema}`.
//! - Denktiefe über `output_config.effort` (Standard hier `high`).
//! - Ablehnungen (`stop_reason: "refusal"`): bei Modellen, die das können,
//!   wird `fallbacks: "default"` mit Beta-Header `server-side-fallback-2026-07-01`
//!   gesendet; kommt trotzdem `refusal`, gibt es einen Fehler.
//!
//! Der API-Key ist ein [`Secret`] und steht nie in Logs oder Fehlermeldungen.

use std::time::Duration;

use serde_json::{json, Value};
use url::Url;

use super::{agent, http_err, read_json, ChatRequest, ChatResponse, LlmProvider, Locality};
use crate::error::{Error, Result};
use crate::secret::Secret;

pub const API_URL: &str = "https://api.anthropic.com";
pub const API_VERSION: &str = "2026-10-21";
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const DEFAULT_EFFORT: &str = "high";
/// Erlaubte Werte für `effort`.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
/// Schlüssel im Schlüsselbund.
pub const KEYRING_KEY: &str = "anthropic:api-key";

const MAX_TOKENS: u32 = 16_000;
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// Modelle mit serverseitigem Fallback bei Ablehnung.
const FALLBACK_MODELS: &[&str] = &[
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
    "claude-fable-5-1",
    "claude-fable-5-2",
];

pub struct ClaudeProvider {
    base: Url,
    api_key: Secret<String>,
    model: String,
    effort: String,
    agent: ureq::Agent,
}

impl ClaudeProvider {
    pub fn new(
        api_key: Secret<String>,
        model: &str,
        effort: &str,
        timeout: Duration,
    ) -> Result<Self> {
        Self::with_base(API_URL, api_key, model, effort, timeout)
    }

    /// Mit anderer Basis-URL (Tests mit Mock-Server).
    pub fn with_base(
        base: &str,
        api_key: Secret<String>,
        model: &str,
        effort: &str,
        timeout: Duration,
    ) -> Result<Self> {
        if api_key.expose().trim().is_empty() {
            return Err(Error::InvalidInput("API-Key ist leer".into()));
        }
        if !EFFORTS.contains(&effort) {
            return Err(Error::InvalidInput(format!(
                "effort „{effort}“ unbekannt, erlaubt: {}",
                EFFORTS.join(", ")
            )));
        }
        let base = Url::parse(base).map_err(|e| Error::InvalidInput(e.to_string()))?;
        let env_proxy = !super::ollama::is_loopback(&base);
        Ok(Self {
            base,
            api_key,
            model: model.trim().to_string(),
            effort: effort.to_string(),
            agent: agent(timeout, env_proxy),
        })
    }

    fn body(&self, req: &ChatRequest) -> Value {
        let messages: Vec<Value> = req
            .messages
            .iter()
            .map(|m| json!({"role": m.role, "content": m.content}))
            .collect();
        let mut output_config = json!({"effort": self.effort});
        if let Some(schema) = &req.json_schema {
            output_config["format"] = json!({"type": "json_schema", "schema": schema});
        }
        let mut body = json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "messages": messages,
            "output_config": output_config,
        });
        if let Some(s) = &req.system {
            body["system"] = json!(s);
        }
        if self.uses_fallback() {
            body["fallbacks"] = json!("default");
        }
        body
    }

    fn uses_fallback(&self) -> bool {
        FALLBACK_MODELS.contains(&self.model.as_str())
    }
}

/// Prüft einen API-Key ohne Kosten über `GET /v1/models?limit=1`
/// (https://platform.claude.com/docs/en/api/models/list).
pub fn check_key(base: &str, api_key: &Secret<String>, timeout: Duration) -> Result<()> {
    if api_key.expose().trim().is_empty() {
        return Err(Error::InvalidInput("API-Key ist leer".into()));
    }
    let base = Url::parse(base).map_err(|e| Error::InvalidInput(e.to_string()))?;
    let env_proxy = !super::ollama::is_loopback(&base);
    let url = base
        .join("/v1/models?limit=1")
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let resp = agent(timeout, env_proxy)
        .get(url.as_str())
        .header("x-api-key", api_key.expose().trim())
        .header("anthropic-version", API_VERSION)
        .call()
        .map_err(http_err)?;
    let (status, v) = read_json(resp)?;
    if (200..300).contains(&status) {
        Ok(())
    } else {
        Err(api_error(status, v.as_ref()))
    }
}

fn api_error(status: u16, v: Option<&Value>) -> Error {
    let kind = v
        .and_then(|v| v.pointer("/error/type"))
        .and_then(Value::as_str)
        .unwrap_or("unbekannt");
    let msg = v
        .and_then(|v| v.pointer("/error/message"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let hint = match status {
        401 => " – API-Key ungültig? Neu setzen mit `learnbro ai key set claude`",
        429 => " – Ratenlimit erreicht, später nochmal versuchen",
        _ => "",
    };
    Error::Llm(crate::redact::redact(&format!(
        "Claude-API {status} ({kind}): {msg}{hint}"
    )))
}

impl LlmProvider for ClaudeProvider {
    fn name(&self) -> String {
        format!("Claude ({}, effort {})", self.model, self.effort)
    }

    fn locality(&self) -> Locality {
        Locality::Cloud
    }

    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        let url = self
            .base
            .join("/v1/messages")
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut call = self
            .agent
            .post(url.as_str())
            .header("x-api-key", self.api_key.expose().as_str())
            .header("anthropic-version", API_VERSION)
            .header("content-type", "application/json");
        if self.uses_fallback() {
            call = call.header("anthropic-beta", FALLBACK_BETA);
        }
        let resp = call.send_json(self.body(req)).map_err(http_err)?;
        let (status, v) = read_json(resp)?;
        if !(200..300).contains(&status) {
            return Err(api_error(status, v.as_ref()));
        }
        let v = v.ok_or_else(|| Error::Llm("Claude-API: Antwort ist kein JSON".into()))?;
        let stop = v.get("stop_reason").and_then(Value::as_str).unwrap_or("");
        if stop == "refusal" {
            let cat = v
                .pointer("/stop_details/category")
                .and_then(Value::as_str)
                .unwrap_or("ohne Kategorie");
            return Err(Error::Llm(format!(
                "Claude hat die Anfrage abgelehnt ({cat})"
            )));
        }
        // Nur Textblöcke; thinking/fallback-Blöcke werden übersprungen.
        let text: String = v
            .get("content")
            .and_then(Value::as_array)
            .map(|blocks| {
                blocks
                    .iter()
                    .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect()
            })
            .unwrap_or_default();
        Ok(ChatResponse {
            text,
            model: v
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_string(),
            truncated: stop == "max_tokens",
            usage: super::Usage::from_json(v.get("usage"), "input_tokens", "output_tokens"),
        })
    }
}
