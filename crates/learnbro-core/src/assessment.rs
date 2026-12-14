//! Arbeiten (#127): jede Art von Klassenarbeit vorbereiten. Eine Arbeit gehört zu einem Fach und
//! hat Art, optionales Datum, Themenliste, Hinweise und Status. Das sind Nutzereingaben;
//! Abgeleitetes (Lernplan, Themensuche) wird getrennt gespeichert und bleibt neu erzeugbar.

use std::path::Path;

use crate::error::{Error, Result};
use crate::parse::chunk::is_heading;
use crate::parse::ocr::Ocr;

/// Höchstgröße eines Themenzettels.
const MAX_SHEET_BYTES: u64 = 50 * 1024 * 1024;
/// Höchstens so viele Zeichen werden aus einem Themenzettel übernommen.
const MAX_SHEET_CHARS: usize = 20_000;

/// Liest den Text eines Themenzettels (#128): Text, PDF, Word oder Foto (OCR, #13).
/// Er wird nicht als Lernmaterial gespeichert, sondern nur zurückgegeben.
pub fn read_topic_sheet(path: &Path, ocr: &dyn Ocr) -> Result<String> {
    if std::fs::metadata(path)?.len() > MAX_SHEET_BYTES {
        return Err(Error::InvalidInput(
            "Die Datei ist zu groß (höchstens 50 MB)".into(),
        ));
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let text = match ext.as_str() {
        "png" | "jpg" | "jpeg" => ocr.recognize(&std::fs::read(path)?)?,
        "txt" | "md" | "pdf" | "docx" => crate::import::extract_file(path)?
            .into_iter()
            .map(|p| p.text)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => {
            return Err(Error::InvalidInput(
                "Bitte eine Text-, PDF-, Word- oder Bilddatei (PNG, JPG) wählen".into(),
            ))
        }
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::InvalidInput(
            "In der Datei wurde kein Text gefunden. Bei einem Scan bitte ein Foto (PNG, JPG) wählen"
                .into(),
        ));
    }
    Ok(text.chars().take(MAX_SHEET_CHARS).collect())
}

/// Überschriften in einem Chunk, ohne Gliederungsnummern. Markdown-`#` entfernt der
/// Chunker, deshalb zählt auch eine kurze Einzelzeile vor einem Absatz.
pub(crate) fn headings(text: &str) -> Vec<String> {
    let blocks: Vec<&str> = text.split("\n\n").collect();
    let mut out = Vec::new();
    for (i, block) in blocks.iter().enumerate() {
        let mut lines = block.trim().lines();
        let line = lines.next().unwrap_or("").trim();
        let alone = lines.next().is_none()
            && i + 1 < blocks.len()
            && line.chars().count() <= 60
            && line.split_whitespace().count() <= 6
            && line.starts_with(char::is_uppercase)
            && !line.ends_with(['.', ',', ';', ':', '!', '?']);
        if !(is_heading(line) || alone) {
            continue;
        }
        let title = line
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '#')
            .trim();
        if title.chars().count() >= 3 {
            out.push(title.to_string());
        }
    }
    out
}

/// Art der Arbeit.
pub const KINDS: [&str; 5] = [
    "klassenarbeit",
    "test",
    "klausur",
    "zwischenpruefung",
    "abschlusspruefung",
];
/// Status.
pub const STATUSES: [&str; 3] = ["entwurf", "geplant", "geschrieben"];

/// Anzeigename einer Art.
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "klassenarbeit" => "Klassenarbeit",
        "test" => "Test",
        "klausur" => "Klausur",
        "zwischenpruefung" => "Zwischenprüfung",
        "abschlusspruefung" => "Abschlussprüfung",
        _ => "Arbeit",
    }
}

/// Eine Arbeit.
#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    pub id: String,
    pub subject_id: String,
    pub title: String,
    pub kind: String,
    /// `JJJJ-MM-TT`.
    pub due_date: Option<String>,
    pub topics: Vec<String>,
    pub notes: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Eingabe zum Anlegen und Ändern.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AssessmentInput {
    pub subject_id: String,
    pub title: String,
    pub kind: String,
    pub due_date: Option<String>,
    pub topics: Vec<String>,
    pub notes: String,
    pub status: Option<String>,
}

