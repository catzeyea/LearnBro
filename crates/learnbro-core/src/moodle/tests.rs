//! Tests gegen einen lokalen Mock-Server (mockito).
//! Alle Antworten sind SYNTHETISCH, nach der Moodle-Doku nachgebaut.

use std::time::Duration;

use mockito::{Matcher, Server};

use super::*;

const TOKEN: &str = "SYNTH-token-0123456789abcdef";

fn opts() -> ClientOptions {
    ClientOptions {
        request_delay: Duration::ZERO,
        timeout: Duration::from_secs(5),
        use_env_proxy: false,
    }
}

fn client(server: &Server) -> MoodleClient {
    let base = parse_base_url(&server.url()).unwrap();
    MoodleClient::new(base, Secret::new(TOKEN.into()), opts())
}

fn rest_mock(server: &mut Server, function: &str, body: &str) -> mockito::Mock {
    server
        .mock("POST", "/webservice/rest/server.php")
        .match_body(Matcher::AllOf(vec![
            Matcher::UrlEncoded("wstoken".into(), TOKEN.into()),
            Matcher::UrlEncoded("wsfunction".into(), function.into()),
            Matcher::UrlEncoded("moodlewsrestformat".into(), "json".into()),
        ]))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(body)
        .create()
}

fn tmpdir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(crate::ids::new_id("lbdl"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ---------- Basis-URL ----------

#[test]
fn base_url_is_normalized() {
    let u = parse_base_url("https://moodle.example.org").unwrap();
    assert_eq!(u.as_str(), "https://moodle.example.org/");
    let u = parse_base_url("https://x.example/moodle?foo=1#a").unwrap();
    assert_eq!(u.as_str(), "https://x.example/moodle/");
    assert!(parse_base_url("ftp://x.example").is_err());
    assert!(parse_base_url("kein url").is_err());
}

#[test]
fn function_names_and_params() {
    let f = MoodleFunction::Assignments {
        courseids: vec![5, 7],
    };
    assert_eq!(f.name(), "mod_assign_get_assignments");
    assert_eq!(
        f.params(),
        vec![
            ("courseids[0]".to_string(), "5".to_string()),
            ("courseids[1]".into(), "7".into())
        ]
    );
}

// ---------- Login ----------

#[test]
fn login_success() {
    let mut server = Server::new();
    let m = server
        .mock("POST", "/login/token.php")
        .match_body(Matcher::AllOf(vec![
            Matcher::UrlEncoded("username".into(), "alek".into()),
            Matcher::UrlEncoded("password".into(), "pw".into()),
            Matcher::UrlEncoded("service".into(), "moodle_mobile_app".into()),
        ]))
        .match_header("user-agent", Matcher::Regex("^LearnBro/".into()))
        .with_body(r#"{"token":"SYNTH-abc","privatetoken":null}"#)
        .create();
    let base = parse_base_url(&server.url()).unwrap();
    let t = login_token(&base, "alek", &Secret::new("pw".into()), &opts()).unwrap();
    assert_eq!(t.expose(), "SYNTH-abc");
    m.assert();
}

#[test]
fn login_invalid_is_reported_with_http_200() {
    let mut server = Server::new();
    server
        .mock("POST", "/login/token.php")
        .with_status(200)
        .with_body(r#"{"error":"Ungültige Anmeldedaten, bitte versuchen Sie es erneut!","errorcode":"invalidlogin","stacktrace":null,"debuginfo":null,"reproductionlink":null}"#)
        .create();
    let base = parse_base_url(&server.url()).unwrap();
    let err = login_token(&base, "alek", &Secret::new("falsch".into()), &opts()).unwrap_err();
    match err {
        Error::Moodle { errorcode, .. } => assert_eq!(errorcode, "invalidlogin"),
        other => panic!("falscher Fehler: {other:?}"),
    }
}

#[test]
fn login_without_token_field_fails() {
    let mut server = Server::new();
    server
        .mock("POST", "/login/token.php")
        .with_body("{}")
        .create();
    let base = parse_base_url(&server.url()).unwrap();
    assert!(login_token(&base, "a", &Secret::new("b".into()), &opts()).is_err());
}

#[test]
fn login_error_does_not_leak_password() {
    // Server nicht erreichbar → Fehlertext darf das Passwort nicht enthalten
    let base = parse_base_url("http://127.0.0.1:9").unwrap();
    let err = login_token(&base, "alek", &Secret::new("GEHEIMES-PW".into()), &opts()).unwrap_err();
    assert!(!format!("{err} {err:?}").contains("GEHEIMES-PW"));
}

// ---------- Abfragen ----------

#[test]
fn site_info_and_courses() {
    let mut server = Server::new();
    rest_mock(
        &mut server,
        "core_webservice_get_site_info",
        r#"{"sitename":"Synth Moodle","username":"alek","userid":42,"release":"4.1","functions":[{"name":"core_course_get_contents","version":"1"}],"extra":"ignoriert"}"#,
    );
    let m = server
        .mock("POST", "/webservice/rest/server.php")
        .match_body(Matcher::AllOf(vec![
            Matcher::UrlEncoded("wsfunction".into(), "core_enrol_get_users_courses".into()),
            Matcher::UrlEncoded("userid".into(), "42".into()),
        ]))
        .with_body(r#"[{"id":7,"shortname":"LF7","fullname":"Lernfeld 7"}]"#)
        .create();
    let c = client(&server);
    let info = c.site_info().unwrap();
    assert_eq!(info.userid, 42);
    assert_eq!(info.functions.len(), 1);
    let courses = c.users_courses(info.userid).unwrap();
    assert_eq!(courses[0].shortname.as_deref(), Some("LF7"));
    m.assert();
}

#[test]
fn course_contents_tolerates_missing_fields() {
    let mut server = Server::new();
    rest_mock(
        &mut server,
        "core_course_get_contents",
        r#"[{"id":1,"name":"Abschnitt","modules":[
            {"id":10,"name":"LA1.pdf","modname":"resource","contents":[
                {"type":"file","filename":"LA1.pdf","filesize":1234,"fileurl":"http://x/webservice/pluginfile.php/1/LA1.pdf?forcedownload=1","timemodified":1700000000,"mimetype":"application/pdf"}]},
            {"id":11,"modname":"label","description":"<p>Hinweis</p>"},
            {"id":12,"name":"Abgabe","modname":"assign"}
        ]},{"id":2}]"#,
    );
    let sections = client(&server).course_contents(7).unwrap();
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].modules[0].contents[0].filesize, Some(1234));
    assert_eq!(
        sections[0].modules[1].description.as_deref(),
        Some("<p>Hinweis</p>")
    );
    assert!(sections[1].modules.is_empty());
}

