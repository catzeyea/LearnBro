//! Tests der KI-Anbindung gegen Mock-Server. Alle Daten SYNTHETISCH, keine
//! echten Zugriffe.

use std::time::Duration;

use mockito::{Matcher, Server};
use serde_json::json;

use super::claude::ClaudeProvider;
use super::config::{AiConfig, ProviderChoice};
use super::ollama::{is_loopback, parse_url, OllamaProvider};
use super::*;

#[test]
fn locality_is_read_from_the_stored_label() {
    use crate::llm::{locality_of_label, Locality};
    assert_eq!(
        locality_of_label("Ollama (gpt-oss:20b)"),
        Some(Locality::Local)
    );
    assert_eq!(
        locality_of_label("Claude Code (Abo, opus), Kritik: Ollama (qwen3:8b)"),
        Some(Locality::Cloud)
    );
    assert_eq!(
        locality_of_label("Claude (claude-sonnet-5-5, effort high)"),
        Some(Locality::Cloud)
    );
    assert_eq!(locality_of_label("api.example.org (modell)"), None);
    assert_eq!(locality_of_label("unbekannt"), None);
}
use crate::moodle::token_store::{MemoryTokenStore, TokenStore};
use crate::secret::Secret;

const KEY: &str = "sk-ant-SYNTH-test-key-0123456789";
const T: Duration = Duration::from_secs(5);

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {"antwort": {"type": "string"}},
        "required": ["antwort"],
        "additionalProperties": false
    })
}

// ---------- Ollama ----------

#[test]
fn ollama_chat_sends_system_schema_and_parses_json() {
    let mut server = Server::new();
    let m = server
        .mock("POST", "/api/chat")
        .match_body(Matcher::PartialJson(json!({
            "model": "synth-model:1b",
            "stream": false,
            "messages": [
                {"role": "system", "content": "Du bist ein Lehrer."},
                {"role": "user", "content": "Was ist OPC UA?"}
            ],
            "format": schema()
        })))
        .with_status(200)
        .with_body(
            json!({
                "model": "synth-model:1b",
                "message": {"role": "assistant", "content": "{\"antwort\": \"Ein Standard\"}"},
                "done": true,
                "done_reason": "stop"
            })
            .to_string(),
        )
        .create();
    let p = OllamaProvider::new(&server.url(), "synth-model:1b", T).unwrap();
    let req = ChatRequest {
        system: Some("Du bist ein Lehrer.".into()),
        messages: vec![ChatMessage::user("Was ist OPC UA?")],
        json_schema: None,
    };
    let v = p.chat_json(&req, &schema()).unwrap();
    assert_eq!(v["antwort"], "Ein Standard");
    m.assert();
}

#[test]
fn ollama_reports_errors_and_truncation() {
    let mut server = Server::new();
    server
        .mock("POST", "/api/chat")
        .with_status(404)
        .with_body(r#"{"error":"model 'fehlt:1b' not found"}"#)
        .create();
    let p = OllamaProvider::new(&server.url(), "fehlt:1b", T).unwrap();
    let err = p
        .chat(&ChatRequest::simple("Hallo"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("not found"), "{err}");

    let mut server = Server::new();
    server
        .mock("POST", "/api/chat")
        .with_body(r#"{"model":"m","message":{"role":"assistant","content":"{\"antw"},"done":true,"done_reason":"length"}"#)
        .create();
    let p = OllamaProvider::new(&server.url(), "m", T).unwrap();
    assert!(p.chat(&ChatRequest::simple("x")).unwrap().truncated);
    assert!(p.chat_json(&ChatRequest::simple("x"), &schema()).is_err());
}

#[test]
fn ollama_lists_models() {
    let mut server = Server::new();
    server
        .mock("GET", "/api/tags")
        .with_body(r#"{"models":[{"name":"synth-a:8b","size":5200000000,"details":{}},{"name":"synth-b:20b","size":13000000000}]}"#)
        .create();
    let p = OllamaProvider::new(&server.url(), "synth-a:8b", T).unwrap();
    let names: Vec<_> = p
        .list_models()
        .unwrap()
        .into_iter()
        .map(|m| m.name)
        .collect();
    assert_eq!(names, ["synth-a:8b", "synth-b:20b"]);
}

#[test]
fn ollama_unreachable_is_a_clear_error() {
    // Port 9 (discard) auf localhost: hier läuft kein Ollama.
    let p = OllamaProvider::new("http://127.0.0.1:9", "m", Duration::from_secs(2)).unwrap();
    let err = p.list_models().unwrap_err().to_string();
    assert!(err.contains("nicht erreichbar"), "{err}");
}

#[test]
fn ollama_locality_depends_on_host() {
    for (url, local) in [
        ("http://localhost:11434", true),
        ("http://127.0.0.1:11434", true),
        ("http://[::1]:11434", true),
        ("http://192.168.1.20:11434", false),
        ("https://ollama.example.org", false),
    ] {
        assert_eq!(is_loopback(&parse_url(url).unwrap()), local, "{url}");
    }
    let remote = OllamaProvider::new("http://192.168.1.20:11434", "m", T).unwrap();
    assert_eq!(remote.locality(), Locality::Cloud);
    assert!(parse_url("ftp://localhost").is_err());
}

// ---------- Claude ----------

fn claude(server: &Server) -> ClaudeProvider {
    ClaudeProvider::with_base(
        &server.url(),
        Secret::new(KEY.into()),
        "claude-opus-5-5",
        "high",
        T,
    )
    .unwrap()
}

#[test]
fn claude_request_shape_and_text_blocks() {
    let mut server = Server::new();
    let m = server
        .mock("POST", "/v1/messages")
        .match_header("x-api-key", KEY)
        .match_header("anthropic-version", "2026-10-21")
        .match_header("anthropic-beta", "server-side-fallback-2026-07-01")
        .match_body(Matcher::PartialJson(json!({
            "model": "claude-opus-5-5",
            "system": "Du bist ein Lehrer.",
            "messages": [{"role": "user", "content": "Frage (synthetisch)"}],
            "output_config": {
                "effort": "high",
                "format": {"type": "json_schema", "schema": schema()}
            },
            "fallbacks": "default"
        })))
        .with_status(200)
        .with_body(
            json!({
                "model": "claude-opus-5-5",
                "stop_reason": "end_turn",
                "content": [
                    {"type": "thinking", "thinking": ""},
                    {"type": "text", "text": "{\"antwort\":"},
                    {"type": "text", "text": " \"Synthetisch\"}"}
                ]
            })
            .to_string(),
        )
        .create();
    let p = claude(&server);
    assert_eq!(p.locality(), Locality::Cloud);
    let req = ChatRequest {
        system: Some("Du bist ein Lehrer.".into()),
        messages: vec![ChatMessage::user("Frage (synthetisch)")],
        json_schema: None,
    };
    let v = p.chat_json(&req, &schema()).unwrap();
    assert_eq!(v["antwort"], "Synthetisch");
    m.assert();
}

#[test]
fn claude_errors_never_contain_the_key() {
    let mut server = Server::new();
    server
        .mock("POST", "/v1/messages")
        .with_status(401)
        .with_body(
            json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}})
                .to_string(),
        )
        .create();
    let err = claude(&server)
        .chat(&ChatRequest::simple("x"))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("401") && err.contains("authentication_error"),
        "{err}"
    );
    assert!(!err.contains(KEY));
    // Auch Debug-Ausgaben enthalten den Key nicht.
    let p = claude(&server);
    assert!(!format!("{:?}", p.name()).contains(KEY));
}

