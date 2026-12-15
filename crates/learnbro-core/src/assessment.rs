//! Arbeiten (#127): jede Art von Klassenarbeit vorbereiten. Eine Arbeit gehört zu einem Fach und
//! hat Art, optionales Datum, Themenliste, Hinweise und Status. Das sind Nutzereingaben;
//! Abgeleitetes (Lernplan, Themensuche) wird getrennt gespeichert und bleibt neu erzeugbar.

use crate::error::{Error, Result};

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
    /// Abgehakte Themen (Teilmenge von `topics`, Groß-/Kleinschreibung egal).
    pub done_topics: Vec<String>,
    /// Note oder Ergebnis nach der Arbeit, frei eingegeben.
    pub grade: Option<String>,
    pub result_notes: String,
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

/// Datum `JJJJ-MM-TT` zu Tagen seit 1970 (Umkehrung von [`parse_date`]).
pub fn format_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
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

/// Die nächste Arbeit mit Datum ab heute (heute zählt mit), die noch nicht geschrieben ist.
/// `list` ist nach Datum sortiert (wie `assessment_list`).
pub fn next_upcoming(list: &[Assessment], today_days: i64) -> Option<&Assessment> {
    list.iter().find(|a| {
        a.status != "geschrieben"
            && a.due_date
                .as_deref()
                .and_then(|d| days_until(d, today_days).ok())
                .is_some_and(|n| n >= 0)
    })
}

/// Die nächsten `limit` Arbeiten ab heute (heute zählt mit), die noch nicht geschrieben sind (#135).
pub fn upcoming(list: &[Assessment], today_days: i64, limit: usize) -> Vec<&Assessment> {
    list.iter()
        .filter(|a| {
            a.status != "geschrieben"
                && a.due_date
                    .as_deref()
                    .and_then(|d| days_until(d, today_days).ok())
                    .is_some_and(|n| n >= 0)
        })
        .take(limit)
        .collect()
}

/// Abschnitte, die kein Thema sind.
const GENERIC_SECTIONS: [&str; 5] = [
    "allgemein",
    "allgemeines",
    "ankündigungen",
    "startseite",
    "organisatorisches",
];

/// Themenvorschläge aus dem Material eines Fachs (#128): Abschnittsnamen zuerst, dann Titel der
/// gelesenen Materialien ohne Dateiendung. Doppelte (Groß-/Kleinschreibung egal), Leeres und
/// allgemeine Abschnitte fallen weg. Nur Vorschläge, übernommen wird per Klick.
pub fn topic_suggestions(items: &[crate::model::Item], limit: usize) -> Vec<String> {
    use crate::model::ItemStatus;
    let mut out: Vec<String> = Vec::new();
    let mut add = |raw: &str| {
        let t = raw.replace('_', " ");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let lower = t.to_lowercase();
        if t.chars().count() < 3
            || t.chars().all(|c| !c.is_alphabetic())
            || GENERIC_SECTIONS.contains(&lower.as_str())
            || out.iter().any(|o| o.to_lowercase() == lower)
        {
            return;
        }
        out.push(t);
    };
    let parsed = || items.iter().filter(|i| i.status == ItemStatus::Parsed);
    for i in parsed() {
        if let Some(sec) = &i.section {
            add(sec);
        }
    }
    for i in parsed() {
        let title = i.title.trim();
        let stem = match title.rsplit_once('.') {
            Some((s, ext))
                if (2..=4).contains(&ext.len())
                    && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
            {
                s
            }
            _ => title,
        };
        add(stem);
    }
    out.truncate(limit);
    out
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

    #[test]
    fn topic_suggestions_come_from_sections_then_titles() {
        use crate::model::{Item, ItemKind, ItemStatus};
        let mk = |title: &str, section: Option<&str>, status: ItemStatus| Item {
            id: title.into(),
            subject_id: "s".into(),
            source_id: "q".into(),
            remote_id: title.into(),
            kind: ItemKind::File,
            title: title.into(),
            section: section.map(Into::into),
            mime: None,
            content_hash: None,
            remote_modified: None,
            status,
            skip_reason: None,
            url: None,
        };
        let items = vec![
            mk("Skript_TCP.pdf", Some("Netzwerke"), ItemStatus::Parsed),
            mk("OSI-Modell.docx", Some("netzwerke"), ItemStatus::Parsed),
            mk("Allgemeines.pdf", Some("Allgemeines"), ItemStatus::Parsed),
            mk("Defekt.pdf", Some("Fehler"), ItemStatus::Error),
            mk("12", None, ItemStatus::Parsed),
        ];
        assert_eq!(
            topic_suggestions(&items, 10),
            ["Netzwerke", "Skript TCP", "OSI-Modell"]
        );
        assert_eq!(topic_suggestions(&items, 2).len(), 2);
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
    fn format_date_is_the_inverse_of_parse_date() {
        for d in ["1970-01-01", "2024-02-29", "2026-12-15", "2027-01-01"] {
            assert_eq!(format_date(parse_date(d).unwrap()), d);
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