#[test]
fn assignments_with_intro() {
    let mut server = Server::new();
    rest_mock(
        &mut server,
        "mod_assign_get_assignments",
        r#"{"courses":[{"id":7,"assignments":[{"id":3,"cmid":12,"name":"Abgabe","intro":"<p>Beschreibe OPC UA.</p>"}]}],"warnings":[]}"#,
    );
    let a = client(&server).assignments(&[7]).unwrap();
    assert_eq!(a.courses[0].assignments[0].cmid, Some(12));
}

#[test]
fn rest_exception_is_reported() {
    let mut server = Server::new();
    rest_mock(
        &mut server,
        "core_webservice_get_site_info",
        r#"{"exception":"moodle_exception","errorcode":"invalidtoken","message":"Ungültiges Token - Token wurde nicht gefunden"}"#,
    );
    match client(&server).site_info().unwrap_err() {
        Error::Moodle { errorcode, .. } => assert_eq!(errorcode, "invalidtoken"),
        other => panic!("falscher Fehler: {other:?}"),
    }
}

#[test]
fn http_error_status_is_reported() {
    let mut server = Server::new();
    server
        .mock("POST", "/webservice/rest/server.php")
        .with_status(503)
        .with_body("down")
        .create();
    assert!(matches!(client(&server).site_info(), Err(Error::Http(_))));
}

// ---------- Downloads ----------

