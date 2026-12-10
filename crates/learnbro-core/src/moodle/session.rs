//! Moodle-Anmeldung und Kursimport für die Oberfläche (#85).
//!
//! Das Passwort wird nur für die Anmeldung gebraucht, nie gespeichert und
//! nie in Fehlermeldungen gezeigt. Gespeichert wird allein der Token, im
//! Schlüsselbund (über [`TokenStore`]). Es werden nur lesende Funktionen
//! aus der Whitelist ([`super::MoodleFunction`]) benutzt.

use std::path::Path;

use super::config::MoodleConfig;
use super::token_store::{moodle_key, TokenStore};
use super::{login_token, parse_base_url, ClientOptions, MoodleClient};
use crate::db::Db;
use crate::error::{Error, Result};
use crate::import::{self, moodle::moodle_source, ImportOptions, ImportReport, MoodleSource};
use crate::paths;
use crate::secret::Secret;

/// Vorschlag für die Moodle-Adresse beim ersten Anmelden.
pub const DEFAULT_BASE_URL: &str = "https://moodle.bildung.koblenz.de";

/// Zustand der Anmeldung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoodleStatus {
    pub logged_in: bool,
    /// Zuletzt benutzte Adresse (oder Vorschlag).
    pub base_url: String,
    pub username: String,
}

/// Ein Kurs der angemeldeten Person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseInfo {
    pub id: i64,
    /// Kurzname, sonst Name; als Vorschlag für das Fach.
    pub name: String,
    pub fullname: String,
}

/// Ist ein Token gespeichert?
pub fn status(data_dir: &Path, store: &dyn TokenStore) -> Result<MoodleStatus> {
    let Some(cfg) = MoodleConfig::load(data_dir)? else {
        return Ok(MoodleStatus {
            logged_in: false,
            base_url: DEFAULT_BASE_URL.into(),
            username: String::new(),
        });
    };
    let base = parse_base_url(&cfg.base_url)?;
    let logged_in = store
        .get(&moodle_key(
            base.host_str().unwrap_or_default(),
            &cfg.username,
        ))?
        .is_some();
    Ok(MoodleStatus {
        logged_in,
        base_url: cfg.base_url,
        username: cfg.username,
    })
}

/// Meldet an, prüft den Token und speichert ihn. Gibt den Namen der Moodle-Seite zurück.
pub fn login(
    data_dir: &Path,
    store: &dyn TokenStore,
    base_url: &str,
    username: &str,
    password: Secret<String>,
    opts: &ClientOptions,
) -> Result<String> {
    let username = username.trim();
    if username.is_empty() || password.expose().is_empty() {
        return Err(Error::InvalidInput(
            "Bitte Benutzername und Passwort eingeben.".into(),
        ));
    }
    let base = parse_base_url(base_url)?;
    let token = login_token(&base, username, &password, opts)?;
    drop(password);
    let client = MoodleClient::new(base.clone(), token, opts.clone());
    let info = client.site_info()?;
    store.set(
        &moodle_key(base.host_str().unwrap_or_default(), username),
        client.token(),
    )?;
    MoodleConfig {
        base_url: base.to_string(),
        username: username.to_string(),
    }
    .save(data_dir)?;
    Ok(info.sitename)
}

/// Entfernt den gespeicherten Token.
pub fn logout(data_dir: &Path, store: &dyn TokenStore) -> Result<()> {
    if let Some(cfg) = MoodleConfig::load(data_dir)? {
        let base = parse_base_url(&cfg.base_url)?;
        store.delete(&moodle_key(
            base.host_str().unwrap_or_default(),
            &cfg.username,
        ))?;
    }
    Ok(())
}

