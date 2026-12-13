//! Tests gegen einen lokalen Mock-Server (mockito).
//! Alle Antworten sind SYNTHETISCH, nach der Graph-Doku nachgebaut.

use std::time::Duration;

use mockito::{Matcher, Server};

use super::source::{parse_utc, teams_source};
use super::*;
use crate::import::{self, ImportOptions, MaterialSource};
use crate::Db;

const TOKEN: &str = "SYNTH-graph-token-0123456789";
const TEAM: &str = "11111111-2222-3333-4444-555555555555";

fn opts() -> ClientOptions {
    ClientOptions {
        request_delay: Duration::ZERO,
        timeout: Duration::from_secs(5),
        use_env_proxy: false,
    }
}

fn client(server: &Server) -> GraphClient {
    let base = Url::parse(&format!("{}/v1.0/", server.url())).unwrap();
    GraphClient::new(base, Secret::new(TOKEN.into()), opts())
}

fn auth() -> Matcher {
    Matcher::Exact(format!("Bearer {TOKEN}"))
}

fn children_path(item: &str) -> String {
    format!("/v1.0/groups/{TEAM}/drive/items/{item}/children")
}

#[test]
fn joined_teams_lists_and_sends_bearer() {
    let mut server = Server::new();
    let m = server
        .mock("GET", "/v1.0/me/joinedTeams")
        .match_header("authorization", auth())
        .with_body(
            r#"{"value":[{"id":"t1","displayName":"BS IT SYNTH","description":null,
            "isArchived":false,"tenantId":"x"}]}"#,
        )
        .create();
    let teams = client(&server).joined_teams().unwrap();
    m.assert();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].display_name, "BS IT SYNTH");
}

#[test]
fn forbidden_gives_hint_and_no_token_in_error() {
    let mut server = Server::new();
    server
        .mock("GET", "/v1.0/me/joinedTeams")
        .with_status(403)
        .with_body(r#"{"error":{"code":"Forbidden","message":"Insufficient privileges"}}"#)
        .create();
    let e = client(&server).joined_teams().unwrap_err().to_string();
    assert!(e.contains("403") && e.contains("Forbidden"), "{e}");
    assert!(e.contains("Berechtigung"), "{e}");
    assert!(!e.contains(TOKEN));
}

#[test]
fn paging_follows_next_link_on_same_host() {
    let mut server = Server::new();
    let next = format!("{}/v1.0/me/joinedTeams?page=2", server.url());
    server
        .mock("GET", "/v1.0/me/joinedTeams")
        .with_body(format!(
            r#"{{"value":[{{"id":"a","displayName":"A"}}],"@odata.nextLink":"{next}"}}"#
        ))
        .create();
    server
        .mock("GET", "/v1.0/me/joinedTeams?page=2")
        .with_body(r#"{"value":[{"id":"b","displayName":"B"}]}"#)
        .create();
    let teams = client(&server).joined_teams().unwrap();
    assert_eq!(teams.len(), 2);
}

#[test]
fn next_link_to_foreign_host_is_rejected_without_token() {
    let mut server = Server::new();
    server
        .mock("GET", "/v1.0/me/joinedTeams")
        .with_body(r#"{"value":[],"@odata.nextLink":"http://evil.invalid/steal"}"#)
        .create();
    let e = client(&server).joined_teams().unwrap_err();
    assert!(matches!(e, Error::DownloadRejected(_)), "{e}");
}

#[test]
fn invalid_ids_are_rejected() {
    let server = Server::new();
    let c = client(&server);
    assert!(c.children("../x", "root").is_err());
    assert!(c.children(TEAM, "a/b").is_err());
    assert!(c.children("", "root").is_err());
}

fn tree(server: &mut Server) {
    server
        .mock("GET", children_path("root").as_str())
        .match_header("authorization", auth())
        .with_body(
            r#"{"value":[
            {"id":"F1","name":"Skript.pdf","size":10,"file":{"mimeType":"application/pdf"},
             "lastModifiedDateTime":"2026-12-01T10:00:00Z","webUrl":"https://x.invalid/Skript.pdf"},
            {"id":"D1","name":"Woche 1","folder":{"childCount":2}},
            {"id":"N1","name":"Notizbuch","package":{"type":"oneNote"}}
            ]}"#,
        )
        .create();
    server
        .mock("GET", children_path("D1").as_str())
        .with_body(
            r#"{"value":[{"id":"F2","name":"Aufgaben.docx","size":5,"file":{"mimeType":"x"}}]}"#,
        )
        .create();
}

#[test]
fn list_walks_folders_and_marks_sections() {
    let mut server = Server::new();
    tree(&mut server);
    let c = client(&server);
    let l = TeamsSource::new(&c, TEAM).list().unwrap();
    let files: Vec<_> = l
        .entries
        .iter()
        .map(|e| match e {
            crate::import::RemoteEntry::File(f) => {
                (f.filename.clone(), f.section.clone(), f.modified)
            }
            _ => panic!("nur Dateien erwartet"),
        })
        .collect();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].0, "Skript.pdf");
    assert_eq!(files[0].1, None);
    assert_eq!(files[0].2, Some(1_796_119_200));
    assert_eq!(
        files[1],
        ("Aufgaben.docx".into(), Some("Woche 1".into()), None)
    );
    assert_eq!(l.ignored.len(), 1, "{:?}", l.ignored);
    assert!(l.ignored[0].contains("Notizbuch"));
}