#[test]
fn download_appends_token_and_hashes() {
    let mut server = Server::new();
    let m = server
        .mock("GET", "/webservice/pluginfile.php/1/LA1.pdf")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("forcedownload".into(), "1".into()),
            Matcher::UrlEncoded("token".into(), TOKEN.into()),
        ]))
        .with_header("content-type", "application/pdf")
        .with_body("%PDF-1.4 synthetisch")
        .create();
    let c = client(&server);
    let dir = tmpdir();
    let dest = dir.join("a.pdf");
    let url = format!(
        "{}/webservice/pluginfile.php/1/LA1.pdf?forcedownload=1",
        server.url()
    );
    let d = c.download_file(&url, &dest, 1024).unwrap();
    m.assert();
    assert_eq!(d.bytes, 20);
    assert_eq!(std::fs::read(&dest).unwrap(), b"%PDF-1.4 synthetisch");
    assert_eq!(d.sha256.len(), 64);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_to_foreign_host_is_rejected_without_request() {
    let server = Server::new(); // keine Mocks → jede Anfrage wäre 501
    let c = client(&server);
    let dir = tmpdir();
    for url in [
        "https://evil.example/pluginfile.php/1/a.pdf",
        // gleicher Host, anderer Port
        "http://127.0.0.1:1/pluginfile.php/1/a.pdf",
    ] {
        let err = c.download_file(url, &dir.join("x"), 1024).unwrap_err();
        assert!(matches!(err, Error::DownloadRejected(_)), "{url}: {err:?}");
        assert!(!err.to_string().contains(TOKEN));
    }
    assert!(!dir.join("x").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_size_limit_by_content_length() {
    let mut server = Server::new();
    server
        .mock("GET", "/f.pdf")
        .match_query(Matcher::Any)
        .with_body(vec![b'x'; 5000])
        .create();
    let c = client(&server);
    let dir = tmpdir();
    let err = c
        .download_file(&format!("{}/f.pdf", server.url()), &dir.join("f.pdf"), 1000)
        .unwrap_err();
    assert!(matches!(err, Error::TooLarge { limit: 1000 }));
    assert!(!dir.join("f.pdf").exists());
    assert!(!dir.join("f.part").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_json_error_instead_of_file() {
    let mut server = Server::new();
    server
        .mock("GET", "/f.pdf")
        .match_query(Matcher::Any)
        .with_header("content-type", "application/json")
        .with_body(r#"{"error":"Ungültiges Token","errorcode":"invalidtoken"}"#)
        .create();
    let c = client(&server);
    let dir = tmpdir();
    let err = c
        .download_file(&format!("{}/f.pdf", server.url()), &dir.join("f.pdf"), 1000)
        .unwrap_err();
    assert!(matches!(err, Error::Moodle { .. }), "{err:?}");
    assert!(!dir.join("f.pdf").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_json_error_with_wrong_content_type() {
    let mut server = Server::new();
    server
        .mock("GET", "/f.pdf")
        .match_query(Matcher::Any)
        .with_header("content-type", "application/octet-stream")
        .with_body(r#"  {"error":"nope","errorcode":"accessexception"}"#)
        .create();
    let c = client(&server);
    let dir = tmpdir();
    let err = c
        .download_file(&format!("{}/f.pdf", server.url()), &dir.join("f.pdf"), 1000)
        .unwrap_err();
    assert!(matches!(err, Error::Moodle { .. }), "{err:?}");
    assert!(!dir.join("f.pdf").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn download_http_error_is_not_saved() {
    let mut server = Server::new();
    server
        .mock("GET", "/f.pdf")
        .match_query(Matcher::Any)
        .with_status(404)
        .with_body("nicht da")
        .create();
    let c = client(&server);
    let dir = tmpdir();
    assert!(c
        .download_file(&format!("{}/f.pdf", server.url()), &dir.join("f.pdf"), 1000)
        .is_err());
    assert!(!dir.join("f.pdf").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn redirects_are_not_followed() {
    let mut server = Server::new();
    server
        .mock("GET", "/f.pdf")
        .match_query(Matcher::Any)
        .with_status(302)
        .with_header("location", "https://evil.example/steal")
        .create();
    let c = client(&server);
    let dir = tmpdir();
    let err = c
        .download_file(&format!("{}/f.pdf", server.url()), &dir.join("f.pdf"), 1000)
        .unwrap_err();
    assert!(!err.to_string().contains(TOKEN));
    assert!(!dir.join("f.pdf").exists());
    std::fs::remove_dir_all(dir).unwrap();
}
