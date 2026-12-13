//! OpenAI-kompatible Anbieter (#46): OpenAI, OpenRouter, Mistral, Groq und
//! lokal LM Studio oder llama.cpp. Alle sprechen dieselbe Chat-Completions-API.
//! Doku: https://platform.openai.com/docs/api-reference/chat/create
//!
//! - `POST {basis}/chat/completions`, Header `Authorization: Bearer <key>`.
//!   `basis` ist die API-Wurzel **mit** Versionspfad, z.B. `https://api.openai.com/v1`
//!   (OpenRouter, Mistral und Groq haben andere Pfade, siehe [`PRESETS`]).
//! - JSON-Ausgabe: [`JsonMode::Schema`] sendet
//!   `response_format: {type: "json_schema", json_schema: {name, schema, strict: true}}`
//!   (https://developers.openai.com/api/docs/guides/structured-outputs?api-mode=chat);
//!   [`JsonMode::Object`] ist der Ausweg für Anbieter ohne Schema-Unterstützung:
//!   `{type: "json_object"}` plus das Schema als Text in der Systemanweisung.
//! - `message.refusal` ist ein Fehler, `finish_reason: "length"` heißt abgeschnitten.
//! - `GET {basis}/models` listet die Modelle (`data[].id`).
//!
//! Der Key geht nur an den Host der Basis-URL (alle Adressen werden daraus
//! gebaut), Weiterleitungen werden nie verfolgt. Loopback-Adressen gelten als
//! lokal, alles andere als Cloud. Lokale Server brauchen keinen Key.
//!
//! Ausnahme **Gateway** (OmniRoute, <https://github.com/diegosouzapw/OmniRoute>): läuft auf dem
//! eigenen Rechner (`http://localhost:20128/v1`), leitet aber an Cloud-Anbieter weiter. Es
//! verlangt einen eigenen OmniRoute-Key und gilt deshalb als Cloud (Erlaubnis pro Fach).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::Url;

use super::ollama::{is_loopback, parse_url};
use super::{agent, http_err, read_json, ChatRequest, ChatResponse, LlmProvider, Locality};
use crate::error::{Error, Result};
use crate::secret::Secret;

/// Schlüssel im Schlüsselbund.
pub const KEYRING_KEY: &str = "openai:api-key";

/// Standardadresse von OmniRoute (README: `http://localhost:20128/v1`).
pub const OMNIROUTE_URL: &str = "http://localhost:20128/v1";

/// Ist das die Adresse eines Gateways (OmniRoute), das an die Cloud weiterleitet?
pub fn is_gateway_url(base: &Url) -> bool {
    normalize_base(OMNIROUTE_URL)
        .map(|g| &g == base)
        .unwrap_or(false)
}

/// Bekannte Anbieter: (Kurzname, Basis-URL, Hinweis).
/// Die Basis-URLs stammen aus der Doku der Anbieter; Modellnamen werden bewusst
/// nicht vorgegeben, sie ändern sich laufend (`learnbro ai models`).
pub const PRESETS: &[(&str, &str, &str)] = &[
    (
        "openai",
        "https://api.openai.com/v1",
        "https://platform.openai.com/api-keys",
    ),
    (
        "openrouter",
        "https://openrouter.ai/api/v1",
        "https://openrouter.ai/keys",
    ),
    (
        "mistral",
        "https://api.mistral.ai/v1",
        "https://console.mistral.ai/api-keys",
    ),
    (
        "groq",
        "https://api.groq.com/openai/v1",
        "https://console.groq.com/keys",
    ),
    (
        "gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        "https://aistudio.google.com/apikey",
    ),
    (
        "omniroute",
        OMNIROUTE_URL,
        "lokales Gateway (npm install -g omniroute), Key im OmniRoute-Dashboard unter API Keys",
    ),
    (
        "lmstudio",
        "http://localhost:1234/v1",
        "lokal, kein Key nötig",
    ),
    (
        "llamacpp",
        "http://localhost:8080/v1",
        "lokal, kein Key nötig",
    ),
];

/// Basis-URL zu einem Kurznamen.
pub fn preset_url(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    PRESETS.iter().find(|p| p.0 == n).map(|p| p.1)
}

