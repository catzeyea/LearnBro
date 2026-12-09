//! Claude über das eigene Claude-Abo (#50): LearnBro ruft die installierte,
//! vom Nutzer selbst angemeldete Claude-Code-CLI auf (`claude -p`).
//!
//! LearnBro fasst dabei keine Zugangsdaten an. Erlaubt ist das, weil der
//! Nutzer das unveränderte Claude-Code-Programm mit seinem eigenen Abo benutzt
//! (https://code.claude.com/docs/en/legal-and-compliance). `claude -p` zählt
//! gegen die normalen Abo-Limits
//! (https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan).
//!
//! Aufruf laut https://code.claude.com/docs/en/headless und
//! https://code.claude.com/docs/en/cli-reference:
//! - `-p --output-format json`: eine Antwort als JSON (`result`, `is_error`,
//!   `structured_output`, `stop_reason`, `modelUsage`).
//! - `--tools "" --disallowedTools "mcp__*" --strict-mcp-config`: keine
//!   Werkzeuge, keine MCP-Server – Claude soll nur antworten.
//! - `--system-prompt`: ersetzt den Programmier-Prompt von Claude Code.
//! - `--no-session-persistence`: keine gespeicherten Sitzungen.
//! - Kein `--bare`: das würde das Abo-Login nicht benutzen.
//!
//! Der Prompt geht über stdin (nicht in die Prozessliste). Arbeitsordner ist
//! ein leerer Temp-Ordner, damit keine Projekt-Hooks oder `.mcp.json` greifen.
//! `ANTHROPIC_API_KEY` wird entfernt, damit wirklich das Abo zählt.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{ChatRequest, ChatResponse, LlmProvider, Locality, Role, MAX_RESPONSE_BYTES};
use crate::error::{Error, Result};

/// Standardprogramm (im `PATH`).
pub const DEFAULT_PROGRAM: &str = "claude";
/// Erlaubte Werte für `--effort`.
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
/// Systemanweisung, wenn die Anfrage keine eigene hat.
const DEFAULT_SYSTEM: &str = "Du bist ein hilfreicher Assistent für Schülerinnen und Schüler.";
/// Längste Fehlermeldung aus der CLI, die weitergegeben wird.
const MAX_ERR_CHARS: usize = 500;

pub struct ClaudeCodeProvider {
    program: PathBuf,
    model: Option<String>,
    effort: Option<String>,
    timeout: Duration,
}

/// Ergebnis von `claude auth status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthStatus {
    pub logged_in: bool,
    /// z.B. `claude.ai` (Abo) oder `api_key`.
    pub method: Option<String>,
}

impl AuthStatus {
    /// Angemeldet mit einem Claude-Abo (nicht mit API-Key).
    pub fn uses_subscription(&self) -> bool {
        self.logged_in && matches!(self.method.as_deref(), Some("claude.ai" | "oauth_token"))
    }
}

impl ClaudeCodeProvider {
    pub fn new(
        program: impl Into<PathBuf>,
        model: Option<&str>,
        effort: Option<&str>,
        timeout: Duration,
    ) -> Result<Self> {
        let program = program.into();
        if program.as_os_str().is_empty() {
            return Err(Error::InvalidInput("Claude-Code-Programm ist leer".into()));
        }
        let model = model.map(str::trim).filter(|m| !m.is_empty());
        if let Some(m) = model {
            if m.starts_with('-') {
                return Err(Error::InvalidInput(format!("Modell „{m}“ ist ungültig")));
            }
        }
        if let Some(e) = effort {
            if !EFFORTS.contains(&e) {
                return Err(Error::InvalidInput(format!(
                    "effort „{e}“ unbekannt, erlaubt: {}",
                    EFFORTS.join(", ")
                )));
            }
        }
        Ok(Self {
            program,
            model: model.map(str::to_string),
            effort: effort.map(str::to_string),
            timeout,
        })
    }

    /// Version der CLI, z.B. `2.1.339 (Claude Code)`.
    pub fn version(&self) -> Result<String> {
        let out = run(&self.program, &["--version"], None, self.timeout.min(SHORT))?;
        if !out.success {
            return Err(cli_error("claude --version", &out));
        }
        Ok(out.stdout.trim().to_string())
    }