#[test]
fn root_error_stops_listing() {
    let mut server = Server::new();
    server
        .mock("GET", children_path("root").as_str())
        .with_status(403)
        .with_body(r#"{"error":{"code":"accessDenied","message":"no"}}"#)
        .create();
    let c = client(&server);
    assert!(TeamsSource::new(&c, TEAM).list().is_err());
}

#[test]
fn download_follows_redirect_without_token() {
    let mut server = Server::new();
    let content_path = format!("/v1.0/groups/{TEAM}/drive/items/F1/content");
    server
        .mock("GET", content_path.as_str())
        .match_header("authorization", auth())
        .with_status(302)
        .with_header("location", &format!("{}/blob/abc", server.url()))
        .create();
    // Die vorab autorisierte Adresse darf KEINEN Authorization-Header bekommen.
    let blob = server
        .mock("GET", "/blob/abc")
        .match_header("authorization", Matcher::Missing)
        .with_body("SYNTH-inhalt")
        .create();
    let dir = std::env::temp_dir().join(crate::ids::new_id("teamsdl"));
    let dest = dir.join("f.bin");
    let d = client(&server).download(TEAM, "F1", &dest, 1024).unwrap();
    blob.assert();
    assert_eq!(d.bytes, 12);
    assert_eq!(std::fs::read(&dest).unwrap(), b"SYNTH-inhalt");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_respects_size_limit() {
    let mut server = Server::new();
    let content_path = format!("/v1.0/groups/{TEAM}/drive/items/F1/content");
    server
        .mock("GET", content_path.as_str())
        .with_status(302)
        .with_header("location", &format!("{}/blob/big", server.url()))
        .create();
    server
        .mock("GET", "/blob/big")
        .with_body(vec![b'x'; 2000])
        .create();
    let dir = std::env::temp_dir().join(crate::ids::new_id("teamsdl"));
    let dest = dir.join("f.bin");
    let e = client(&server)
        .download(TEAM, "F1", &dest, 100)
        .unwrap_err();
    assert!(matches!(e, Error::TooLarge { .. }), "{e}");
    assert!(!dest.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn import_end_to_end_stores_text_with_source() {
    let mut server = Server::new();
    server
        .mock("GET", children_path("root").as_str())
        .with_body(
            r#"{"value":[{"id":"T1","name":"notiz.txt","size":30,"file":{"mimeType":"text/plain"},
            "lastModifiedDateTime":"2026-12-01T10:00:00Z"}]}"#,
        )
        .create();
    let content_path = format!("/v1.0/groups/{TEAM}/drive/items/T1/content");
    server
        .mock("GET", content_path.as_str())
        .with_status(302)
        .with_header("location", &format!("{}/blob/t1", server.url()))
        .create();
    server
        .mock("GET", "/blob/t1")
        .with_body("SYNTH Subnetting teilt ein Netz in Teilnetze.")
        .create();

    let dir = std::env::temp_dir().join(crate::ids::new_id("teamsimp"));
    let mut db = Db::open(&dir.join("db.sqlite")).unwrap();
    let subject = db.create_subject("SYNTH-Netze").unwrap();
    let c = client(&server);
    let src = TeamsSource::new(&c, TEAM);
    assert_eq!(src.source().id, teams_source(&c).id);
    let report = import::import(
        &mut db,
        &src,
        &subject,
        &dir.join("files"),
        &ImportOptions::default(),
    )
    .unwrap();
    assert_eq!(report.entries.len(), 1);
    assert_eq!(report.entries[0].outcome, import::Outcome::New);
    assert!(report.entries[0].chunks >= 1);
    assert_eq!(db.list_items(&subject.id).unwrap().len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parse_utc_known_values() {
    assert_eq!(parse_utc("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(parse_utc("2000-03-01T00:00:00Z"), Some(951_868_800));
    assert_eq!(parse_utc("2026-12-01T10:00:00Z"), Some(1_796_119_200));
    assert_eq!(parse_utc("2026-12-01T10:00:00.123Z"), Some(1_796_119_200));
    assert_eq!(parse_utc("kaputt"), None);
}

const CHANNEL: &str = "19:abcDEF123@thread.tacv2";

#[test]
fn channels_and_files_folder() {
    let mut server = Server::new();
    server
        .mock("GET", format!("/v1.0/teams/{TEAM}/channels").as_str())
        .match_header("authorization", auth())
        .with_body(format!(
            r#"{{"value":[{{"id":"{CHANNEL}","displayName":"Deutsch - Kommunikation","membershipType":"standard"}},
            {{"id":"19:zzz@thread.tacv2","displayName":"Lernfeld 1"}}]}}"#
        ))
        .create();
    server
        .mock(
            "GET",
            format!("/v1.0/teams/{TEAM}/channels/{CHANNEL}/filesFolder").as_str(),
        )
        .with_body(r#"{"id":"FOLDER1","name":"Deutsch - Kommunikation"}"#)
        .create();
    let c = client(&server);
    let chans = c.channels(TEAM).unwrap();
    assert_eq!(chans.len(), 2);
    let ch = resolve_channel(&chans, "deutsch - kommunikation").unwrap();
    assert_eq!(ch.id, CHANNEL);
    assert_eq!(c.channel_files_folder(TEAM, &ch.id).unwrap().id, "FOLDER1");
}

#[test]
fn resolve_channel_exact_partial_and_ambiguous() {
    let mk = |n: &str| Channel {
        id: n.into(),
        display_name: n.into(),
        membership_type: None,
    };
    let chans = vec![
        mk("Lernfeld 1"),
        mk("Lernfeld 2"),
        mk("Deutsch - Kommunikation"),
    ];
    assert_eq!(
        resolve_channel(&chans, "Lernfeld 2").unwrap().id,
        "Lernfeld 2"
    );
    assert_eq!(
        resolve_channel(&chans, "deutsch").unwrap().id,
        "Deutsch - Kommunikation"
    );
    assert!(resolve_channel(&chans, "Lernfeld").is_err());
    let e = resolve_channel(&chans, "Mathe").unwrap_err().to_string();
    assert!(e.contains("Lernfeld 1") && e.contains("Deutsch"), "{e}");
    assert!(resolve_channel(&chans, "").is_err());
}

#[test]
fn bad_channel_id_rejected() {
    let server = Server::new();
    assert!(client(&server).channel_files_folder(TEAM, "../x").is_err());
}

#[test]
fn channel_import_starts_in_channel_folder_with_subfolders() {
    let mut server = Server::new();
    server
        .mock("GET", children_path("FOLDER1").as_str())
        .with_body(
            r#"{"value":[{"id":"S1","name":"Kommunikationsmodelle","folder":{"childCount":1}}]}"#,
        )
        .create();
    server
        .mock("GET", children_path("S1").as_str())
        .with_body(r#"{"value":[{"id":"P1","name":"Guide.pdf","size":3,"file":{"mimeType":"application/pdf"}}]}"#)
        .create();
    let c = client(&server);
    let l = TeamsSource::with_folder(&c, TEAM, "FOLDER1")
        .list()
        .unwrap();
    assert_eq!(l.entries.len(), 1);
    match &l.entries[0] {
        crate::import::RemoteEntry::File(f) => {
            assert_eq!(f.section.as_deref(), Some("Kommunikationsmodelle"));
        }
        _ => panic!(),
    }
}
