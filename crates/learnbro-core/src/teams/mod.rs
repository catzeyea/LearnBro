//! Microsoft Teams über Microsoft Graph – **nur lesend**.
//!
//! Quellen (alle Stand 2026-12-13):
//! - Teams des Nutzers: `GET /me/joinedTeams`, Berechtigung `Team.ReadBasic.All`
//!   (https://learn.microsoft.com/graph/api/user-list-joinedteams)
//! - Dateien: `GET /groups/{group-id}/drive/items/{item-id}/children`
//!   (https://learn.microsoft.com/graph/api/driveitem-list-children). Ein Team
//!   ist eine Microsoft-365-Gruppe, die Team-ID ist die Gruppen-ID.
//! - Inhalt: `GET …/items/{item-id}/content` antwortet mit `302` auf eine
//!   vorab autorisierte Adresse, die **keinen** `Authorization`-Header braucht
//!   (https://learn.microsoft.com/graph/api/driveitem-get-content).
//!
//! Noch **nicht an einer echten Instanz bestätigt** (offen, siehe
//! docs/TEAMS-GRAPH.md): ob `…/drive/items/root/children` für Gruppen-Laufwerke
//! funktioniert und welche Berechtigung (`Files.Read.All`/`Sites.Read.All`) der
//! Schul-Tenant dafür zulässt.
//!
//! Sicherheit:
//! - Nur GET, nur die Varianten von [`GraphRead`] (Whitelist).
//! - Der Token geht nur an den Host der Graph-Basis-URL. Weiterleitungen werden
//!   nicht automatisch verfolgt; die Download-Adresse bekommt **keinen** Token.
//! - Fehlertexte werden geschwärzt.

pub mod source;

use std::cell::Cell;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use serde::de::DeserializeOwned;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use url::Url;

use crate::error::{Error, Result};
use crate::moodle::{agent, http_err, ClientOptions, Download};
use crate::redact::redact;
use crate::secret::Secret;

pub use source::TeamsSource;

/// Standard-Basis-URL von Microsoft Graph (v1.0).
pub const GRAPH_BASE: &str = "https://graph.microsoft.com/v1.0/";

/// Grenze für JSON-Antworten.
const MAX_JSON_BYTES: u64 = 20 * 1024 * 1024;

/// Erlaubte (lesende) Graph-Anfragen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphRead {
    /// `GET /me/joinedTeams`
    JoinedTeams,
    /// `GET /teams/{team}/channels`
    Channels { team: String },
    /// `GET /teams/{team}/channels/{channel}/filesFolder`
    FilesFolder { team: String, channel: String },
    /// `GET /groups/{team}/drive/items/{item}/children` (`item` = `root` für die Wurzel)
    Children { team: String, item: String },
    /// `GET /groups/{team}/drive/items/{item}/content`
    Content { team: String, item: String },
}

/// Prüft eine ID aus Graph (GUID bzw. Laufwerks-Eintrags-ID) vor dem Einbau in einen Pfad.
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '!' | '.'))
}

/// Kanal-IDs sehen aus wie `19:abc…@thread.tacv2` (Doppelpunkt und @ erlaubt).
fn valid_channel_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '@'))
}

impl GraphRead {
    fn path(&self) -> Result<Vec<&str>> {
        match self {
            Self::JoinedTeams => Ok(vec!["me", "joinedTeams"]),
            Self::Channels { team } => {
                if !valid_id(team) {
                    return Err(Error::InvalidInput("ungültige Team-ID".into()));
                }
                Ok(vec!["teams", team, "channels"])
            }
            Self::FilesFolder { team, channel } => {
                if !valid_id(team) || !valid_channel_id(channel) {
                    return Err(Error::InvalidInput("ungültige Team- oder Kanal-ID".into()));
                }
                Ok(vec!["teams", team, "channels", channel, "filesFolder"])
            }
            Self::Children { team, item } | Self::Content { team, item } => {
                if !valid_id(team) || !valid_id(item) {
                    return Err(Error::InvalidInput("ungültige Team- oder Datei-ID".into()));
                }
                let last = if matches!(self, Self::Children { .. }) {
                    "children"
                } else {
                    "content"
                };
                Ok(vec!["groups", team, "drive", "items", item, last])
            }
        }
    }
}

/// Ein Team (nur die Felder, die Graph bei `joinedTeams` füllt).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub is_archived: Option<bool>,
}

/// Kanal eines Teams.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub id: String,
    pub display_name: String,
    #[serde(default)]
    pub membership_type: Option<String>,
}