    /// Anmeldestatus über `claude auth status` (JSON, Feld `authMethod`).
    pub fn auth_status(&self) -> Result<AuthStatus> {
        let out = run(
            &self.program,
            &["auth", "status"],
            None,
            self.timeout.min(SHORT),
        )?;
        let v: Option<Value> = serde_json::from_str(out.stdout.trim()).ok();
        let method = v
            .as_ref()
            .and_then(|v| v.get("authMethod"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(AuthStatus {
            logged_in: out.success && method.as_deref() != Some("none"),
            method,
        })
    }

    /// Argumente für eine Anfrage (ohne Prompt, der kommt über stdin).
    fn args(&self, req: &ChatRequest) -> Result<Vec<String>> {
        let mut a: Vec<String> = [
            "-p",
            "--output-format",
            "json",
            "--no-session-persistence",
            "--tools",
            "",
            "--disallowedTools",
            "mcp__*",
            "--strict-mcp-config",
            "--system-prompt",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        a.push(req.system.clone().unwrap_or_else(|| DEFAULT_SYSTEM.into()));
        if let Some(m) = &self.model {
            a.push("--model".into());
            a.push(m.clone());
        }
        if let Some(e) = &self.effort {
            a.push("--effort".into());
            a.push(e.clone());
        }
        if let Some(schema) = &req.json_schema {
            a.push("--json-schema".into());
            a.push(serde_json::to_string(schema).map_err(|e| Error::InvalidInput(e.to_string()))?);
        }
        Ok(a)
    }
}

/// Zeitlimit für `--version` und `auth status`.
const SHORT: Duration = Duration::from_secs(30);

/// Das Gespräch als ein Prompt. Eine einzelne Nachricht geht unverändert raus.
fn render_prompt(req: &ChatRequest) -> String {
    if let [only] = req.messages.as_slice() {
        if only.role == Role::User {
            return only.content.clone();
        }
    }
    let mut s = String::from("Bisheriges Gespräch:\n\n");
    for m in &req.messages {
        let who = match m.role {
            Role::User => "Nutzer",
            Role::Assistant => "Assistent",
        };
        s.push_str(&format!("{who}:\n{}\n\n", m.content));
    }
    s.push_str("Antworte als Assistent auf die letzte Nachricht des Nutzers.");
    s
}

struct Output {
    success: bool,
    stdout: String,
    stderr: String,
}

/// Startet `program` in einem leeren Temp-Ordner, schreibt `stdin`, wartet
/// höchstens `timeout`.
fn run(program: &Path, args: &[&str], stdin: Option<&str>, timeout: Duration) -> Result<Output> {
    let dir = std::env::temp_dir().join(crate::ids::new_id("learnbro-cc"));
    std::fs::create_dir_all(&dir)?;
    let res = run_in(&dir, program, args, stdin, timeout);
    let _ = std::fs::remove_dir_all(&dir);
    res
}

fn run_in(
    dir: &Path,
    program: &Path,
    args: &[&str],
    stdin: Option<&str>,
    timeout: Duration,
) -> Result<Output> {
    let mut child = Command::new(program)
        .args(args)
        .current_dir(dir)
        .env_remove("ANTHROPIC_API_KEY")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Llm(format!(
                    "Claude Code („{}“) nicht gefunden – installieren: https://code.claude.com/docs/en/setup, dann `claude` starten und mit dem Abo anmelden",
                    program.display()
                ))
            } else {
                Error::Io(e)
            }
        })?;

