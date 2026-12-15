//! Lernplan bis zur Arbeit (#130): Tage × Themen. Abgeleitet und jederzeit neu berechenbar,
//! gespeichert wird nichts. Weil jedes Mal ab heute mit den noch offenen Themen gerechnet
//! wird, verteilt sich der Rest von selbst neu, wenn Tage ausfallen (#139).
//!
//! Regel (Annahme): Die ersten rund 70 % der Lerntage sind „Lernen“, die letzten Tage vor
//! dem Termin „Wiederholen“. Schwache Themen kommen zuerst. Der Tag der Arbeit selbst ist
//! kein Lerntag.

use crate::assessment::{days_until, parse_date, Assessment};
use crate::error::Result;
use crate::weakness::Analysis;

/// Mehr als so viele Themen pro Tag gelten als knapp.
pub const MAX_COMFORTABLE_PER_DAY: usize = 3;

/// Was an einem Tag mit einem Thema geschieht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Learn,
    Review,
}

/// Ein Thema im Plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanTopic {
    pub name: String,
    /// 0 = keine Schwäche bekannt, bis 1 = fast alles verfehlt.
    pub weight: f64,
    pub done: bool,
}

/// Ein Eintrag eines Tages.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanEntry {
    pub topic: String,
    pub phase: Phase,
}

/// Ein Lerntag.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanDay {
    /// Tage ab heute (0 = heute).
    pub offset: i64,
    pub entries: Vec<PlanEntry>,
}

/// Der Plan.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    pub days: Vec<PlanDay>,
    /// Noch nicht abgehakte Themen.
    pub open_topics: usize,
    /// Das Pensum pro Tag ist hoch (mehr als [`MAX_COMFORTABLE_PER_DAY`] Themen).
    pub tight: bool,
    /// Es gibt Themen, aber keinen Lerntag mehr (Termin heute oder vorbei).
    pub no_time: bool,
}

impl Plan {
    /// Einträge für heute.
    pub fn today(&self) -> &[PlanEntry] {
        self.days
            .first()
            .filter(|d| d.offset == 0)
            .map_or(&[], |d| &d.entries)
    }
}

/// Verteilt `items` möglichst gleichmäßig auf `days` Tage (Reihenfolge bleibt).
fn spread<T: Clone>(items: &[T], days: usize) -> Vec<Vec<T>> {
    let mut out = vec![Vec::new(); days];
    if days == 0 {
        return out;
    }
    let n = items.len();
    for (i, it) in items.iter().enumerate() {
        out[i * days / n.max(1)].push(it.clone());
    }
    out
}

/// Berechnet den Plan für `days_left` Tage bis zur Arbeit (negativ = vorbei).
pub fn build(topics: &[PlanTopic], days_left: i64) -> Plan {
    let mut open: Vec<&PlanTopic> = topics.iter().filter(|t| !t.done).collect();
    // Schwache zuerst, dann nach Name – stabil und nachvollziehbar.
    open.sort_by(|a, b| {
        b.weight
            .total_cmp(&a.weight)
            .then_with(|| a.name.cmp(&b.name))
    });
    let mut plan = Plan {
        open_topics: open.len(),
        ..Plan::default()
    };
    if open.is_empty() {
        return plan;
    }
    // Lerntage: heute bis zum Tag vor der Arbeit.
    let study_days = days_left.max(0) as usize;
    if study_days == 0 {
        plan.no_time = true;
        return plan;
    }
    let learn_days = if study_days == 1 {
        1
    } else {
        ((study_days * 7).div_ceil(10)).clamp(1, study_days - 1)
    };
    let review_days = study_days - learn_days;
    let names: Vec<&str> = open.iter().map(|t| t.name.as_str()).collect();
    let learn = spread(&names, learn_days);
    let review = spread(&names, review_days);
    for (i, day) in learn.into_iter().enumerate() {
        plan.days.push(PlanDay {
            offset: i as i64,
            entries: day
                .into_iter()
                .map(|t| PlanEntry {
                    topic: t.into(),
                    phase: Phase::Learn,
                })
                .collect(),
        });
    }
    for (i, day) in review.into_iter().enumerate() {
        plan.days.push(PlanDay {
            offset: (learn_days + i) as i64,
            entries: day
                .into_iter()
                .map(|t| PlanEntry {
                    topic: t.into(),
                    phase: Phase::Review,
                })
                .collect(),
        });
    }
    let busiest = plan.days.iter().map(|d| d.entries.len()).max().unwrap_or(0);
    plan.tight = busiest > MAX_COMFORTABLE_PER_DAY;
    plan
}

/// Gewicht je Thema aus der Schwachstellen-Analyse: höchste Fehlerquote eines Materials,
/// dessen Titel das Thema enthält (oder umgekehrt). Ohne Treffer 0.
pub fn weights_from_analysis(topics: &[String], analysis: &Analysis) -> Vec<f64> {
    topics
        .iter()
        .map(|t| {
            let t = t.to_lowercase();
            analysis
                .weak
                .iter()
                .chain(analysis.fine.iter())
                .filter(|x| {
                    let title = x.stats.title.to_lowercase();
                    title.contains(&t) || t.contains(&title)
                })
                .map(|x| x.failure_rate)
                .fold(0.0, f64::max)
        })
        .collect()
}

