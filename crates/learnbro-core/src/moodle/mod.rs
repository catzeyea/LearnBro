//! Moodle-Client – **nur lesend**.
//!
//! Zugriff über die Web-Service-API, die auch die offizielle Moodle-App nutzt
//! (https://docs.moodle.org/dev/Creating_a_web_service_client):
//! - Token: `POST /login/token.php` mit `username`, `password`,
//!   `service=moodle_mobile_app` (an unserer Instanz bestätigt).
//! - Funktionen: `POST /webservice/rest/server.php` mit `wstoken`,
//!   `wsfunction`, `moodlewsrestformat=json`. Der Token steht so im Body
//!   statt in der URL und landet nicht in Server- oder Proxy-Logs.
//! - Dateien: `fileurl` + `token=<token>` als Query-Parameter (bestätigt).
//!
//! Sicherheit:
//! - Der Token der Schule kann auch schreiben. Aufrufbar sind hier nur die
//!   Varianten von [`MoodleFunction`]; der Funktionsname ist an die Variante
//!   gebunden, eine andere `wsfunction` lässt sich nicht übergeben.
//! - Der Token geht nur an den Host der Basis-URL (Host-Check beim Download),
//!   Weiterleitungen werden nicht verfolgt.
//! - Fehlermeldungen werden geschwärzt ([`crate::redact`]).
//!
//! Moodle meldet Fehler oft mit HTTP 200 und JSON (`error`/`errorcode` bei
//! token.php, `exception`/`errorcode`/`message` bei server.php). Deshalb wird
//! jede Antwort darauf geprüft.

pub mod config;
pub mod session;
pub mod token_store;
pub mod types;

use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

use crate::error::{Error, Result};
use crate::redact::redact;
use crate::secret::Secret;
use types::*;

/// User-Agent für alle Anfragen.
pub const USER_AGENT: &str = concat!(
    "LearnBro/",
    env!("CARGO_PKG_VERSION"),
    " (privates Schulprojekt; nur lesender Zugriff)"
);

/// Service-Name der Moodle-App-Schnittstelle.
const MOBILE_SERVICE: &str = "moodle_mobile_app";

/// Grenze für JSON-Antworten (Kursinhalte können groß werden).
const MAX_JSON_BYTES: u64 = 20 * 1024 * 1024;

/// Erlaubte (lesende) Moodle-Funktionen samt Parametern.
///
/// Neue Funktionen nur nach Absprache ergänzen und nur lesende.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoodleFunction {
    /// `core_webservice_get_site_info`
    SiteInfo,
    /// `core_enrol_get_users_courses`
    UsersCourses { userid: i64 },
    /// `core_course_get_contents`
    CourseContents { courseid: i64 },
    /// `mod_assign_get_assignments`
    Assignments { courseids: Vec<i64> },
    /// `mod_page_get_pages_by_courses`
    Pages { courseids: Vec<i64> },
}

impl MoodleFunction {
    /// Name der Moodle-Funktion.
    pub fn name(&self) -> &'static str {
        match self {
            Self::SiteInfo => "core_webservice_get_site_info",
            Self::UsersCourses { .. } => "core_enrol_get_users_courses",
            Self::CourseContents { .. } => "core_course_get_contents",
            Self::Assignments { .. } => "mod_assign_get_assignments",
            Self::Pages { .. } => "mod_page_get_pages_by_courses",
        }
    }

    /// Parameter im REST-Format (Arrays als `name[0]=..`).
    fn params(&self) -> Vec<(String, String)> {
        match self {
            Self::SiteInfo => vec![],
            Self::UsersCourses { userid } => vec![("userid".into(), userid.to_string())],
            Self::CourseContents { courseid } => vec![("courseid".into(), courseid.to_string())],
            Self::Assignments { courseids } | Self::Pages { courseids } => courseids
                .iter()
                .enumerate()
                .map(|(i, id)| (format!("courseids[{i}]"), id.to_string()))
                .collect(),
        }
    }
}