    let writer = match (stdin, child.stdin.take()) {
        (Some(text), Some(mut pipe)) => {
            let text = text.to_string();
            Some(thread::spawn(move || {
                let _ = pipe.write_all(text.as_bytes());
            }))
        }
        _ => None,
    };
    let read_all = |r: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(r) = r {
                let _ = r.take(MAX_RESPONSE_BYTES).read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out_t = read_all(
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );
    let err_t = read_all(
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    );

    let start = Instant::now();
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break st;
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Llm(format!(
                "Claude Code hat nach {} s nicht geantwortet, abgebrochen",
                timeout.as_secs()
            )));
        }
        thread::sleep(Duration::from_millis(50));
    };
    if let Some(w) = writer {
        let _ = w.join();
    }
    Ok(Output {
        success: status.success(),
        stdout: out_t.join().unwrap_or_default(),
        stderr: err_t.join().unwrap_or_default(),
    })
}

fn shorten(s: &str) -> String {
    let s = s.trim();
    let short: String = s.chars().take(MAX_ERR_CHARS).collect();
    if short.len() < s.len() {
        format!("{short} …")
    } else {
        short
    }
}

fn cli_error(what: &str, out: &Output) -> Error {
    let detail = if out.stderr.trim().is_empty() {
        &out.stdout
    } else {
        &out.stderr
    };
    Error::Llm(crate::redact::redact(&format!(
        "{what} fehlgeschlagen: {}",
        shorten(detail)
    )))
}

/// Wertet die JSON-Ausgabe von `claude -p --output-format json` aus.
fn parse_result(out: &Output, want_json: bool, fallback_model: &str) -> Result<ChatResponse> {
    let v: Value = match serde_json::from_str(out.stdout.trim()) {
        Ok(v) => v,
        Err(_) => return Err(cli_error("Claude Code", out)),
    };
    let result = v.get("result").and_then(Value::as_str).unwrap_or("");
    if v.get("is_error")
        .and_then(Value::as_bool)
        .unwrap_or(!out.success)
    {
        let hint = if result.to_lowercase().contains("auth") || result.contains("login") {
            " – in Claude Code angemeldet? `claude` starten und mit dem Abo anmelden"
        } else {
            ""
        };
        return Err(Error::Llm(crate::redact::redact(&format!(
            "Claude Code: {}{hint}",
            shorten(result)
        ))));
    }
    let text = if want_json {
        match v.get("structured_output") {
            Some(s) if !s.is_null() => s.to_string(),
            // Fallback: Antworttext selbst ist JSON (prüft chat_json).
            _ => result.to_string(),
        }
    } else {
        result.to_string()
    };
    let model = v
        .get("modelUsage")
        .and_then(Value::as_object)
        .and_then(|m| m.keys().next().cloned())
        .unwrap_or_else(|| fallback_model.to_string());
    Ok(ChatResponse {
        text,
        model,
        truncated: v.get("stop_reason").and_then(Value::as_str) == Some("max_tokens"),
        // Annahme: `usage` hat dieselben Felder wie die Messages-API; Cache-Tokens
        // zählen als Eingabe. Fehlt das Feld, bleibt es bei `None`.
        usage: claude_code_usage(v.get("usage")),
    })
}

fn claude_code_usage(u: Option<&Value>) -> Option<super::Usage> {
    let u = u?;
    let mut usage = super::Usage::from_json(Some(u), "input_tokens", "output_tokens")?;
    for k in ["cache_creation_input_tokens", "cache_read_input_tokens"] {
        usage.input_tokens += u.get(k).and_then(Value::as_u64).unwrap_or(0);
    }
    Some(usage)
}

impl LlmProvider for ClaudeCodeProvider {
    fn name(&self) -> String {
        match (&self.model, &self.effort) {
            (Some(m), Some(e)) => format!("Claude Code (Abo, {m}, effort {e})"),
            (Some(m), None) => format!("Claude Code (Abo, {m})"),
            (None, Some(e)) => format!("Claude Code (Abo, effort {e})"),
            (None, None) => "Claude Code (Abo)".into(),
        }
    }

    /// Das Material geht an Anthropic.
    fn locality(&self) -> Locality {
        Locality::Cloud
    }

    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        let args = self.args(req)?;
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let out = run(
            &self.program,
            &args,
            Some(&render_prompt(req)),
            self.timeout,
        )?;
        parse_result(
            &out,
            req.json_schema.is_some(),
            self.model.as_deref().unwrap_or("claude-code"),
        )
    }
}