/// Findet einen Kanal über den Namen: erst genau (ohne Groß-/Kleinschreibung),
/// sonst eindeutig als Teilstück. Mehrdeutig oder unbekannt → Fehler mit den
/// vorhandenen Namen.
pub fn resolve_channel<'a>(channels: &'a [Channel], name: &str) -> Result<&'a Channel> {
    let want = name.trim().to_lowercase();
    if let Some(c) = channels
        .iter()
        .find(|c| c.display_name.to_lowercase() == want)
    {
        return Ok(c);
    }
    let part: Vec<&Channel> = channels
        .iter()
        .filter(|c| !want.is_empty() && c.display_name.to_lowercase().contains(&want))
        .collect();
    match part.as_slice() {
        [one] => Ok(one),
        _ => {
            let names: Vec<&str> = channels.iter().map(|c| c.display_name.as_str()).collect();
            Err(Error::InvalidInput(format!(
                "Kanal „{name}“ nicht eindeutig gefunden. Vorhanden: {}",
                names.join(", ")
            )))
        }
    }
}

/// Eintrag eines Laufwerks (Datei oder Ordner).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub last_modified_date_time: Option<String>,
    #[serde(default)]
    pub web_url: Option<String>,
    #[serde(default)]
    pub file: Option<FileFacet>,
    #[serde(default)]
    pub folder: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileFacet {
    #[serde(default)]
    pub mime_type: Option<String>,
}

#[derive(Deserialize)]
struct Page<T> {
    #[serde(default = "Vec::new")]
    value: Vec<T>,
    #[serde(rename = "@odata.nextLink", default)]
    next_link: Option<String>,
}

/// Lesender Graph-Client.
pub struct GraphClient {
    base: Url,
    token: Secret<String>,
    agent: ureq::Agent,
    opts: ClientOptions,
    last_request: Cell<Option<Instant>>,
}

impl GraphClient {
    /// Client mit Token. `base` ist normalerweise [`GRAPH_BASE`].
    pub fn new(base: Url, token: Secret<String>, opts: ClientOptions) -> Self {
        Self {
            agent: agent(&opts),
            base,
            token,
            opts,
            last_request: Cell::new(None),
        }
    }

    /// Client für das echte Microsoft Graph mit Standard-Einstellungen.
    pub fn microsoft(token: Secret<String>) -> Self {
        let base = Url::parse(GRAPH_BASE).expect("GRAPH_BASE ist eine gültige URL");
        Self::new(base, token, ClientOptions::default())
    }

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

    fn url_for(&self, r: &GraphRead) -> Result<Url> {
        let mut url = self.base.clone();
        {
            let mut seg = url
                .path_segments_mut()
                .map_err(|_| Error::InvalidInput("Graph-Basis-URL ungültig".into()))?;
            seg.pop_if_empty();
            seg.extend(r.path()?);
        }
        Ok(url)
    }

    fn same_origin(&self, u: &Url) -> bool {
        u.scheme() == self.base.scheme()
            && u.host_str() == self.base.host_str()
            && u.port_or_known_default() == self.base.port_or_known_default()
    }

    fn get(&self, url: &Url) -> Result<ureq::http::Response<ureq::Body>> {
        // Token nur an den Graph-Host.
        if !self.same_origin(url) {
            return Err(Error::DownloadRejected(format!(
                "fremder Host {} – Token wird nur an {} gesendet",
                url.host_str().unwrap_or("?"),
                self.base.host_str().unwrap_or("?")
            )));
        }
        self.pace();
        self.agent
            .get(url.as_str())
            .header("Authorization", &format!("Bearer {}", self.token.expose()))
            .header("Accept", "application/json")
            .call()
            .map_err(http_err)
    }

    fn json_error(status: u16, body: &[u8]) -> Error {
        let v: Option<serde_json::Value> = serde_json::from_slice(body).ok();
        let (code, msg) = v
            .as_ref()
            .and_then(|v| v.get("error"))
            .map(|e| {
                (
                    e.get("code").and_then(|c| c.as_str()).unwrap_or("unknown"),
                    e.get("message").and_then(|m| m.as_str()).unwrap_or(""),
                )
            })
            .unwrap_or(("unknown", ""));
        let hint = match status {
            401 => " – Token ungültig oder abgelaufen",
            403 => " – fehlende Berechtigung oder Zustimmung (siehe docs/TEAMS-GRAPH.md)",
            _ => "",
        };
        Error::Http(format!("Graph HTTP {status} {code}: {}{hint}", redact(msg)))
    }

