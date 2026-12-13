//! `learnbro teams …` (Microsoft Teams über Microsoft Graph, nur lesend)
//!
//! Anmeldung: noch ohne eigene App-Registrierung. Der Zugriffstoken kommt aus
//! der Umgebungsvariable `LEARNBRO_GRAPH_TOKEN` (z.B. aus dem Graph Explorer,
//! https://developer.microsoft.com/graph/graph-explorer, Reiter „Access token“;
//! gilt etwa eine Stunde). Er wird nirgends gespeichert.

use anyhow::{bail, Result};
use clap::Subcommand;
use learnbro_core::teams::GraphClient;
use learnbro_core::Secret;

const TOKEN_ENV: &str = "LEARNBRO_GRAPH_TOKEN";

#[derive(Subcommand)]
pub enum TeamsCommand {
    /// Zeigt deine Teams (Name und ID)
    ///
    /// Token setzen (fish): set -x LEARNBRO_GRAPH_TOKEN '<access token>'
    /// Nötige Zustimmung: Team.ReadBasic.All; für Dateien Files.Read.All.
    List,
    /// Zeigt die Kanäle eines Teams (auch ausgeblendete); Kanäle sind meist die Fächer
    Channels {
        /// Team-ID (siehe `learnbro teams list`)
        team_id: String,
    },
}

pub fn connect() -> Result<GraphClient> {
    let token = std::env::var(TOKEN_ENV).unwrap_or_default();
    if token.trim().is_empty() {
        bail!(
            "Kein Token. In fish setzen: set -x {TOKEN_ENV} '<access token aus dem Graph Explorer>'"
        );
    }
    Ok(GraphClient::microsoft(Secret::new(
        token.trim().to_string(),
    )))
}

pub fn run(cmd: TeamsCommand) -> Result<()> {
    match cmd {
        TeamsCommand::List => {
            let client = connect()?;
            let teams = client.joined_teams()?;
            if teams.is_empty() {
                println!("Keine Teams gefunden.");
            }
            for t in teams {
                let archived = if t.is_archived == Some(true) {
                    "  (archiviert)"
                } else {
                    ""
                };
                println!("{}  {}{archived}", t.id, t.display_name);
            }
            println!("\nImport: learnbro import teams <ID> --subject <Fach>");
        }
        TeamsCommand::Channels { team_id } => {
            let client = connect()?;
            let channels = client.channels(&team_id)?;
            if channels.is_empty() {
                println!("Keine Kanäle gefunden.");
            }
            for c in channels {
                let kind = match c.membership_type.as_deref() {
                    Some("standard") | None => String::new(),
                    Some(k) => format!("  ({k})"),
                };
                println!("{}{kind}", c.display_name);
            }
            println!(
                "\nImport eines Kanals: learnbro import teams {team_id} --channel \"<Name>\" --subject <Fach>"
            );
        }
    }
    Ok(())
}