/// Tage seit 1970-01-01 für ein Datum (proleptisch gregorianisch).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Prüft `JJJJ-MM-TT` und gibt die Tage seit 1970 zurück.
pub fn parse_date(s: &str) -> Result<i64> {
    let bad = || Error::InvalidInput(format!("„{s}“ ist kein Datum (erwartet JJJJ-MM-TT)"));
    let mut it = s.split('-');
    let (y, m, d) = match (it.next(), it.next(), it.next(), it.next()) {
        (Some(y), Some(m), Some(d), None) if y.len() == 4 && m.len() == 2 && d.len() == 2 => (
            y.parse::<i64>().map_err(|_| bad())?,
            m.parse::<i64>().map_err(|_| bad())?,
            d.parse::<i64>().map_err(|_| bad())?,
        ),
        _ => return Err(bad()),
    };
    if !(1..=12).contains(&m) || d < 1 {
        return Err(bad());
    }
    let days = days_from_civil(y, m, d);
    // Gültigkeit des Tages: Rückrechnung über den Monatsersten des Folgemonats.
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    if days >= days_from_civil(ny, nm, 1) {
        return Err(bad());
    }
    Ok(days)
}

/// Tage bis zur Arbeit (negativ = vorbei) bei gegebenem Heute (Tage seit 1970 in Ortszeit).
pub fn days_until(due: &str, today_days: i64) -> Result<i64> {
    Ok(parse_date(due)? - today_days)
}

