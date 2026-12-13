//! Ein Team als [`MaterialSource`]: alle Dateien des Team-Laufwerks
//! (Ordner werden rekursiv durchlaufen und als Abschnitt angezeigt).

use std::path::Path;

use super::{DriveItem, GraphClient};
use crate::error::Result;
use crate::import::{Listing, MaterialSource, RemoteEntry, RemoteFile};
use crate::model::{ItemKind, Source, SourceType};
use crate::moodle::Download;

/// Tiefste Ordnerebene und größte Anzahl Einträge (Schutz vor Endlosschleifen).
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 5000;

pub struct TeamsSource<'a> {
    client: &'a GraphClient,
    team_id: String,
    /// Startordner (Eintrags-ID im Team-Laufwerk), Standard: Wurzel.
    start: String,
}

impl<'a> TeamsSource<'a> {
    pub fn new(client: &'a GraphClient, team_id: &str) -> Self {
        Self {
            client,
            team_id: team_id.to_string(),
            start: "root".to_string(),
        }
    }

    /// Nur ein Ordner des Team-Laufwerks, z.B. der Dateiordner eines Kanals
    /// ([`GraphClient::channel_files_folder`]).
    pub fn with_folder(client: &'a GraphClient, team_id: &str, folder_id: &str) -> Self {
        Self {
            start: folder_id.to_string(),
            ..Self::new(client, team_id)
        }
    }
}

/// Eine Quelle für alle Teams (die Team-ID steht im Item, nicht in der Quelle).
pub fn teams_source(client: &GraphClient) -> Source {
    Source {
        id: "src_teams_graph".to_string(),
        source_type: SourceType::Teams,
        base_url: Some(client.base_url().to_string()),
        name: "Microsoft Teams".to_string(),
    }
}

/// `2026-12-13T15:35:10Z` → Unix-Sekunden (UTC). Andere Formen → `None`.
pub(crate) fn parse_utc(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (h, mi, se) = (n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Tage seit 1970-01-01 (Algorithmus „days from civil“, H. Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + se)
}

impl TeamsSource<'_> {
    /// Fehler beim Abruf werden an den Aufrufer gegeben; nur für Unterordner
    /// wird daraus ein Hinweis im Bericht.
    fn walk(&self, item: &str, path: &str, depth: usize, listing: &mut Listing) -> Result<()> {
        let children: Vec<DriveItem> = self.client.children(&self.team_id, item)?;
        for c in children {
            if listing.entries.len() >= MAX_ENTRIES {
                listing
                    .ignored
                    .push(format!("mehr als {MAX_ENTRIES} Einträge, Rest ausgelassen"));
                return Ok(());
            }
            let full = if path.is_empty() {
                c.name.clone()
            } else {
                format!("{path}/{}", c.name)
            };
            if c.folder.is_some() {
                if depth >= MAX_DEPTH {
                    listing.ignored.push(format!("Ordner {full} (zu tief)"));
                } else if let Err(e) = self.walk(&c.id, &full, depth + 1, listing) {
                    listing
                        .ignored
                        .push(format!("Ordner {full} nicht abrufbar: {e}"));
                }
            } else if let Some(f) = &c.file {
                listing.entries.push(RemoteEntry::File(RemoteFile {
                    remote_id: format!("{}:{}", self.team_id, c.id),
                    filename: c.name.clone(),
                    kind: ItemKind::File,
                    section: if path.is_empty() {
                        None
                    } else {
                        Some(path.to_string())
                    },
                    size: c.size,
                    modified: c.last_modified_date_time.as_deref().and_then(parse_utc),
                    mime: f.mime_type.clone(),
                    url: c.web_url.clone().unwrap_or_default(),
                }));
            } else {
                listing
                    .ignored
                    .push(format!("{full} (weder Datei noch Ordner)"));
            }
        }
        Ok(())
    }
}

impl MaterialSource for TeamsSource<'_> {
    fn source(&self) -> Source {
        teams_source(self.client)
    }

    fn list(&self) -> Result<Listing> {
        let mut listing = Listing::default();
        // Fehler in der Wurzel (z.B. 403) stoppen den Import, statt still als
        // „nichts gefunden“ zu enden.
        self.walk(&self.start, "", 0, &mut listing)?;
        Ok(listing)
    }

    fn fetch(&self, file: &RemoteFile, dest: &Path, max_bytes: u64) -> Result<Download> {
        let item = file
            .remote_id
            .split_once(':')
            .map(|(_, i)| i)
            .unwrap_or(&file.remote_id);
        self.client.download(&self.team_id, item, dest, max_bytes)
    }
}