    fn read_page<T: DeserializeOwned>(&self, url: &Url) -> Result<Page<T>> {
        let mut resp = self.get(url)?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(MAX_JSON_BYTES)
            .read_to_vec()
            .map_err(http_err)?;
        if !(200..300).contains(&status) {
            return Err(Self::json_error(status, &body));
        }
        serde_json::from_slice(&body)
            .map_err(|e| Error::Http(format!("unerwartete Antwort von Graph: {e}")))
    }

    /// Alle Seiten einer Liste. `@odata.nextLink` wird nur beim selben Host befolgt.
    fn list_all<T: DeserializeOwned>(&self, r: &GraphRead) -> Result<Vec<T>> {
        let mut url = self.url_for(r)?;
        let mut out = Vec::new();
        for _ in 0..100 {
            let page: Page<T> = self.read_page(&url)?;
            out.extend(page.value);
            match page.next_link {
                Some(next) => {
                    url = Url::parse(&next)
                        .map_err(|_| Error::Http("ungültiger nextLink von Graph".into()))?;
                }
                None => return Ok(out),
            }
        }
        Err(Error::Http("zu viele Seiten bei Graph".into()))
    }

    /// Teams des angemeldeten Nutzers.
    pub fn joined_teams(&self) -> Result<Vec<Team>> {
        self.list_all(&GraphRead::JoinedTeams)
    }

    /// Kanäle eines Teams (auch die in Teams ausgeblendeten).
    pub fn channels(&self, team: &str) -> Result<Vec<Channel>> {
        self.list_all(&GraphRead::Channels { team: team.into() })
    }

    /// Dateiordner eines Kanals.
    pub fn channel_files_folder(&self, team: &str, channel: &str) -> Result<DriveItem> {
        let url = self.url_for(&GraphRead::FilesFolder {
            team: team.into(),
            channel: channel.into(),
        })?;
        let mut resp = self.get(&url)?;
        let status = resp.status().as_u16();
        let body = resp
            .body_mut()
            .with_config()
            .limit(MAX_JSON_BYTES)
            .read_to_vec()
            .map_err(http_err)?;
        if !(200..300).contains(&status) {
            return Err(Self::json_error(status, &body));
        }
        serde_json::from_slice(&body)
            .map_err(|e| Error::Http(format!("unerwartete Antwort von Graph: {e}")))
    }

    /// Einträge eines Ordners im Team-Laufwerk (`item = "root"` für die Wurzel).
    pub fn children(&self, team: &str, item: &str) -> Result<Vec<DriveItem>> {
        self.list_all(&GraphRead::Children {
            team: team.into(),
            item: item.into(),
        })
    }

    /// Lädt den Inhalt einer Datei nach `dest` (Größenlimit, Hash, temp-Datei).
    ///
    /// Ablauf: `…/content` mit Token, erwartet `302` + `Location`. Diese Adresse
    /// wird **ohne** Token abgerufen; sie muss `https` sein (oder dasselbe Schema
    /// wie die Basis-URL, nur für Mock-Tests).
    pub fn download(
        &self,
        team: &str,
        item: &str,
        dest: &Path,
        max_bytes: u64,
    ) -> Result<Download> {
        let url = self.url_for(&GraphRead::Content {
            team: team.into(),
            item: item.into(),
        })?;
        let first = self.get(&url)?;
        let status = first.status().as_u16();
        let resp = if (300..400).contains(&status) {
            let loc = first
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::DownloadRejected("Weiterleitung ohne Adresse".into()))?;
            let target = Url::parse(loc)
                .map_err(|_| Error::DownloadRejected("Download-Adresse ungültig".into()))?;
            if target.scheme() != "https" && target.scheme() != self.base.scheme() {
                return Err(Error::DownloadRejected(
                    "Download-Adresse ist nicht https".into(),
                ));
            }
            self.pace();
            // Ohne Authorization: die Adresse ist vorab autorisiert.
            self.agent.get(target.as_str()).call().map_err(http_err)?
        } else {
            first
        };
        let status = resp.status().as_u16();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        if !(200..300).contains(&status) {
            return Err(Error::DownloadRejected(format!(
                "Server lieferte keine Datei (HTTP {status})"
            )));
        }
        if resp.body().content_length().is_some_and(|l| l > max_bytes) {
            return Err(Error::TooLarge { limit: max_bytes });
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
            loop {
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| Error::Http(redact(&e.to_string())))?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > max_bytes {
                    return Err(Error::TooLarge { limit: max_bytes });
                }
                hasher.update(&buf[..n]);
                file.write_all(&buf[..n])?;
            }
            file.sync_all()?;
            Ok(Download {
                bytes: total,
                sha256: hasher
                    .finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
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
