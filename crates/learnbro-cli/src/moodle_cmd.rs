//! `learnbro moodle …`

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::Subcommand;
use learnbro_core::moodle::config::MoodleConfig;
use learnbro_core::moodle::token_store::{moodle_key, KeyringStore, TokenStore};
use learnbro_core::moodle::{self, ClientOptions, MoodleClient, MoodleFunction};
use learnbro_core::redact::redact;
use learnbro_core::Secret;

/// Vorschlag beim ersten Login.
const DEFAULT_BASE_URL: &str = "https://moodle.bildung.koblenz.de";

#[derive(Subcommand)]
pub enum MoodleCommand {
    /// Anmelden: fragt URL, Benutzername und Passwort, speichert nur den Token im Schlüsselbund
    Login,
    /// Abmelden: entfernt den Token aus dem Schlüsselbund
    Logout,
    /// Zeigt deine Kurse
    Courses,
    /// Zeigt Abschnitte, Module und Dateien eines Kurses
    Contents {
        /// Kurs-ID (siehe `learnbro moodle courses`)
        course_id: i64,
    },
    /// Lädt eine Datei aus einem Kurs herunter (zum Testen)
    Download {
        course_id: i64,
        /// Dateiname wie bei `contents` angezeigt
        filename: String,
        /// Zielordner
        #[arg(long, default_value = ".")]
        out: PathBuf,
        /// Größenlimit in MB
        #[arg(long, default_value_t = 50)]
        max_mb: u64,
    },
    /// Schreibt die rohen API-Antworten eines Kurses als Testdaten (nicht committen!)
    Dump {
        course_id: i64,
        /// Zielordner (gitignored)
        #[arg(long, default_value = "fixtures/raw")]
        out: PathBuf,
    },
}

pub fn run(cmd: MoodleCommand, data_dir: &Path) -> Result<()> {
    match cmd {
        MoodleCommand::Login => login(data_dir),
        MoodleCommand::Logout => logout(data_dir),
        MoodleCommand::Courses => courses(&connect(data_dir)?),
        MoodleCommand::Contents { course_id } => contents(&connect(data_dir)?, course_id),
        MoodleCommand::Download {
            course_id,
            filename,
            out,
            max_mb,
        } => download(&connect(data_dir)?, course_id, &filename, &out, max_mb),
        MoodleCommand::Dump { course_id, out } => dump(&connect(data_dir)?, course_id, &out),
    }
}

fn prompt(label: &str, default: Option<&str>) -> Result<String> {
    match default {
        Some(d) => print!("{label} [{d}]: "),
        None => print!("{label}: "),
    }
    std::io::stdout().flush()?;
    let mut s = String::new();
    std::io::stdin().read_line(&mut s)?;
    let s = s.trim().to_string();
    match (s.is_empty(), default) {
        (true, Some(d)) => Ok(d.to_string()),
        (true, None) => bail!("{label} darf nicht leer sein"),
        _ => Ok(s),
    }
}

fn login(data_dir: &Path) -> Result<()> {
    let old = MoodleConfig::load(data_dir)?;
    let base_in = prompt(
        "Moodle-URL",
        Some(
            old.as_ref()
                .map(|c| c.base_url.as_str())
                .unwrap_or(DEFAULT_BASE_URL),
        ),
    )?;
    let base = moodle::parse_base_url(&base_in)?;
    let username = prompt(
        "Benutzername (nicht E-Mail)",
        old.as_ref().map(|c| c.username.as_str()),
    )?;
    let password = Secret::new(
        rpassword::prompt_password("Passwort: ")
            .context("Passwort-Eingabe braucht ein Terminal")?,
    );

    let opts = ClientOptions::default();
    let token = moodle::login_token(&base, &username, &password, &opts)?;
    drop(password);

    // Erst prüfen, ob der Token funktioniert, dann speichern.
    let client = MoodleClient::new(base.clone(), token, opts);
    let info = client
        .site_info()
        .context("Token erhalten, aber Seiteninfo schlug fehl")?;

    let host = base.host_str().unwrap_or_default();
    let key = moodle_key(host, &username);
    KeyringStore.set(&key, client.token())?;
    MoodleConfig {
        base_url: base.to_string(),
        username: username.clone(),
    }
    .save(data_dir)?;

    println!(
        "Angemeldet bei „{}“ als {} (Nutzer-ID {}).",
        info.sitename, info.username, info.userid
    );
    println!(
        "Token liegt im Schlüsselbund (Dienst „learnbro“), das Passwort wurde nicht gespeichert."
    );
    Ok(())
}