/// Plan einer gespeicherten Arbeit; `today_days` = heute in Tagen seit 1970.
pub fn for_assessment(a: &Assessment, analysis: &Analysis, today_days: i64) -> Result<Plan> {
    let weights = weights_from_analysis(&a.topics, analysis);
    let topics: Vec<PlanTopic> = a
        .topics
        .iter()
        .zip(weights)
        .map(|(name, weight)| PlanTopic {
            done: a.done_topics.iter().any(|d| d.eq_ignore_ascii_case(name)),
            name: name.clone(),
            weight,
        })
        .collect();
    let Some(due) = a.due_date.as_deref() else {
        return Ok(Plan {
            open_topics: topics.iter().filter(|t| !t.done).count(),
            ..Plan::default()
        });
    };
    parse_date(due)?;
    Ok(build(&topics, days_until(due, today_days)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SYNTHETISCHE Themen.
    fn topics(names: &[(&str, f64, bool)]) -> Vec<PlanTopic> {
        names
            .iter()
            .map(|(n, w, d)| PlanTopic {
                name: (*n).into(),
                weight: *w,
                done: *d,
            })
            .collect()
    }

    fn all(plan: &Plan, phase: Phase) -> Vec<String> {
        plan.days
            .iter()
            .flat_map(|d| d.entries.iter())
            .filter(|e| e.phase == phase)
            .map(|e| e.topic.clone())
            .collect()
    }

    #[test]
    fn weak_topics_come_first_and_every_open_topic_is_learned_once() {
        let t = topics(&[("A", 0.0, false), ("B", 0.9, false), ("C", 0.5, false)]);
        let p = build(&t, 10);
        assert_eq!(all(&p, Phase::Learn), ["B", "C", "A"]);
        assert_eq!(p.days.len(), 10);
        assert_eq!(p.days[0].entries[0].topic, "B");
        // Die letzten Tage wiederholen alles.
        let mut review = all(&p, Phase::Review);
        review.sort();
        assert_eq!(review, ["A", "B", "C"]);
        assert!(!p.tight);
    }

    #[test]
    fn done_topics_are_left_out() {
        let t = topics(&[("A", 0.0, true), ("B", 0.0, false)]);
        let p = build(&t, 4);
        assert_eq!(p.open_topics, 1);
        assert!(!all(&p, Phase::Learn).contains(&"A".to_string()));
    }

    #[test]
    fn missed_days_redistribute_the_rest() {
        let t = topics(&[
            ("A", 0.0, false),
            ("B", 0.0, false),
            ("C", 0.0, false),
            ("D", 0.0, false),
        ]);
        let early = build(&t, 8);
        let late = build(&t, 2);
        assert_eq!(early.days.len(), 8);
        assert_eq!(late.days.len(), 2);
        assert_eq!(all(&late, Phase::Learn).len(), 4);
        assert!(late.tight);
        assert!(!early.tight);
    }

    #[test]
    fn exam_day_or_later_has_no_time() {
        let t = topics(&[("A", 0.0, false)]);
        assert!(build(&t, 0).no_time);
        assert!(build(&t, -3).no_time);
        assert!(build(&t, 0).days.is_empty());
        // Nichts offen → kein Hinweis nötig.
        let done = topics(&[("A", 0.0, true)]);
        assert!(!build(&done, 0).no_time);
    }

    #[test]
    fn one_study_day_puts_everything_on_today() {
        let t = topics(&[("A", 0.0, false), ("B", 0.0, false)]);
        let p = build(&t, 1);
        assert_eq!(p.today().len(), 2);
    }

    #[test]
    fn plan_of_assessment_uses_dates_and_done_topics() {
        use crate::assessment::{parse_date, AssessmentInput};
        use crate::db::Db;
        let mut db = Db::open_in_memory().unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let a = db
            .assessment_create(&AssessmentInput {
                subject_id: s.id,
                title: "KA".into(),
                kind: "test".into(),
                due_date: Some("2026-12-20".into()),
                topics: vec!["TCP".into(), "OSI".into()],
                ..AssessmentInput::default()
            })
            .unwrap();
        db.assessment_set_topic_done(&a.id, "tcp", true).unwrap();
        let a = db.assessment_get(&a.id).unwrap().unwrap();
        assert_eq!(a.done_topics, ["TCP"]);
        let today = parse_date("2026-12-15").unwrap();
        let analysis = crate::weakness::analyze(Vec::new(), 5, 0.4);
        let p = for_assessment(&a, &analysis, today).unwrap();
        assert_eq!(p.open_topics, 1);
        assert_eq!(p.days.len(), 5);
        assert!(db
            .assessment_set_topic_done(&a.id, "Unbekannt", true)
            .is_err());
        db.assessment_set_topic_done(&a.id, "TCP", false).unwrap();
        db.assessment_set_result(&a.id, Some(" 2 "), "Netzwerke war schwer")
            .unwrap();
        let a = db.assessment_get(&a.id).unwrap().unwrap();
        assert!(a.done_topics.is_empty());
        assert_eq!(a.grade.as_deref(), Some("2"));
        assert_eq!(a.status, "geschrieben");
    }
}