#[test]
fn claude_refusal_is_an_error() {
    let mut server = Server::new();
    server
        .mock("POST", "/v1/messages")
        .with_body(
            json!({"model": "claude-opus-5-5", "stop_reason": "refusal",
                   "stop_details": {"type": "refusal", "category": "cyber"}, "content": []})
            .to_string(),
        )
        .create();
    let err = claude(&server)
        .chat(&ChatRequest::simple("x"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("abgelehnt") && err.contains("cyber"), "{err}");
}

#[test]
fn claude_without_fallback_model_sends_no_beta() {
    let mut server = Server::new();
    let m = server
        .mock("POST", "/v1/messages")
        .match_header("anthropic-beta", Matcher::Missing)
        .with_body(r#"{"model":"claude-haiku-5-5","stop_reason":"end_turn","content":[{"type":"text","text":"OK"}]}"#)
        .create();
    let p = ClaudeProvider::with_base(
        &server.url(),
        Secret::new(KEY.into()),
        "claude-haiku-5-5",
        "low",
        T,
    )
    .unwrap();
    assert_eq!(p.chat(&ChatRequest::simple("x")).unwrap().text, "OK");
    m.assert();
    assert!(
        ClaudeProvider::with_base(&server.url(), Secret::new(KEY.into()), "m", "extrem", T)
            .is_err()
    );
    assert!(
        ClaudeProvider::with_base(&server.url(), Secret::new(" ".into()), "m", "low", T).is_err()
    );
}

// ---------- API-Keys (#45) ----------

#[test]
fn key_check_uses_models_endpoint_and_accepts_valid_key() {
    let mut server = Server::new();
    let m = server
        .mock("GET", "/v1/models")
        .match_query(Matcher::UrlEncoded("limit".into(), "1".into()))
        .match_header("x-api-key", KEY)
        .match_header("anthropic-version", claude::API_VERSION)
        .with_status(200)
        .with_body(json!({"data": [{"id": "synth-model"}], "has_more": true}).to_string())
        .create();
    keys::verify_key_at(
        keys::KeyProvider::Claude,
        &server.url(),
        &Secret::new(format!("  {KEY}\n")),
        T,
    )
    .unwrap();
    m.assert();
}

#[test]
fn key_check_rejects_invalid_key_without_leaking_it() {
    let mut server = Server::new();
    server
        .mock("GET", "/v1/models")
        .match_query(Matcher::Any)
        .with_status(401)
        .with_body(
            json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}})
                .to_string(),
        )
        .create();
    let err = keys::verify_key_at(
        keys::KeyProvider::Claude,
        &server.url(),
        &Secret::new(KEY.into()),
        T,
    )
    .unwrap_err()
    .to_string();
    assert!(
        err.contains("401") && err.contains("ai key set claude"),
        "{err}"
    );
    assert!(!err.contains(KEY));
    assert!(keys::verify_key_at(
        keys::KeyProvider::Claude,
        &server.url(),
        &Secret::new("  ".into()),
        T
    )
    .is_err());
}

#[test]
fn keys_store_trim_forget_and_parse() {
    use keys::KeyProvider;
    let store = MemoryTokenStore::default();
    let p = KeyProvider::parse("Anthropic").unwrap();
    assert_eq!(p, KeyProvider::Claude);
    assert!(KeyProvider::parse("synth-anbieter").is_err());
    assert!(!keys::has_key(&store, p).unwrap());
    let err = keys::require_key(&store, p).unwrap_err().to_string();
    assert!(err.contains("ai key set claude"), "{err}");
    assert!(keys::store_key(&store, p, &Secret::new(" ".into())).is_err());
    keys::store_key(&store, p, &Secret::new(format!(" {KEY} "))).unwrap();
    // Bestehender Schlüssel aus P5 bleibt gültig.
    assert_eq!(
        store.get(claude::KEYRING_KEY).unwrap().unwrap().expose(),
        KEY
    );
    assert_eq!(keys::require_key(&store, p).unwrap().expose(), KEY);
    keys::forget_key(&store, p).unwrap();
    assert!(!keys::has_key(&store, p).unwrap());
    // Erklärung nennt, dass ein Abo allein nicht reicht.
    assert!(p.key_help().contains("API-Key") && p.key_help().contains("Abo"));
}