/// Wie strukturierte Ausgabe angefordert wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum JsonMode {
    /// `json_schema` mit `strict: true`.
    #[default]
    Schema,
    /// `json_object`, das Schema steht im Prompt; geprüft wird im Code.
    Object,
}

pub struct OpenAiCompatProvider {
    base: Url,
    api_key: Option<Secret<String>>,
    model: String,
    json_mode: JsonMode,
    /// Lokales Gateway, das an die Cloud weiterleitet: braucht Key und zählt als Cloud.
    gateway: bool,
    agent: ureq::Agent,
}

/// Normalisiert die Basis-URL (http/https, ohne `?`/`#`, mit `/` am Ende).
pub fn normalize_base(input: &str) -> Result<Url> {
    let mut url = parse_url(input).map_err(|_| {
        Error::InvalidInput(format!(
            "Adresse „{input}“ ist ungültig (z.B. https://api.openai.com/v1)"
        ))
    })?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Error::InvalidInput(
            "Die Adresse darf keine Zugangsdaten enthalten".into(),
        ));
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    // Ein Key über Klartext-HTTP nur zu diesem Rechner.
    if url.scheme() == "http" && !is_loopback(&url) {
        return Err(Error::InvalidInput(
            "Nicht-lokale Adressen müssen mit https:// beginnen".into(),
        ));
    }
    Ok(url)
}

impl OpenAiCompatProvider {
    /// `api_key` darf bei lokalen Servern fehlen, bei Cloud-Adressen nicht.
    pub fn new(
        base: &str,
        api_key: Option<Secret<String>>,
        model: &str,
        json_mode: JsonMode,
        timeout: Duration,
    ) -> Result<Self> {
        let base = normalize_base(base)?;
        if model.trim().is_empty() {
            return Err(Error::InvalidInput("kein Modell gewählt".into()));
        }
        let local = is_loopback(&base);
        let api_key = api_key.filter(|k| !k.expose().trim().is_empty());
        if api_key.is_none() && !local {
            return Err(Error::InvalidInput("API-Key fehlt".into()));
        }
        Ok(Self {
            base,
            api_key,
            model: model.trim().to_string(),
            json_mode,
            gateway: false,
            agent: agent(timeout, !local),
        })
    }

    /// Markiert den Anbieter als Gateway (OmniRoute): der Key ist Pflicht und das Material geht
    /// über das Gateway in die Cloud, also gilt er als [`Locality::Cloud`].
    pub fn into_gateway(mut self) -> Result<Self> {
        if self.api_key.is_none() {
            return Err(Error::InvalidInput(
                "OmniRoute-Key fehlt – im OmniRoute-Dashboard unter API Keys anlegen, dann `learnbro ai key set openai`".into(),
            ));
        }
        self.gateway = true;
        Ok(self)
    }

    fn endpoint(&self, path: &str) -> Result<Url> {
        self.base
            .join(path)
            .map_err(|e| Error::InvalidInput(e.to_string()))
    }

    fn auth(&self) -> Option<String> {
        self.api_key
            .as_ref()
            .map(|k| format!("Bearer {}", k.expose().trim()))
    }

    /// Modelle des Anbieters (`GET /models`).
    pub fn list_models(&self) -> Result<Vec<String>> {
        list_models(&self.base, self.api_key.as_ref(), &self.agent)
    }

    fn body(&self, req: &ChatRequest) -> Value {
        let mut system = req.system.clone();
        let mut messages: Vec<Value> = Vec::new();
        let mut response_format = None;
        if let Some(schema) = &req.json_schema {
            match self.json_mode {
                JsonMode::Schema => {
                    response_format = Some(json!({
                        "type": "json_schema",
                        "json_schema": {"name": "antwort", "schema": schema, "strict": true}
                    }));
                }
                JsonMode::Object => {
                    response_format = Some(json!({"type": "json_object"}));
                    let hint = format!(
                        "Antworte ausschließlich mit einem JSON-Objekt nach diesem JSON Schema:\n{schema}"
                    );
                    system = Some(match system {
                        Some(s) => format!("{s}\n\n{hint}"),
                        None => hint,
                    });
                }
            }
        }
        if let Some(s) = system {
            messages.push(json!({"role": "system", "content": s}));
        }
        for m in &req.messages {
            messages.push(json!({"role": m.role, "content": m.content}));
        }
        let mut body = json!({"model": self.model, "messages": messages, "stream": false});
        if let Some(rf) = response_format {
            body["response_format"] = rf;
        }
        body
    }
}