fn logout(data_dir: &Path) -> Result<()> {
    let Some(cfg) = MoodleConfig::load(data_dir)? else {
        println!("Nicht angemeldet.");
        return Ok(());
    };
    let base = moodle::parse_base_url(&cfg.base_url)?;
    KeyringStore.delete(&moodle_key(
        base.host_str().unwrap_or_default(),
        &cfg.username,
    ))?;
    println!("Token für {} entfernt.", cfg.username);
    Ok(())
}

pub(crate) fn connect(data_dir: &Path) -> Result<MoodleClient> {
    let Some(cfg) = MoodleConfig::load(data_dir)? else {
        bail!("Noch nicht angemeldet – zuerst `learnbro moodle login`");
    };
    let base = moodle::parse_base_url(&cfg.base_url)?;
    let key = moodle_key(base.host_str().unwrap_or_default(), &cfg.username);
    let Some(token) = KeyringStore.get(&key)? else {
        bail!("Kein Token im Schlüsselbund – bitte `learnbro moodle login`");
    };
    Ok(MoodleClient::new(base, token, ClientOptions::default()))
}

fn courses(c: &MoodleClient) -> Result<()> {
    let info = c.site_info()?;
    let courses = c.users_courses(info.userid)?;
    if courses.is_empty() {
        println!("Keine Kurse gefunden.");
    }
    for k in courses {
        println!(
            "{:>6}  {:<20}  {}",
            k.id,
            k.shortname.unwrap_or_default(),
            k.fullname.unwrap_or_default()
        );
    }
    Ok(())
}

pub(crate) fn human_size(b: u64) -> String {
    match b {
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / 1024.0),
        b => format!("{b} B"),
    }
}

fn contents(c: &MoodleClient, course_id: i64) -> Result<()> {
    for s in c.course_contents(course_id)? {
        let hidden = if s.visible == Some(0) {
            " (unsichtbar)"
        } else {
            ""
        };
        println!(
            "\n## {}{hidden}",
            s.name.as_deref().unwrap_or("(ohne Namen)")
        );
        if s.modules.is_empty() {
            println!("   (leer)");
        }
        for m in s.modules {
            println!("  - [{}] {}", m.modname, m.name.as_deref().unwrap_or(""));
            for f in m.contents.iter().filter(|f| f.content_type == "file") {
                println!(
                    "      {} ({}, {})",
                    f.filename.as_deref().unwrap_or("?"),
                    f.mimetype.as_deref().unwrap_or("?"),
                    f.filesize.map(human_size).unwrap_or_else(|| "?".into())
                );
            }
        }
    }
    Ok(())
}

fn download(
    c: &MoodleClient,
    course_id: i64,
    filename: &str,
    out: &Path,
    max_mb: u64,
) -> Result<()> {
    let file = c
        .course_contents(course_id)?
        .into_iter()
        .flat_map(|s| s.modules)
        .flat_map(|m| m.contents)
        .find(|f| f.content_type == "file" && f.filename.as_deref() == Some(filename))
        .with_context(|| format!("Datei „{filename}“ nicht im Kurs {course_id} gefunden"))?;
    let url = file.fileurl.context("Datei hat keine fileurl")?;
    // Nur den Dateinamen verwenden, keine Pfade vom Server übernehmen.
    let safe = Path::new(filename)
        .file_name()
        .context("ungültiger Dateiname")?;
    let dest = out.join(safe);
    let d = c.download_file(&url, &dest, max_mb * 1024 * 1024)?;
    println!(
        "{} ({}, SHA-256 {})",
        dest.display(),
        human_size(d.bytes),
        &d.sha256[..16]
    );
    Ok(())
}

fn dump(c: &MoodleClient, course_id: i64, out: &Path) -> Result<()> {
    let dir = out.join(format!("course-{course_id}"));
    std::fs::create_dir_all(&dir)?;
    let calls = [
        ("site_info", MoodleFunction::SiteInfo),
        (
            "course_contents",
            MoodleFunction::CourseContents {
                courseid: course_id,
            },
        ),
        (
            "assignments",
            MoodleFunction::Assignments {
                courseids: vec![course_id],
            },
        ),
    ];
    for (name, f) in calls {
        let v = c.call_json(&f)?;
        let text = redact(&serde_json::to_string_pretty(&v)?);
        let p = dir.join(format!("{name}.json"));
        std::fs::write(&p, text)?;
        println!("{}", p.display());
    }
    println!("\nACHTUNG: Rohdaten mit persönlichen Infos. Vor dem Committen bereinigen (Ordner ist gitignored).");
    Ok(())
}