// ---------- Einstellungen und Datenschutz ----------

#[test]
fn config_roundtrip_has_no_secret_and_builds_provider() {
    let dir = std::env::temp_dir().join(crate::ids::new_id("lbai"));
    let mut cfg = AiConfig::load(&dir).unwrap();
    assert_eq!(cfg.provider, ProviderChoice::Ollama);
    let store = MemoryTokenStore::default();
    // Ohne Modell: klare Meldung
    assert!(cfg.provider(&store).is_err());
    cfg.ollama.model = Some("synth:8b".into());
    assert_eq!(cfg.provider(&store).unwrap().locality(), Locality::Local);

    cfg.provider = ProviderChoice::Claude;
    assert!(cfg.provider(&store).is_err());
    store
        .set(claude::KEYRING_KEY, &Secret::new(KEY.into()))
        .unwrap();
    assert_eq!(cfg.provider(&store).unwrap().locality(), Locality::Cloud);
    cfg.save(&dir).unwrap();
    let saved = std::fs::read_to_string(config::config_path(&dir)).unwrap();
    assert!(!saved.contains(KEY));
    assert_eq!(AiConfig::load(&dir).unwrap(), cfg);
    std::fs::remove_dir_all(dir).unwrap();
}

struct FakeCloud;
impl LlmProvider for FakeCloud {
    fn name(&self) -> String {
        "Fake".into()
    }
    fn locality(&self) -> Locality {
        Locality::Cloud
    }
    fn chat(&self, _: &ChatRequest) -> Result<ChatResponse> {
        unreachable!()
    }
}

#[test]
fn cloud_needs_permission_per_subject() {
    let db = Db::open_in_memory().unwrap();
    let lf7 = db.create_subject("LF7").unwrap();
    let local = OllamaProvider::new("http://localhost:11434", "m", T).unwrap();
    assert!(ensure_allowed(&db, &lf7, &local).is_ok());
    let err = ensure_allowed(&db, &lf7, &FakeCloud).unwrap_err();
    assert!(matches!(err, Error::CloudNotAllowed(_)));
    db.set_cloud_ai(&lf7.id, true).unwrap();
    assert!(ensure_allowed(&db, &lf7, &FakeCloud).is_ok());
    db.set_cloud_ai(&lf7.id, false).unwrap();
    assert!(ensure_allowed(&db, &lf7, &FakeCloud).is_err());
    assert!(db.set_cloud_ai("sub_gibtsnicht", true).is_err());
}

// ---------- Ollama: Streaming und Embeddings ----------

#[test]
fn ollama_streams_ndjson() {
    let mut server = Server::new();
    let body = [
        r#"{"model":"m","message":{"role":"assistant","content":"Ein "},"done":false}"#,
        r#"{"model":"m","message":{"role":"assistant","content":"Standard."},"done":false}"#,
        r#"{"model":"m","message":{"role":"assistant","content":""},"done":true,"done_reason":"stop"}"#,
    ]
    .join("\n");
    let m = server
        .mock("POST", "/api/chat")
        .match_body(Matcher::PartialJson(json!({"stream": true})))
        .with_header("content-type", "application/x-ndjson")
        .with_body(body)
        .create();
    let p = OllamaProvider::new(&server.url(), "m", T).unwrap();
    let mut pieces = Vec::new();
    let r = p
        .chat_stream(&ChatRequest::simple("x"), &mut |t| {
            pieces.push(t.to_string())
        })
        .unwrap();
    assert_eq!(pieces, ["Ein ", "Standard."]);
    assert_eq!(r.text, "Ein Standard.");
    assert!(!r.truncated);
    m.assert();
}