fn connect(data_dir: &Path, store: &dyn TokenStore, opts: &ClientOptions) -> Result<MoodleClient> {
    let cfg = MoodleConfig::load(data_dir)?
        .ok_or_else(|| Error::InvalidInput("Du bist noch nicht bei Moodle angemeldet.".into()))?;
    let base = parse_base_url(&cfg.base_url)?;
    let token = store
        .get(&moodle_key(
            base.host_str().unwrap_or_default(),
            &cfg.username,
        ))?
        .ok_or_else(|| {
            Error::InvalidInput("Kein Zugang gespeichert, bitte neu anmelden.".into())
        })?;
    Ok(MoodleClient::new(base, token, opts.clone()))
}

/// Deine Kurse.
pub fn courses(
    data_dir: &Path,
    store: &dyn TokenStore,
    opts: &ClientOptions,
) -> Result<Vec<CourseInfo>> {
    let client = connect(data_dir, store, opts)?;
    let info = client.site_info()?;
    Ok(client
        .users_courses(info.userid)?
        .into_iter()
        .map(|c| {
            let full = c.fullname.clone().unwrap_or_default();
            CourseInfo {
                id: c.id,
                name: c.shortname.or(c.fullname).unwrap_or_default(),
                fullname: full,
            }
        })
        .collect())
}

/// Importiert einen Kurs in ein Fach (wird angelegt, falls neu).
pub fn import_course(
    data_dir: &Path,
    store: &dyn TokenStore,
    opts: &ClientOptions,
    course_id: i64,
    subject_name: &str,
) -> Result<ImportReport> {
    let name = subject_name.trim();
    if name.is_empty() {
        return Err(Error::InvalidInput("Bitte ein Fach angeben.".into()));
    }
    let client = connect(data_dir, store, opts)?;
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let subject = match db.subject_by_name(name)? {
        Some(s) => s,
        None => db.create_subject(name)?,
    };
    let source = moodle_source(&client);
    db.upsert_source(&source)?;
    db.add_subject_ref(&subject.id, &source.id, &course_id.to_string())?;
    let src = MoodleSource::new(&client, course_id);
    import::import(
        &mut db,
        &src,
        &subject,
        &paths::files_dir(data_dir),
        &ImportOptions::default(),
    )
}

/// Was es in den Moodle-Kursen eines Fachs Neues gibt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncSummary {
    /// Titel neuer Einträge.
    pub new: Vec<String>,
    /// Titel geänderter Einträge.
    pub changed: Vec<String>,
    /// Das Fach ist mit keinem Moodle-Kurs verknüpft.
    pub no_course: bool,
}

/// Moodle-Kurse eines Fachs (IDs aus den Verknüpfungen).
fn course_ids(db: &Db, subject_id: &str) -> Result<Vec<i64>> {
    Ok(db
        .subject_refs(subject_id)?
        .into_iter()
        .filter(|(src, _)| src.starts_with("src_moodle_"))
        .filter_map(|(_, r)| r.parse().ok())
        .collect())
}

/// Prüft, ob es in den Kursen des Fachs Neues gibt. Lädt nichts herunter, ändert nichts.
pub fn check_subject_updates(
    data_dir: &Path,
    store: &dyn TokenStore,
    opts: &ClientOptions,
    subject_id: &str,
) -> Result<SyncSummary> {
    let db = Db::open(&paths::db_path(data_dir))?;
    let subject = db
        .list_subjects()?
        .into_iter()
        .find(|s| s.id == subject_id)
        .ok_or_else(|| Error::NotFound("Fach".into()))?;
    let ids = course_ids(&db, subject_id)?;
    if ids.is_empty() {
        return Ok(SyncSummary {
            new: Vec::new(),
            changed: Vec::new(),
            no_course: true,
        });
    }
    let client = connect(data_dir, store, opts)?;
    let mut out = SyncSummary {
        new: Vec::new(),
        changed: Vec::new(),
        no_course: false,
    };
    for id in ids {
        let src = MoodleSource::new(&client, id);
        let r = import::sync::check_updates(&db, &src, &subject, &ImportOptions::default())?;
        out.new.extend(r.new.into_iter().map(|c| c.title));
        out.changed.extend(r.changed.into_iter().map(|c| c.title));
    }
    Ok(out)
}