/// Einstellungen des Clients.
#[derive(Debug, Clone)]
pub struct ClientOptions {
    /// Mindestabstand zwischen zwei Anfragen (Höflichkeit gegenüber dem Server).
    pub request_delay: Duration,
    /// Zeitlimit pro Anfrage.
    pub timeout: Duration,
    /// System-Proxy aus Umgebungsvariablen benutzen.
    pub use_env_proxy: bool,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            request_delay: Duration::from_millis(500),
            timeout: Duration::from_secs(60),
            use_env_proxy: true,
        }
    }
}

/// Ergebnis eines Downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub bytes: u64,
    /// SHA-256 des Inhalts (hex)
    pub sha256: String,
    pub content_type: Option<String>,
}

pub(crate) fn agent(opts: &ClientOptions) -> ureq::Agent {
    let mut b = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(opts.timeout))
        .http_status_as_error(false)
        .max_redirects(0);
    if !opts.use_env_proxy {
        b = b.proxy(None);
    }
    b.build().into()
}

pub(crate) fn http_err(e: ureq::Error) -> Error {
    // Fehlertexte von ureq können URLs enthalten → schwärzen.
    Error::Http(redact(&e.to_string()))
}

/// Normalisiert die Basis-URL: nur http(s), ohne Query/Fragment, mit `/` am Ende.
pub fn parse_base_url(input: &str) -> Result<Url> {
    let mut url = Url::parse(input.trim())
        .map_err(|_| Error::InvalidInput("Basis-URL ist keine gültige URL".into()))?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err(Error::InvalidInput(
            "Basis-URL muss mit https:// beginnen".into(),
        ));
    }
    if url.host_str().is_none() {
        return Err(Error::InvalidInput("Basis-URL hat keinen Host".into()));
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        let p = format!("{}/", url.path());
        url.set_path(&p);
    }
    Ok(url)
}

fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme() == b.scheme()
        && a.host_str() == b.host_str()
        && a.port_or_known_default() == b.port_or_known_default()
}

/// Prüft eine JSON-Antwort auf Moodle-Fehler.
fn check_moodle_error(v: &Value) -> Result<()> {
    let Some(obj) = v.as_object() else {
        return Ok(());
    };
    let errorcode = obj.get("errorcode").and_then(Value::as_str);
    let message = obj
        .get("message")
        .or_else(|| obj.get("error"))
        .and_then(Value::as_str);
    if obj.contains_key("exception") || obj.contains_key("error") || errorcode.is_some() {
        return Err(Error::Moodle {
            errorcode: errorcode.unwrap_or("unknown").to_string(),
            message: redact(message.unwrap_or("Unbekannter Fehler")),
        });
    }
    Ok(())
}

fn read_json(mut resp: ureq::http::Response<ureq::Body>) -> Result<Value> {
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(MAX_JSON_BYTES)
        .read_to_vec()
        .map_err(http_err)?;
    let parsed: Option<Value> = serde_json::from_slice(&body).ok();
    if let Some(v) = &parsed {
        check_moodle_error(v)?;
    }
    if !(200..300).contains(&status) {
        return Err(Error::Http(format!("HTTP-Status {status}")));
    }
    parsed.ok_or_else(|| Error::Http("Antwort ist kein JSON".into()))
}