#[test]
fn ollama_stream_error_line_is_reported() {
    let mut server = Server::new();
    server
        .mock("POST", "/api/chat")
        .with_body(r#"{"error":"synthetischer Abbruch"}"#)
        .create();
    let p = OllamaProvider::new(&server.url(), "m", T).unwrap();
    let err = p
        .chat_stream(&ChatRequest::simple("x"), &mut |_| {})
        .unwrap_err()
        .to_string();
    assert!(err.contains("synthetischer Abbruch"), "{err}");
}

#[test]
fn ollama_embeds_batches() {
    use super::ollama::OllamaEmbedder;
    let mut server = Server::new();
    let m = server
        .mock("POST", "/api/embed")
        .match_body(Matcher::Json(
            json!({"model": "synth-embed", "input": ["a", "b"]}),
        ))
        .with_body(r#"{"model":"synth-embed","embeddings":[[0.1,0.2],[0.3,0.4]]}"#)
        .create();
    let e = OllamaEmbedder::new(&server.url(), "synth-embed", T).unwrap();
    assert_eq!(e.model_id(), "ollama:synth-embed");
    assert_eq!(e.locality(), Locality::Local);
    let v = e.embed(&["a".into(), "b".into()]).unwrap();
    assert_eq!(v, vec![vec![0.1f32, 0.2], vec![0.3, 0.4]]);
    m.assert();
    assert!(e.embed(&[]).unwrap().is_empty());
}

// ---------- Claude Code (Abo, #50) ----------
// Statt der echten CLI läuft ein Fake-Skript, das Argumente und stdin
// mitschreibt und eine vorbereitete Antwort ausgibt. Alles SYNTHETISCH.

#[cfg(unix)]
mod claude_code_fake {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use serde_json::json;

    use super::super::claude_code::ClaudeCodeProvider;
    use super::super::*;
    use super::{schema, T};

    struct Fake {
        dir: PathBuf,
    }

    impl Fake {
        /// `stdout` wird ausgegeben, `code` ist der Exit-Code.
        fn new(stdout: &str, code: i32) -> Self {
            let dir = std::env::temp_dir().join(crate::ids::new_id("lbccfake"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("out"), stdout).unwrap();
            let script = format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{d}/args'\npwd > '{d}/cwd'\ncat > '{d}/stdin'\ncat '{d}/out'\nexit {code}\n",
                d = dir.display()
            );
            let p = dir.join("claude");
            std::fs::write(&p, script).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            Self { dir }
        }
        fn provider(&self, model: Option<&str>, effort: Option<&str>) -> ClaudeCodeProvider {
            ClaudeCodeProvider::new(self.dir.join("claude"), model, effort, T).unwrap()
        }
        fn read(&self, f: &str) -> String {
            std::fs::read_to_string(self.dir.join(f)).unwrap_or_default()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn ok(extra: serde_json::Value) -> String {
        let mut v = json!({
            "type": "result",
            "subtype": "success",
            "is_error": false,
            "result": "Synthetische Antwort",
            "stop_reason": "end_turn",
            "modelUsage": {"claude-synth-1": {}}
        });
        for (k, val) in extra.as_object().unwrap() {
            v[k] = val.clone();
        }
        v.to_string()
    }

    #[test]
    fn sends_safe_flags_prompt_via_stdin_and_parses_text() {
        let f = Fake::new(&ok(json!({})), 0);
        let p = f.provider(Some("sonnet"), Some("high"));
        assert_eq!(p.locality(), Locality::Cloud);
        let req = ChatRequest {
            system: Some("Du bist ein Lehrer.".into()),
            messages: vec![ChatMessage::user("Was ist OPC UA? (synthetisch)")],
            json_schema: None,
        };
        let r = p.chat(&req).unwrap();
        assert_eq!(r.text, "Synthetische Antwort");
        assert_eq!(r.model, "claude-synth-1");
        assert!(!r.truncated);
        let args: Vec<String> = f.read("args").lines().map(str::to_string).collect();
        for needed in [
            "-p",
            "--output-format",
            "json",
            "--no-session-persistence",
            "--tools",
            "--disallowedTools",
            "mcp__*",
            "--strict-mcp-config",
            "--system-prompt",
            "Du bist ein Lehrer.",
            "--model",
            "sonnet",
            "--effort",
            "high",
        ] {
            assert!(args.iter().any(|a| a == needed), "{needed} fehlt: {args:?}");
        }
        // Werkzeuge aus: direkt nach --tools steht ein leeres Argument.
        let i = args.iter().position(|a| a == "--tools").unwrap();
        assert_eq!(args[i + 1], "");
        assert!(!args.iter().any(|a| a == "--bare"));
        // Prompt nur über stdin, nicht in den Argumenten.
        assert_eq!(f.read("stdin"), "Was ist OPC UA? (synthetisch)");
        assert!(!args.iter().any(|a| a.contains("OPC UA")));
        // Arbeitsordner ist ein eigener Temp-Ordner, der danach weg ist.
        let cwd = f.read("cwd");
        assert!(cwd.contains("learnbro-cc"), "{cwd}");
        assert!(!std::path::Path::new(cwd.trim()).exists());
    }

    #[test]
    fn json_schema_uses_structured_output() {
        let f = Fake::new(
            &ok(json!({"result": "", "structured_output": {"antwort": "Synthetisch"}})),
            0,
        );
        let v = f
            .provider(None, None)
            .chat_json(&ChatRequest::simple("x"), &schema())
            .unwrap();
        assert_eq!(v["antwort"], "Synthetisch");
        let args = f.read("args");
        assert!(args.contains("--json-schema"));
        assert!(args.contains("\"additionalProperties\":false"));
        assert!(!args.contains("--model") && !args.contains("--effort"));
    }

    #[test]
    fn json_falls_back_to_result_text() {
        let f = Fake::new(&ok(json!({"result": "{\"antwort\": \"aus Text\"}"})), 0);
        let v = f
            .provider(None, None)
            .chat_json(&ChatRequest::simple("x"), &schema())
            .unwrap();
        assert_eq!(v["antwort"], "aus Text");
    }

    #[test]
    fn errors_and_truncation() {
        // Nicht angemeldet: is_error mit Hinweis (Form wie echte CLI-Ausgabe).
        let f = Fake::new(
            &ok(json!({"is_error": true, "result": "Authentication error · not signed in"})),
            1,
        );
        let err = f
            .provider(None, None)
            .chat(&ChatRequest::simple("x"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("angemeldet"), "{err}");

        let f = Fake::new("kein json", 2);
        assert!(f
            .provider(None, None)
            .chat(&ChatRequest::simple("x"))
            .is_err());

        let f = Fake::new(&ok(json!({"stop_reason": "max_tokens"})), 0);
        let r = f
            .provider(None, None)
            .chat(&ChatRequest::simple("x"))
            .unwrap();
        assert!(r.truncated);
    }

    #[test]
    fn multi_turn_is_rendered_as_transcript() {
        let f = Fake::new(&ok(json!({})), 0);
        let req = ChatRequest {
            system: None,
            messages: vec![
                ChatMessage::user("Erste Frage"),
                ChatMessage {
                    role: Role::Assistant,
                    content: "Erste Antwort".into(),
                },
                ChatMessage::user("Zweite Frage"),
            ],
            json_schema: None,
        };
        f.provider(None, None).chat(&req).unwrap();
        let s = f.read("stdin");
        assert!(s.contains("Nutzer:\nErste Frage") && s.contains("Assistent:\nErste Antwort"));
        assert!(s.trim_end().ends_with("letzte Nachricht des Nutzers."));
    }

    #[test]
    fn auth_status_and_version() {
        let f = Fake::new(r#"{"loggedIn": true, "authMethod": "claude.ai"}"#, 0);
        let a = f.provider(None, None).auth_status().unwrap();
        assert!(a.logged_in && a.uses_subscription());
        assert!(f.read("args").starts_with("auth\nstatus"));

        let f = Fake::new(r#"{"loggedIn": false, "authMethod": "none"}"#, 1);
        assert!(!f.provider(None, None).auth_status().unwrap().logged_in);

        let f = Fake::new(r#"{"authMethod": "api_key"}"#, 0);
        let a = f.provider(None, None).auth_status().unwrap();
        assert!(a.logged_in && !a.uses_subscription());

        let f = Fake::new("2.1.339 (Claude Code)\n", 0);
        assert_eq!(
            f.provider(None, None).version().unwrap(),
            "2.1.339 (Claude Code)"
        );
    }

    #[test]
    fn missing_program_and_bad_settings() {
        let p =
            ClaudeCodeProvider::new("/nonexistent/learnbro-synth/claude", None, None, T).unwrap();
        let err = p.chat(&ChatRequest::simple("x")).unwrap_err().to_string();
        assert!(err.contains("nicht gefunden"), "{err}");
        assert!(ClaudeCodeProvider::new("claude", None, Some("riesig"), T).is_err());
        assert!(ClaudeCodeProvider::new("claude", Some("--bare"), None, T).is_err());
        assert!(ClaudeCodeProvider::new("", None, None, T).is_err());
    }

    #[test]
    fn config_selects_claude_code() {
        let cfg = super::super::config::AiConfig {
            provider: super::super::config::ProviderChoice::ClaudeCode,
            ..Default::default()
        };
        let store = crate::moodle::token_store::MemoryTokenStore::default();
        let p = cfg.provider(&store).unwrap();
        assert_eq!(p.name(), "Claude Code (Abo)");
        let s = serde_json::to_string(&cfg).unwrap();
        assert!(s.contains("\"claude-code\""), "{s}");
        // Alte ai.json ohne claude_code-Block bleibt lesbar.
        let old: super::super::config::AiConfig =
            serde_json::from_str(r#"{"provider":"ollama"}"#).unwrap();
        assert_eq!(old.claude_code.program, "claude");
    }
}

// ---------- KI pro Aufgabe (#47) ----------

#[test]
fn provider_per_purpose_override_and_critic() {
    use super::config::{Purpose, TaskProviders};
    let store = MemoryTokenStore::default();
    let mut cfg = AiConfig::default();
    cfg.ollama.model = Some("synth:8b".into());
    // Ohne Zuordnung: überall der Standard, keine eigene Kritik-KI.
    for p in Purpose::ALL {
        assert_eq!(cfg.choice_for(*p, None), ProviderChoice::Ollama);
    }
    assert!(cfg
        .critic_for(ProviderChoice::Ollama, &store)
        .unwrap()
        .is_none());

    cfg.tasks
        .set(Purpose::Sheet, Some(ProviderChoice::ClaudeCode));
    cfg.tasks.set(Purpose::Critic, Some(ProviderChoice::Ollama));
    assert_eq!(
        cfg.choice_for(Purpose::Sheet, None),
        ProviderChoice::ClaudeCode
    );
    assert_eq!(cfg.choice_for(Purpose::Chat, None), ProviderChoice::Ollama);
    // --ai geht vor.
    assert_eq!(
        cfg.choice_for(Purpose::Sheet, Some(ProviderChoice::Ollama)),
        ProviderChoice::Ollama
    );
    let sheet = cfg.provider_for(Purpose::Sheet, None, &store).unwrap();
    assert_eq!(sheet.name(), "Claude Code (Abo)");
    // Kritik-KI nur, wenn sie sich vom Generator unterscheidet.
    let critic = cfg
        .critic_for(ProviderChoice::ClaudeCode, &store)
        .unwrap()
        .unwrap();
    assert_eq!(critic.locality(), Locality::Local);
    assert!(cfg
        .critic_for(ProviderChoice::Ollama, &store)
        .unwrap()
        .is_none());
    // Claude ohne Key: verständlicher Fehler.
    cfg.tasks.set(Purpose::Task, Some(ProviderChoice::Claude));
    let err = cfg
        .provider_for(Purpose::Task, None, &store)
        .err()
        .unwrap()
        .to_string();
    assert!(err.contains("ai key set claude"), "{err}");

    // Speichern und Laden; alte ai.json ohne `tasks` bleibt lesbar.
    let json = serde_json::to_string(&cfg).unwrap();
    assert!(json.contains(r#""sheet":"claude-code""#), "{json}");
    let back: AiConfig = serde_json::from_str(&json).unwrap();
    assert_eq!(back, cfg);
    let old: AiConfig = serde_json::from_str(r#"{"provider":"claude"}"#).unwrap();
    assert_eq!(old.tasks, TaskProviders::default());
}

// ---------- OpenAI-kompatibel (#46) ----------

mod openai_compat {
    use super::*;
    use crate::llm::openai::{normalize_base, JsonMode, OpenAiCompatProvider};

    const OKEY: &str = "sk-SYNTH-openai-key-0123456789";

    fn provider(base: &str, mode: JsonMode) -> OpenAiCompatProvider {
        OpenAiCompatProvider::new(base, Some(Secret::new(OKEY.into())), "synth-model", mode, T)
            .unwrap()
    }

    fn ok_body(content: &str, finish: &str) -> String {
        json!({
            "model": "synth-model-2026",
            "choices": [{"index": 0, "finish_reason": finish,
                "message": {"role": "assistant", "content": content, "refusal": null}}]
        })
        .to_string()
    }

    #[test]
    fn chat_sends_bearer_key_and_parses_answer() {
        let mut server = Server::new();
        let m = server
            .mock("POST", "/v1/chat/completions")
            .match_header("authorization", format!("Bearer {OKEY}").as_str())
            .match_body(Matcher::PartialJson(json!({
                "model": "synth-model",
                "messages": [
                    {"role": "system", "content": "Du bist ein Lehrer."},
                    {"role": "user", "content": "Hallo"}
                ]
            })))
            .with_status(200)
            .with_body(ok_body("Servus", "stop"))
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        let r = p
            .chat(&ChatRequest {
                system: Some("Du bist ein Lehrer.".into()),
                messages: vec![ChatMessage::user("Hallo")],
                json_schema: None,
            })
            .unwrap();
        assert_eq!(r.text, "Servus");
        assert_eq!(r.model, "synth-model-2026");
        assert!(!r.truncated);
        m.assert();
    }

    #[test]
    fn json_schema_is_sent_strict() {
        let mut server = Server::new();
        let m = server
            .mock("POST", "/v1/chat/completions")
            .match_body(Matcher::PartialJson(json!({
                "response_format": {
                    "type": "json_schema",
                    "json_schema": {"name": "antwort", "schema": schema(), "strict": true}
                }
            })))
            .with_status(200)
            .with_body(ok_body("{\"antwort\": \"Ein Standard\"}", "stop"))
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        let v = p
            .chat_json(&ChatRequest::simple("Was ist OPC UA?"), &schema())
            .unwrap();
        assert_eq!(v["antwort"], "Ein Standard");
        m.assert();
    }

    #[test]
    fn json_object_mode_puts_schema_into_system_prompt() {
        let mut server = Server::new();
        let m = server
            .mock("POST", "/v1/chat/completions")
            .match_body(Matcher::PartialJson(json!({
                "response_format": {"type": "json_object"}
            })))
            .match_body(Matcher::Regex("JSON Schema".into()))
            .with_status(200)
            .with_body(ok_body("{\"antwort\": \"x\"}", "stop"))
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Object);
        let v = p
            .chat_json(&ChatRequest::simple("Frage"), &schema())
            .unwrap();
        assert_eq!(v["antwort"], "x");
        m.assert();
    }

    #[test]
    fn refusal_is_an_error() {
        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(200)
            .with_body(
                json!({"choices": [{"finish_reason": "stop",
                    "message": {"role": "assistant", "content": null,
                                "refusal": "Dabei kann ich nicht helfen."}}]})
                .to_string(),
            )
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        let err = p.chat(&ChatRequest::simple("x")).unwrap_err().to_string();
        assert!(
            err.contains("abgelehnt") && err.contains("nicht helfen"),
            "{err}"
        );
    }

    #[test]
    fn length_is_truncated() {
        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(200)
            .with_body(ok_body("{\"antwort\": \"abg", "length"))
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        assert!(p.chat(&ChatRequest::simple("x")).unwrap().truncated);
        let err = p
            .chat_json(&ChatRequest::simple("x"), &schema())
            .unwrap_err()
            .to_string();
        assert!(err.contains("abgeschnitten"), "{err}");
    }

    #[test]
    fn auth_and_rate_limit_errors_have_hints_and_no_key() {
        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(401)
            .with_body(
                json!({"error": {"message": format!("Incorrect API key: {OKEY}")}}).to_string(),
            )
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        let err = p.chat(&ChatRequest::simple("x")).unwrap_err().to_string();
        assert!(err.contains("401") && err.contains("ai key set"), "{err}");
        assert!(!err.contains(OKEY), "Key in Fehlermeldung: {err}");

        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(429)
            .with_body(json!({"error": {"message": "Rate limit"}}).to_string())
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        let err = p.chat(&ChatRequest::simple("x")).unwrap_err().to_string();
        assert!(err.contains("429") && err.contains("Ratenlimit"), "{err}");
    }

    #[test]
    fn redirects_are_not_followed() {
        let mut other = Server::new();
        let target = other
            .mock("POST", "/steal")
            .with_status(200)
            .with_body(ok_body("x", "stop"))
            .expect(0)
            .create();
        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(307)
            .with_header("location", &format!("{}/steal", other.url()))
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        assert!(p.chat(&ChatRequest::simple("x")).is_err());
        target.assert();
    }

    #[test]
    fn lists_models() {
        let mut server = Server::new();
        let m = server
            .mock("GET", "/v1/models")
            .match_header("authorization", format!("Bearer {OKEY}").as_str())
            .with_status(200)
            .with_body(json!({"data": [{"id": "a-1"}, {"id": "b-2"}]}).to_string())
            .create();
        let p = provider(&format!("{}/v1", server.url()), JsonMode::Schema);
        assert_eq!(p.list_models().unwrap(), vec!["a-1", "b-2"]);
        m.assert();
    }

    #[test]
    fn locality_and_key_rules() {
        let local =
            OpenAiCompatProvider::new("http://localhost:1234/v1", None, "m", JsonMode::Schema, T)
                .unwrap();
        assert_eq!(local.locality(), Locality::Local);
        let cloud = provider("https://api.openai.com/v1", JsonMode::Schema);
        assert_eq!(cloud.locality(), Locality::Cloud);
        // Cloud ohne Key, Klartext-HTTP zu fremdem Host, Zugangsdaten in der URL
        assert!(OpenAiCompatProvider::new(
            "https://api.openai.com/v1",
            None,
            "m",
            JsonMode::Schema,
            T
        )
        .is_err());
        assert!(normalize_base("http://example.com/v1").is_err());
        assert!(normalize_base("https://user:pw@example.com/v1").is_err());
        assert!(normalize_base("ftp://example.com").is_err());
    }

    /// OmniRoute (synthetische Adresse/Keys): läuft lokal, leitet aber an die Cloud weiter.
    #[test]
    fn omniroute_gateway_counts_as_cloud_and_needs_key() {
        use crate::llm::openai::{is_gateway_url, preset_url, OMNIROUTE_URL};
        assert_eq!(preset_url("omniroute"), Some(OMNIROUTE_URL));
        assert!(is_gateway_url(&normalize_base(OMNIROUTE_URL).unwrap()));
        assert!(!is_gateway_url(
            &normalize_base("http://localhost:1234/v1").unwrap()
        ));
        // Ohne Key kein Gateway, mit Key gilt es als Cloud (trotz Loopback).
        let no_key =
            OpenAiCompatProvider::new(OMNIROUTE_URL, None, "auto", JsonMode::Schema, T).unwrap();
        assert!(no_key.into_gateway().is_err());
        let gw = provider(OMNIROUTE_URL, JsonMode::Schema)
            .into_gateway()
            .unwrap();
        assert_eq!(gw.locality(), Locality::Cloud);
        // über die Einstellungen
        let store = MemoryTokenStore::default();
        let mut cfg = AiConfig {
            provider: ProviderChoice::OpenAi,
            ..Default::default()
        };
        cfg.openai.base_url = OMNIROUTE_URL.into();
        cfg.openai.model = Some("auto".into());
        cfg.openai.gateway = true;
        assert!(cfg.openai(&store).is_err());
        store
            .set(
                crate::llm::openai::KEYRING_KEY,
                &Secret::new(OKEY.to_string()),
            )
            .unwrap();
        assert_eq!(cfg.openai(&store).unwrap().locality(), Locality::Cloud);
    }

    #[test]
    fn config_builds_provider_and_needs_model_and_key() {
        let store = MemoryTokenStore::default();
        let mut cfg = AiConfig {
            provider: ProviderChoice::OpenAi,
            ..Default::default()
        };
        cfg.openai.base_url = "https://api.openai.com/v1".into();
        assert!(cfg.provider(&store).is_err()); // kein Modell
        cfg.openai.model = Some("synth".into());
        assert!(cfg.provider(&store).is_err()); // kein Key
        store
            .set(
                keys::KeyProvider::OpenAi.keyring_key(),
                &Secret::new(OKEY.into()),
            )
            .unwrap();
        let p = cfg.provider(&store).unwrap();
        assert_eq!(p.locality(), Locality::Cloud);
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(!json.contains(OKEY));
        assert!(json.contains("\"provider\":\"openai\""));
    }
}

// ---------- Verbrauch und Kosten (#48) ----------

mod usage_tracking {
    use super::*;
    use crate::db::Db;
    use crate::llm::openai::{JsonMode, OpenAiCompatProvider};
    use crate::llm::usage::{find_price, month_start, Metered, Price, UsageLog};

    #[test]
    fn ollama_usage_from_eval_counts() {
        let mut server = Server::new();
        server
            .mock("POST", "/api/chat")
            .with_status(200)
            .with_body(
                json!({"model": "synth:1b", "message": {"role": "assistant", "content": "ok"},
                       "done": true, "done_reason": "stop",
                       "prompt_eval_count": 12, "eval_count": 34})
                .to_string(),
            )
            .create();
        let p = OllamaProvider::new(&server.url(), "synth:1b", T).unwrap();
        let u = p.chat(&ChatRequest::simple("x")).unwrap().usage.unwrap();
        assert_eq!((u.input_tokens, u.output_tokens), (12, 34));
    }

    #[test]
    fn ollama_stream_usage_from_last_line() {
        let mut server = Server::new();
        let body = [
            json!({"model": "synth:1b", "message": {"content": "Hal"}, "done": false}),
            json!({"model": "synth:1b", "message": {"content": "lo"}, "done": true,
                   "done_reason": "stop", "prompt_eval_count": 5, "eval_count": 2}),
        ]
        .map(|v| v.to_string())
        .join("\n");
        server
            .mock("POST", "/api/chat")
            .with_status(200)
            .with_body(body)
            .create();
        let p = OllamaProvider::new(&server.url(), "synth:1b", T).unwrap();
        let r = p
            .chat_stream(&ChatRequest::simple("x"), &mut |_| {})
            .unwrap();
        assert_eq!(r.text, "Hallo");
        assert_eq!(r.usage.unwrap().output_tokens, 2);
    }

    #[test]
    fn claude_and_openai_usage() {
        let mut server = Server::new();
        server
            .mock("POST", "/v1/messages")
            .with_status(200)
            .with_body(
                json!({"model": "claude-synth", "stop_reason": "end_turn",
                       "content": [{"type": "text", "text": "ok"}],
                       "usage": {"input_tokens": 100, "output_tokens": 20}})
                .to_string(),
            )
            .create();
        let c = ClaudeProvider::with_base(
            &server.url(),
            Secret::new(KEY.into()),
            "claude-synth",
            "high",
            T,
        )
        .unwrap();
        let u = c.chat(&ChatRequest::simple("x")).unwrap().usage.unwrap();
        assert_eq!((u.input_tokens, u.output_tokens), (100, 20));

        let mut server = Server::new();
        server
            .mock("POST", "/v1/chat/completions")
            .with_status(200)
            .with_body(
                json!({"choices": [{"finish_reason": "stop", "message": {"content": "ok"}}],
                       "usage": {"prompt_tokens": 7, "completion_tokens": 8, "total_tokens": 15}})
                .to_string(),
            )
            .create();
        let o = OpenAiCompatProvider::new(
            &format!("{}/v1", server.url()),
            Some(Secret::new("sk-SYNTH".into())),
            "m",
            JsonMode::Schema,
            T,
        )
        .unwrap();
        let u = o.chat(&ChatRequest::simple("x")).unwrap().usage.unwrap();
        assert_eq!((u.input_tokens, u.output_tokens), (7, 8));
    }

    #[test]
    fn missing_usage_is_none() {
        let mut server = Server::new();
        server
            .mock("POST", "/api/chat")
            .with_status(200)
            .with_body(json!({"message": {"content": "ok"}, "done": true}).to_string())
            .create();
        let p = OllamaProvider::new(&server.url(), "m", T).unwrap();
        assert!(p.chat(&ChatRequest::simple("x")).unwrap().usage.is_none());
    }

    struct Fake(bool);
    impl LlmProvider for Fake {
        fn name(&self) -> String {
            "fake".into()
        }
        fn locality(&self) -> Locality {
            if self.0 {
                Locality::Cloud
            } else {
                Locality::Local
            }
        }
        fn chat(&self, _: &ChatRequest) -> Result<ChatResponse> {
            Ok(ChatResponse {
                text: "GEHEIMER INHALT".into(),
                model: "fake-1".into(),
                truncated: false,
                usage: Some(Usage {
                    input_tokens: 1_000_000,
                    output_tokens: 500_000,
                }),
            })
        }
    }

    #[test]
    fn metered_records_and_db_sums_without_content() {
        let db = Db::open_in_memory().unwrap();
        let log = UsageLog::new();
        let cloud = Metered::new(Box::new(Fake(true)), "claude", "sheet", &log);
        let local = Metered::new(Box::new(Fake(false)), "ollama", "chat", &log);
        cloud.chat(&ChatRequest::simple("x")).unwrap();
        cloud.chat(&ChatRequest::simple("x")).unwrap();
        local.chat(&ChatRequest::simple("x")).unwrap();
        assert_eq!(log.len(), 3);
        assert_eq!(log.flush(&db).unwrap(), 3);
        assert!(log.is_empty());

        let rows = db.usage_summary(None).unwrap();
        assert_eq!(rows.len(), 2);
        let c = rows.iter().find(|r| r.provider == "claude").unwrap();
        assert!(c.cloud);
        assert_eq!(
            (c.calls, c.input_tokens, c.output_tokens),
            (2, 2_000_000, 1_000_000)
        );
        let l = rows.iter().find(|r| r.provider == "ollama").unwrap();
        assert!(!l.cloud);

        // Keine Inhalte in der Tabelle
        let dump: String = db
            .conn_for_test()
            .prepare("SELECT provider||model||purpose FROM ai_usage")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(!dump.contains("GEHEIMER"));

        // Kosten: lokal immer 0, Cloud aus Preistabelle
        let price = Price {
            model: "fake-1".into(),
            input_per_mtok: 2.0,
            output_per_mtok: 10.0,
            currency: "EUR".into(),
        };
        assert!((price.cost(c) - (2.0 * 2.0 + 1.0 * 10.0)).abs() < 1e-9);
        assert_eq!(price.cost(l), 0.0);
        assert!(find_price(std::slice::from_ref(&price), "FAKE-1").is_some());
        assert!(find_price(&[price], "andere").is_none());
    }

    #[test]
    fn usage_since_filters_by_time() {
        let db = Db::open_in_memory().unwrap();
        let e = crate::llm::usage::UsageEntry {
            provider: "claude".into(),
            model: "m".into(),
            purpose: "ask".into(),
            usage: Usage {
                input_tokens: 1,
                output_tokens: 1,
            },
            cloud: true,
        };
        db.record_usage_at(&e, 1_000).unwrap();
        db.record_usage_at(&e, 5_000_000).unwrap();
        assert_eq!(db.usage_summary(None).unwrap()[0].calls, 2);
        assert_eq!(db.usage_summary(Some(2_000_000)).unwrap()[0].calls, 1);
    }

    #[test]
    fn month_start_is_first_of_month_utc() {
        // 2026-12-09T21:48:26Z = 1796852906 → 2026-12-01T00:00:00Z = 1795305600
        assert_eq!(month_start(1_796_852_906), 1_796_083_200);
        assert_eq!(month_start(1_796_083_200), 1_796_083_200);
        // Schaltjahr: 2024-02-29T12:00:00Z = 1709208000 → 2024-02-01 = 1706745600
        assert_eq!(month_start(1_709_208_000), 1_706_745_600);
        assert_eq!(month_start(0), 0);
    }

    #[test]
    fn prices_roundtrip_in_config_without_secrets() {
        let mut cfg = AiConfig::default();
        cfg.prices.push(Price {
            model: "m".into(),
            input_per_mtok: 1.5,
            output_per_mtok: 6.0,
            currency: "USD".into(),
        });
        let dir = std::env::temp_dir().join(crate::ids::new_id("lbprice"));
        cfg.save(&dir).unwrap();
        assert_eq!(AiConfig::load(&dir).unwrap().prices, cfg.prices);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