pub(crate) fn clean(input: &AssessmentInput) -> Result<(String, Vec<String>)> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(Error::InvalidInput("Bitte einen Titel eingeben".into()));
    }
    if !KINDS.contains(&input.kind.as_str()) {
        return Err(Error::InvalidInput(format!(
            "unbekannte Art „{}“",
            input.kind
        )));
    }
    if let Some(s) = &input.status {
        if !STATUSES.contains(&s.as_str()) {
            return Err(Error::InvalidInput(format!("unbekannter Status „{s}“")));
        }
    }
    if let Some(d) = input.due_date.as_deref().filter(|d| !d.is_empty()) {
        parse_date(d)?;
    }
    let mut topics: Vec<String> = Vec::new();
    for t in &input.topics {
        let t = t.trim();
        if !t.is_empty() && !topics.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            topics.push(t.to_string());
        }
    }
    Ok((title, topics))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    /// SYNTHETISCHE Daten.
    fn setup() -> (Db, String) {
        let db = Db::open_in_memory().unwrap();
        let s = db.create_subject("Testfach").unwrap();
        (db, s.id)
    }

    fn input(subject: &str, title: &str, due: Option<&str>) -> AssessmentInput {
        AssessmentInput {
            subject_id: subject.into(),
            title: title.into(),
            kind: "klassenarbeit".into(),
            due_date: due.map(Into::into),
            topics: vec![
                " Netzwerke ".into(),
                "netzwerke".into(),
                "".into(),
                "TCP".into(),
            ],
            notes: "Taschenrechner erlaubt".into(),
            status: None,
        }
    }

    #[test]
    fn dates_are_validated_and_counted() {
        assert_eq!(parse_date("1970-01-01").unwrap(), 0);
        assert_eq!(
            parse_date("2026-03-01").unwrap() - parse_date("2026-02-28").unwrap(),
            1
        );
        assert_eq!(
            parse_date("2024-03-01").unwrap() - parse_date("2024-02-28").unwrap(),
            2
        );
        for bad in [
            "2026-02-30",
            "2026-13-01",
            "26-01-01",
            "morgen",
            "2026-1-1",
            "2026-00-10",
        ] {
            assert!(parse_date(bad).is_err(), "{bad}");
        }
        let today = parse_date("2026-05-01").unwrap();
        assert_eq!(days_until("2026-05-06", today).unwrap(), 5);
        assert_eq!(days_until("2026-04-30", today).unwrap(), -1);
    }

    #[test]
    fn create_list_update_delete() {
        let (mut db, sid) = setup();
        let a = db
            .assessment_create(&input(&sid, " Arbeit 1 ", Some("2026-06-01")))
            .unwrap();
        assert_eq!(a.title, "Arbeit 1");
        assert_eq!(a.topics, vec!["Netzwerke", "TCP"]); // bereinigt, ohne Doppelte
        assert_eq!(a.status, "entwurf");
        let b = db
            .assessment_create(&input(&sid, "Ohne Datum", None))
            .unwrap();
        let c = db
            .assessment_create(&input(&sid, "Früher", Some("2026-05-01")))
            .unwrap();
        let titles: Vec<String> = db
            .assessment_list(None)
            .unwrap()
            .into_iter()
            .map(|x| x.title)
            .collect();
        assert_eq!(titles, vec!["Früher", "Arbeit 1", "Ohne Datum"]);
        assert_eq!(db.assessment_list(Some("anderes")).unwrap().len(), 0);
        let mut upd = input(&sid, "Arbeit 1b", Some("2026-06-02"));
        upd.status = Some("geplant".into());
        let u = db.assessment_update(&a.id, &upd).unwrap();
        assert_eq!(
            (u.title.as_str(), u.status.as_str()),
            ("Arbeit 1b", "geplant")
        );
        db.assessment_delete(&b.id).unwrap();
        assert!(db.assessment_delete(&b.id).is_err());
        assert!(db.assessment_update("nope", &upd).is_err());
        assert_eq!(
            db.assessment_get(&c.id)
                .unwrap()
                .unwrap()
                .due_date
                .as_deref(),
            Some("2026-05-01")
        );
    }

    /// SYNTHETISCHE OCR: gibt immer denselben Text zurück.
    struct FakeOcr;
    impl Ocr for FakeOcr {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn is_available(&self) -> bool {
            true
        }
        fn recognize(&self, _image: &[u8]) -> Result<String> {
            Ok("Subnetting\n".into())
        }
    }

    #[test]
    fn topic_sheet_reads_text_and_images() {
        let dir = std::env::temp_dir().join(crate::ids::new_id("sheettest"));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, content) in [
            ("a.txt", "TCP\n"),
            ("b.PNG", "x"),
            ("c.exe", "x"),
            ("d.txt", " "),
        ] {
            std::fs::write(dir.join(name), content).unwrap();
        }
        assert_eq!(
            read_topic_sheet(&dir.join("a.txt"), &FakeOcr).unwrap(),
            "TCP"
        );
        assert_eq!(
            read_topic_sheet(&dir.join("b.PNG"), &FakeOcr).unwrap(),
            "Subnetting"
        );
        assert!(read_topic_sheet(&dir.join("c.exe"), &FakeOcr).is_err());
        assert!(read_topic_sheet(&dir.join("d.txt"), &FakeOcr).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn headings_are_found_in_chunk_text() {
        let text = "2.1 Subnetting\n\nEin Satz dazu.\n\nRouting\n\nNoch ein Satz.";
        assert_eq!(headings(text), vec!["Subnetting", "Routing"]);
        assert!(headings("Nur ein normaler Satz.").is_empty());
    }

    #[test]
    fn suggestions_come_from_sections_and_headings() {
        let (mut db, sid) = setup();
        db.upsert_source(&crate::model::Source {
            id: "src_t".into(),
            source_type: crate::model::SourceType::Upload,
            base_url: None,
            name: "T".into(),
        })
        .unwrap();
        let item = db
            .upsert_item(&crate::db::NewItem {
                subject_id: sid.clone(),
                source_id: "src_t".into(),
                remote_id: "1".into(),
                kind: crate::model::ItemKind::File,
                title: "S.pdf".into(),
                section: Some("Netzwerke".into()),
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        db.replace_chunks(
            &item.id,
            &[crate::db::NewChunk {
                text: "NETZWERKE\n\n1 Subnetting\n\nText dazu.".into(),
                page_from: None,
                page_to: None,
            }],
        )
        .unwrap();
        db.set_item_status(&item.id, crate::model::ItemStatus::Parsed, None)
            .unwrap();
        assert_eq!(
            db.topic_suggestions(&sid).unwrap(),
            vec!["Netzwerke", "Subnetting"]
        );
        assert!(db.topic_suggestions("anderes").unwrap().is_empty());
    }

    #[test]
    fn update_can_change_the_subject() {
        let (mut db, sid) = setup();
        let other = db.create_subject("Anderes Fach").unwrap();
        let a = db.assessment_create(&input(&sid, "X", None)).unwrap();
        let u = db
            .assessment_update(&a.id, &input(&other.id, "X", None))
            .unwrap();
        assert_eq!(u.subject_id, other.id);
    }

    #[test]
    fn invalid_input_is_rejected() {
        let (mut db, sid) = setup();
        assert!(db.assessment_create(&input(&sid, "  ", None)).is_err());
        let mut bad = input(&sid, "X", Some("2026-02-30"));
        assert!(db.assessment_create(&bad).is_err());
        bad.due_date = None;
        bad.kind = "quatsch".into();
        assert!(db.assessment_create(&bad).is_err());
    }
}
