//! Antwort-Typen der Moodle-Web-Service-API.
//!
//! Quellen: Moodle-API-Doku (https://docs.moodle.org/dev/Web_service_API_functions)
//! und die Antworten unserer Instanz (siehe docs/DESIGN.md, Moodle-Fakten).
//! Unbekannte Felder werden ignoriert, fast alles ist optional, weil die
//! Felder je nach Moodle-Version und Rechten fehlen können.

use serde::{Deserialize, Serialize};

/// `core_webservice_get_site_info`
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SiteInfo {
    pub sitename: String,
    pub username: String,
    pub userid: i64,
    #[serde(default)]
    pub release: Option<String>,
    #[serde(default)]
    pub functions: Vec<SiteFunction>,
}

/// Eintrag in [`SiteInfo::functions`].
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SiteFunction {
    pub name: String,
}

/// Eintrag aus `core_enrol_get_users_courses`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Course {
    pub id: i64,
    #[serde(default)]
    pub shortname: Option<String>,
    #[serde(default)]
    pub fullname: Option<String>,
    #[serde(default)]
    pub visible: Option<i64>,
}

/// Abschnitt aus `core_course_get_contents`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Section {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub visible: Option<i64>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub modules: Vec<Module>,
}

/// Modul (Aktivität/Material) in einem Abschnitt.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Module {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    /// z.B. `resource`, `folder`, `assign`, `url`, `label`, `forum`
    pub modname: String,
    #[serde(default)]
    pub instance: Option<i64>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub visible: Option<i64>,
    #[serde(default)]
    pub contents: Vec<Content>,
}

/// Datei oder Link eines Moduls.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Content {
    /// `file`, `url`, ...
    #[serde(rename = "type")]
    pub content_type: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub filepath: Option<String>,
    #[serde(default)]
    pub filesize: Option<u64>,
    /// Download-Adresse (ohne Token; den hängt der Client an).
    #[serde(default)]
    pub fileurl: Option<String>,
    #[serde(default)]
    pub timemodified: Option<i64>,
    #[serde(default)]
    pub mimetype: Option<String>,
    /// Inline-Inhalt (bei `type = "content"`, z.B. das Inhaltsverzeichnis eines
    /// Buchs als JSON-Text).
    #[serde(default)]
    pub content: Option<String>,
}

/// `mod_assign_get_assignments`
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct AssignmentsResponse {
    #[serde(default)]
    pub courses: Vec<AssignmentCourse>,
}

/// Kurs mit seinen Aufgaben.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct AssignmentCourse {
    pub id: i64,
    #[serde(default)]
    pub assignments: Vec<Assignment>,
}

/// Eine Aufgabe (`assign`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Assignment {
    pub id: i64,
    /// Kursmodul-ID, entspricht [`Module::id`].
    #[serde(default)]
    pub cmid: Option<i64>,
    pub name: String,
    /// Aufgabentext (HTML).
    #[serde(default)]
    pub intro: Option<String>,
    #[serde(default)]
    pub duedate: Option<i64>,
    #[serde(default)]
    pub timemodified: Option<i64>,
}

/// `mod_page_get_pages_by_courses`
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct PagesResponse {
    #[serde(default)]
    pub pages: Vec<Page>,
}

/// Eine Textseite (`page`). Felder laut Moodle-Quelltext
/// (`mod/page/classes/external.php`, `get_pages_by_courses_returns`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Page {
    pub id: i64,
    /// Kursmodul-ID, entspricht [`Module::id`].
    #[serde(default)]
    pub coursemodule: Option<i64>,
    pub name: String,
    /// Beschreibung (HTML).
    #[serde(default)]
    pub intro: Option<String>,
    /// Seiteninhalt (HTML).
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub timemodified: Option<i64>,
}