/// Übernimmt Neues und Geändertes aller Kurse des Fachs.
pub fn update_subject(
    data_dir: &Path,
    store: &dyn TokenStore,
    opts: &ClientOptions,
    subject_id: &str,
) -> Result<ImportReport> {
    let db = Db::open(&paths::db_path(data_dir))?;
    let subject = db
        .list_subjects()?
        .into_iter()
        .find(|s| s.id == subject_id)
        .ok_or_else(|| Error::NotFound("Fach".into()))?;
    drop(db);
    let mut all = ImportReport::default();
    for id in course_ids(&Db::open(&paths::db_path(data_dir))?, subject_id)? {
        let r = import_course(data_dir, store, opts, id, &subject.name)?;
        all.entries.extend(r.entries);
        all.ignored.extend(r.ignored);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mockito::Server;

    use super::*;
    use crate::moodle::token_store::MemoryTokenStore;

    /// Alle Antworten SYNTHETISCH.
    fn opts() -> ClientOptions {
        ClientOptions {
            request_delay: Duration::ZERO,
            timeout: Duration::from_secs(5),
            use_env_proxy: false,
        }
    }

    fn temp_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lb_msess_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn login_stores_only_the_token_and_logout_removes_it() {
        let mut server = Server::new();
        let _t = server
            .mock("POST", "/login/token.php")
            .with_body(r#"{"token":"SYNTH-tok"}"#)
            .create();
        let _s = server
            .mock("POST", "/webservice/rest/server.php")
            .with_body(r#"{"sitename":"Testmoodle","username":"alek","userid":7,"functions":[]}"#)
            .create();
        let dir = temp_dir();
        let store = MemoryTokenStore::default();
        assert!(!status(&dir, &store).unwrap().logged_in);

        let site = login(
            &dir,
            &store,
            &server.url(),
            "alek",
            Secret::new("geheim-pw".into()),
            &opts(),
        )
        .unwrap();
        assert_eq!(site, "Testmoodle");
        let st = status(&dir, &store).unwrap();
        assert!(st.logged_in);
        assert_eq!(st.username, "alek");
        let cfg = std::fs::read_to_string(super::super::config::config_path(&dir)).unwrap();
        assert!(!cfg.contains("geheim-pw") && !cfg.contains("SYNTH-tok"));

        logout(&dir, &store).unwrap();
        assert!(!status(&dir, &store).unwrap().logged_in);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn login_rejects_empty_input_and_wrong_password_does_not_leak() {
        let mut server = Server::new();
        let _t = server
            .mock("POST", "/login/token.php")
            .with_body(r#"{"error":"Ungültiger Login","errorcode":"invalidlogin"}"#)
            .create();
        let dir = temp_dir();
        let store = MemoryTokenStore::default();
        let empty = login(
            &dir,
            &store,
            &server.url(),
            " ",
            Secret::new("x".into()),
            &opts(),
        );
        assert!(empty.is_err());
        let e = login(
            &dir,
            &store,
            &server.url(),
            "alek",
            Secret::new("topsecret-pw".into()),
            &opts(),
        )
        .unwrap_err();
        assert!(!e.to_string().contains("topsecret-pw"));
        assert!(!status(&dir, &store).unwrap().logged_in);
        assert!(courses(&dir, &store, &opts()).is_err());
        assert!(import_course(&dir, &store, &opts(), 1, " ").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn subject_without_course_has_nothing_to_sync() {
        let dir = temp_dir();
        let db = Db::open(&paths::db_path(&dir)).unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let store = MemoryTokenStore::default();
        let r = check_subject_updates(&dir, &store, &opts(), &s.id).unwrap();
        assert!(r.no_course && r.new.is_empty());
        assert!(check_subject_updates(&dir, &store, &opts(), "nix").is_err());
        let r = update_subject(&dir, &store, &opts(), &s.id).unwrap();
        assert!(r.entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