/// `GET {base}models`. Auch für die Key-Prüfung.
fn list_models(
    base: &Url,
    key: Option<&Secret<String>>,
    agent: &ureq::Agent,
) -> Result<Vec<String>> {
    let url = base
        .join("models")
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
    let mut call = agent.get(url.as_str());
    if let Some(k) = key {
        call = call.header("Authorization", format!("Bearer {}", k.expose().trim()));
    }
    let resp = call.call().map_err(http_err)?;
    let (status, v) = read_json(resp)?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, v.as_ref(), key));
    }
    let ids = v
        .as_ref()
        .and_then(|v| v.get("data"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str).map(String::from))
                .collect()
        })
        .ok_or_else(|| Error::Llm("Antwort von /models hat kein Feld `data`".into()))?;
    Ok(ids)
}

/// Prüft einen Key über `GET /models` (kostenlos).
pub fn check_key(base: &str, key: &Secret<String>, timeout: Duration) -> Result<()> {
    let base = normalize_base(base)?;
    let a = agent(timeout, !is_loopback(&base));
    list_models(&base, Some(key), &a).map(|_| ())
}

/// Anbieter geben den Key in Fehlern manchmal zurück: er wird entfernt.
fn api_error(status: u16, v: Option<&Value>, key: Option<&Secret<String>>) -> Error {
    let msg = v
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("message")))
        .and_then(Value::as_str)
        .unwrap_or("");
    let hint = match status {
        401 | 403 => " – API-Key ungültig? Neu setzen mit `learnbro ai key set openai`",
        429 => " – Ratenlimit oder Guthaben aufgebraucht, später nochmal versuchen",
        _ => "",
    };
    let mut text = format!("KI-Anbieter {status}: {msg}{hint}");
    if let Some(k) = key.map(|k| k.expose().trim()).filter(|k| !k.is_empty()) {
        text = text.replace(k, "***");
    }
    Error::Llm(crate::redact::redact(&text))
}

impl LlmProvider for OpenAiCompatProvider {
    fn name(&self) -> String {
        format!(
            "{} ({})",
            self.base.host_str().unwrap_or("OpenAI-kompatibel"),
            self.model
        )
    }

    fn locality(&self) -> Locality {
        if is_loopback(&self.base) && !self.gateway {
            Locality::Local
        } else {
            Locality::Cloud
        }
    }

    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        let url = self.endpoint("chat/completions")?;
        let mut call = self
            .agent
            .post(url.as_str())
            .header("content-type", "application/json");
        if let Some(a) = self.auth() {
            call = call.header("Authorization", a);
        }
        let resp = call.send_json(self.body(req)).map_err(http_err)?;
        let (status, v) = read_json(resp)?;
        if !(200..300).contains(&status) {
            return Err(api_error(status, v.as_ref(), self.api_key.as_ref()));
        }
        let v = v.ok_or_else(|| Error::Llm("KI-Anbieter: Antwort ist kein JSON".into()))?;
        let choice = v
            .pointer("/choices/0")
            .ok_or_else(|| Error::Llm("KI-Anbieter: Antwort ohne `choices`".into()))?;
        if let Some(r) = choice
            .pointer("/message/refusal")
            .and_then(Value::as_str)
            .filter(|r| !r.is_empty())
        {
            return Err(Error::Llm(format!(
                "Das Modell hat die Anfrage abgelehnt: {}",
                crate::redact::redact(r)
            )));
        }
        let text = choice
            .pointer("/message/content")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let finish = choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .unwrap_or("");
        if finish == "content_filter" {
            return Err(Error::Llm(
                "Die Antwort wurde vom Inhaltsfilter des Anbieters blockiert".into(),
            ));
        }
        Ok(ChatResponse {
            text,
            model: v
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_string(),
            truncated: finish == "length",
            usage: super::Usage::from_json(v.get("usage"), "prompt_tokens", "completion_tokens"),
        })
    }
}