/// Holt einen Token über `/login/token.php`. Das Passwort wird nur für diese
/// Anfrage benutzt und nirgends gespeichert.
pub fn login_token(
    base_url: &Url,
    username: &str,
    password: &Secret<String>,
    opts: &ClientOptions,
) -> Result<Secret<String>> {
    let url = base_url
        .join("login/token.php")
        .map_err(|_| Error::InvalidInput("Basis-URL ungültig".into()))?;
    let resp = agent(opts)
        .post(url.as_str())
        .send_form([
            ("username", username),
            ("password", password.expose().as_str()),
            ("service", MOBILE_SERVICE),
        ])
        .map_err(http_err)?;
    let v = read_json(resp)?;
    v.get("token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(|t| Secret::new(t.to_string()))
        .ok_or_else(|| Error::Http("Antwort enthält keinen Token".into()))
}

/// Lesender Moodle-Client.
pub struct MoodleClient {
    base: Url,
    token: Secret<String>,
    agent: ureq::Agent,
    opts: ClientOptions,
    last_request: Cell<Option<Instant>>,
}

impl MoodleClient {
    /// Neuer Client für eine Basis-URL mit Token.
    pub fn new(base: Url, token: Secret<String>, opts: ClientOptions) -> Self {
        Self {
            agent: agent(&opts),
            base,
            token,
            opts,
            last_request: Cell::new(None),
        }
    }

    /// Token (maskiert; z.B. zum Ablegen im Schlüsselbund).
    pub fn token(&self) -> &Secret<String> {
        &self.token
    }

    /// Basis-URL.
    pub fn base_url(&self) -> &Url {
        &self.base
    }

    fn pace(&self) {
        if let Some(last) = self.last_request.get() {
            let elapsed = last.elapsed();
            if elapsed < self.opts.request_delay {
                std::thread::sleep(self.opts.request_delay - elapsed);
            }
        }
        self.last_request.set(Some(Instant::now()));
    }

    /// Ruft eine erlaubte Funktion auf und gibt das rohe JSON zurück.
    pub fn call_json(&self, f: &MoodleFunction) -> Result<Value> {
        self.pace();
        let url = self
            .base
            .join("webservice/rest/server.php")
            .map_err(|_| Error::InvalidInput("Basis-URL ungültig".into()))?;
        let mut form: Vec<(String, String)> = vec![
            ("wstoken".into(), self.token.expose().clone()),
            ("wsfunction".into(), f.name().into()),
            ("moodlewsrestformat".into(), "json".into()),
        ];
        form.extend(f.params());
        tracing::debug!(function = f.name(), "Moodle-Anfrage");
        let resp = self
            .agent
            .post(url.as_str())
            .send_form(form.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .map_err(http_err)?;
        read_json(resp)
    }

    fn call<T: DeserializeOwned>(&self, f: &MoodleFunction) -> Result<T> {
        let v = self.call_json(f)?;
        serde_json::from_value(v)
            .map_err(|e| Error::Http(format!("unerwartete Antwort von {}: {e}", f.name())))
    }

    /// Seiteninfo (Nutzer-ID, freigegebene Funktionen).
    pub fn site_info(&self) -> Result<SiteInfo> {
        self.call(&MoodleFunction::SiteInfo)
    }

    /// Kurse eines Nutzers.
    pub fn users_courses(&self, userid: i64) -> Result<Vec<Course>> {
        self.call(&MoodleFunction::UsersCourses { userid })
    }

    /// Abschnitte und Module eines Kurses.
    pub fn course_contents(&self, courseid: i64) -> Result<Vec<Section>> {
        self.call(&MoodleFunction::CourseContents { courseid })
    }

    /// Aufgaben (inkl. Aufgabentext) der angegebenen Kurse.
    pub fn assignments(&self, courseids: &[i64]) -> Result<AssignmentsResponse> {
        self.call(&MoodleFunction::Assignments {
            courseids: courseids.to_vec(),
        })
    }

    /// Textseiten (inkl. Inhalt) der angegebenen Kurse.
    pub fn pages(&self, courseids: &[i64]) -> Result<PagesResponse> {
        self.call(&MoodleFunction::Pages {
            courseids: courseids.to_vec(),
        })
    }

    /// Lädt eine kleine Textdatei (z.B. ein Buchkapitel als HTML) und gibt den
    /// Inhalt zurück. Gleiche Schutzregeln wie [`Self::download_file`]
    /// (Host-Check, keine Weiterleitungen, Größenlimit).
    pub fn fetch_text(&self, fileurl: &str, max_bytes: u64) -> Result<String> {
        let tmp = std::env::temp_dir().join(format!("{}.txt", crate::ids::new_id("txt")));
        let result = self
            .download_file(fileurl, &tmp, max_bytes)
            .and_then(|_| Ok(std::fs::read(&tmp)?));
        let _ = std::fs::remove_file(&tmp);
        Ok(String::from_utf8_lossy(&result?).into_owned())
    }

    /// Lädt eine Datei herunter und schreibt sie nach `dest`.
    ///
    /// - `fileurl` muss auf denselben Host (Schema, Host, Port) zeigen wie die
    ///   Basis-URL, sonst wird abgebrochen, bevor der Token gesendet wird.
    /// - Bricht ab, wenn `max_bytes` überschritten wird.
    /// - Erkennt, wenn statt der Datei ein JSON-Fehler kommt.
    /// - Schreibt zuerst in eine temporäre Datei; bei Fehlern bleibt `dest` unberührt.
    pub fn download_file(&self, fileurl: &str, dest: &Path, max_bytes: u64) -> Result<Download> {
        let mut url = Url::parse(fileurl)
            .map_err(|_| Error::DownloadRejected("fileurl ist keine gültige URL".into()))?;
        if !same_origin(&url, &self.base) {
            return Err(Error::DownloadRejected(format!(
                "fremder Host {} – Token wird nur an {} gesendet",
                url.host_str().unwrap_or("?"),
                self.base.host_str().unwrap_or("?")
            )));
        }
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(k, _)| k != "token")
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
        url.query_pairs_mut()
            .clear()
            .extend_pairs(pairs)
            .append_pair("token", self.token.expose());

        self.pace();
        let resp = self.agent.get(url.as_str()).call().map_err(http_err)?;
        let status = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        if let Some(len) = resp.body().content_length() {
            if len > max_bytes {
                return Err(Error::TooLarge { limit: max_bytes });
            }
        }
        let is_json = content_type.as_deref().is_some_and(|c| c.contains("json"));
        if is_json || !(200..300).contains(&status) {
            // Moodle-Fehler (z.B. ungültiger Token) werden hier gemeldet;
            // JSON ohne Fehlerfeld oder Fehlerstatus ist trotzdem keine Datei.
            read_json(resp)?;
            return Err(Error::DownloadRejected(format!(
                "Server lieferte keine Datei (HTTP {status})"
            )));
        }

        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = dest.with_extension("part");
        let result = (|| -> Result<Download> {
            let mut reader = resp.into_body().into_reader();
            let mut file = File::create(&tmp)?;
            let mut hasher = Sha256::new();
            let mut total: u64 = 0;
            let mut buf = vec![0u8; 64 * 1024];
            let mut first = true;
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| Error::Http(redact(&e.to_string())))?;
                if n == 0 {
                    break;
                }
                if first {
                    first = false;
                    // Manche Fehler kommen als JSON ohne passenden Content-Type.
                    if buf[..n].iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{') {
                        let mut rest = Vec::new();
                        (&mut reader)
                            .take(MAX_JSON_BYTES)
                            .read_to_end(&mut rest)
                            .map_err(|e| Error::Http(redact(&e.to_string())))?;
                        let mut all = buf[..n].to_vec();
                        all.extend(rest);
                        if let Ok(v) = serde_json::from_slice::<Value>(&all) {
                            check_moodle_error(&v)?;
                        }
                        // Gültiges JSON ohne Fehler: als Datei behandeln
                        total = all.len() as u64;
                        if total > max_bytes {
                            return Err(Error::TooLarge { limit: max_bytes });
                        }
                        hasher.update(&all);
                        file.write_all(&all)?;
                        break;
                    }
                }
                total += n as u64;
                if total > max_bytes {
                    return Err(Error::TooLarge { limit: max_bytes });
                }
                hasher.update(&buf[..n]);
                file.write_all(&buf[..n])?;
            }
            file.sync_all()?;
            let sha256 = hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            Ok(Download {
                bytes: total,
                sha256,
                content_type: content_type.clone(),
            })
        })();
        match result {
            Ok(d) => {
                std::fs::rename(&tmp, dest)?;
                Ok(d)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests;
