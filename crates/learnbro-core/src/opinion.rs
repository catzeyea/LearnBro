//! Zweite Meinung von der anderen KI (#137): dieselbe Frage an die lokale KI und an Claude, die
//! Antworten nebeneinander mit hervorgehobenen Unterschieden, dazu die Rückmeldung „Welche war
//! besser?“ und daraus eine vorsichtige Empfehlung.

use std::collections::HashSet;

use crate::db::Feedback;
use crate::llm::config::ProviderChoice;
use crate::llm::{locality_of_label, Locality};

/// Ein Satz einer Antwort, `differs` = steht so nicht in der anderen Antwort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub differs: bool,
}

/// Beide Antworten in Sätzen, Unterschiede markiert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub a: Vec<Segment>,
    pub b: Vec<Segment>,
}

/// Ab dieser Wortüberlappung (Jaccard) gilt ein Satz als „auch in der anderen Antwort“.
pub const SAME_SENTENCE: f64 = 0.6;

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        let end = match c {
            '\n' => true,
            '.' | '!' | '?' => chars.get(i + 1).is_none_or(|n| n.is_whitespace()),
            _ => false,
        };
        if end {
            let s = cur.trim().to_string();
            if !s.is_empty() {
                out.push(s);
            }
            cur.clear();
        }
    }
    let s = cur.trim().to_string();
    if !s.is_empty() {
        out.push(s);
    }
    out
}

fn words(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.to_lowercase())
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    a.intersection(b).count() as f64 / a.union(b).count() as f64
}

fn mark(side: &[String], other: &[String]) -> Vec<Segment> {
    let other_words: Vec<HashSet<String>> = other.iter().map(|s| words(s)).collect();
    side.iter()
        .map(|s| {
            let w = words(s);
            let best = other_words
                .iter()
                .map(|o| jaccard(&w, o))
                .fold(0.0, f64::max);
            Segment {
                text: s.clone(),
                differs: best < SAME_SENTENCE,
            }
        })
        .collect()
}

/// Vergleicht zwei Antworten satzweise.
pub fn compare(a: &str, b: &str) -> Comparison {
    let (sa, sb) = (sentences(a), sentences(b));
    Comparison {
        a: mark(&sa, &sb),
        b: mark(&sb, &sa),
    }
}

/// Welche Anbieter kommen als „andere KI“ in Frage: zur lokalen KI ein Cloud-Anbieter,
/// zur Cloud-KI die lokale. `ready` sagt, ob ein Anbieter eingerichtet ist.
pub fn partner_choice(
    first: ProviderChoice,
    first_is_local: bool,
    ready: &dyn Fn(ProviderChoice) -> bool,
) -> Option<ProviderChoice> {
    let order: &[ProviderChoice] = if first_is_local {
        &[
            ProviderChoice::ClaudeCode,
            ProviderChoice::Claude,
            ProviderChoice::OpenAi,
        ]
    } else {
        &[ProviderChoice::Ollama]
    };
    order.iter().copied().find(|c| *c != first && ready(*c))
}

/// Auswertung der Rückmeldungen zwischen lokaler und Cloud-KI für einen Zweck.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tally {
    /// Vergleiche mit einer lokalen und einer Cloud-KI.
    pub total: usize,
    /// Davon war die lokale mindestens so gut (besser oder gleich).
    pub local_at_least_as_good: usize,
    /// Davon war die lokale besser.
    pub local_better: usize,
}

/// Zählt die Rückmeldungen eines Zwecks (nur Paare aus lokal und Cloud).
pub fn tally(rows: &[Feedback], purpose: &str) -> Tally {
    let mut t = Tally::default();
    for r in rows.iter().filter(|r| r.purpose == purpose) {
        let (la, lb) = (locality_of_label(&r.model_a), locality_of_label(&r.model_b));
        let local_side = match (la, lb) {
            (Some(Locality::Local), Some(Locality::Cloud)) => 'a',
            (Some(Locality::Cloud), Some(Locality::Local)) => 'b',
            _ => continue,
        };
        t.total += 1;
        if r.better == "same" {
            t.local_at_least_as_good += 1;
        } else if r.better.starts_with(local_side) {
            t.local_at_least_as_good += 1;
            t.local_better += 1;
        }
    }
    t
}

/// Mindestzahl Vergleiche für eine Empfehlung.
pub const MIN_COMPARISONS: usize = 5;

/// Empfehlung in einem Satz, erst ab [`MIN_COMPARISONS`] Vergleichen. Immer als Erfahrung
/// beschriftet, nicht als Tatsache.
pub fn recommendation(rows: &[Feedback], purpose: &str, purpose_label: &str) -> Option<String> {
    let t = tally(rows, purpose);
    if t.total < MIN_COMPARISONS {
        return None;
    }
    let share = t.local_at_least_as_good as f64 / t.total as f64;
    let n = t.local_at_least_as_good;
    Some(if share >= 0.8 {
        format!(
            "Bei {} von {} Vergleichen war die lokale KI für {purpose_label} mindestens so gut wie die Cloud-KI. Dafür reicht lokal vermutlich.",
            n, t.total
        )
    } else if share <= 0.4 {
        format!(
            "Bei nur {} von {} Vergleichen war die lokale KI für {purpose_label} mindestens so gut. Hier lohnt sich die Cloud-KI vermutlich.",
            n, t.total
        )
    } else {
        format!(
            "Bei {} von {} Vergleichen war die lokale KI für {purpose_label} mindestens so gut. Noch kein klares Bild.",
            n, t.total
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_sentences_that_the_other_answer_does_not_contain() {
        let a = "Ein Lastenheft beschreibt die Anforderungen des Auftraggebers. Es entsteht vor dem Pflichtenheft.";
        let b = "Das Lastenheft beschreibt die Anforderungen des Auftraggebers. Es wird vom Kunden geschrieben.";
        let c = compare(a, b);
        assert_eq!(c.a.len(), 2);
        assert!(!c.a[0].differs, "fast gleicher Satz");
        assert!(c.a[1].differs);
        assert!(c.b[1].differs);
    }

    #[test]
    fn identical_answers_have_no_differences_and_empty_is_fine() {
        let c = compare("Eins. Zwei!", "Eins. Zwei!");
        assert!(c.a.iter().chain(&c.b).all(|s| !s.differs));
        let e = compare("", "Etwas.");
        assert!(e.a.is_empty());
        assert!(e.b[0].differs);
    }

    #[test]
    fn splitting_keeps_decimals_and_abbreviation_free_sentences() {
        let s = sentences("Pi ist 3.14 groß. Stimmt das? Ja!");
        assert_eq!(s, ["Pi ist 3.14 groß.", "Stimmt das?", "Ja!"]);
    }

    #[test]
    fn partner_is_the_other_kind_and_must_be_ready() {
        let all = |_: ProviderChoice| true;
        assert_eq!(
            partner_choice(ProviderChoice::Ollama, true, &all),
            Some(ProviderChoice::ClaudeCode)
        );
        let only_claude = |c: ProviderChoice| c == ProviderChoice::Claude;
        assert_eq!(
            partner_choice(ProviderChoice::Ollama, true, &only_claude),
            Some(ProviderChoice::Claude)
        );
        assert_eq!(
            partner_choice(ProviderChoice::Claude, false, &all),
            Some(ProviderChoice::Ollama)
        );
        let none = |_: ProviderChoice| false;
        assert_eq!(partner_choice(ProviderChoice::Ollama, true, &none), None);
    }

    fn fb(a: &str, b: &str, better: &str) -> Feedback {
        Feedback {
            purpose: "chat".into(),
            model_a: a.into(),
            model_b: b.into(),
            better: better.into(),
        }
    }

    #[test]
    fn recommendation_needs_enough_comparisons_and_reads_the_local_side() {
        let local = "Ollama (gpt-oss:20b)";
        let cloud = "Claude (x)";
        let mut rows = vec![
            fb(local, cloud, "same"),
            fb(cloud, local, "b"),
            fb(local, cloud, "a"),
            fb(cloud, local, "same"),
        ];
        assert!(recommendation(&rows, "chat", "Fragen").is_none());
        rows.push(fb(local, cloud, "a"));
        let t = tally(&rows, "chat");
        assert_eq!(
            (t.total, t.local_at_least_as_good, t.local_better),
            (5, 5, 3)
        );
        let r = recommendation(&rows, "chat", "Fragen").unwrap();
        assert!(r.contains("5 von 5") && r.contains("reicht lokal"), "{r}");
        // Cloud meist besser
        let bad: Vec<Feedback> = (0..5).map(|_| fb(local, cloud, "b")).collect();
        assert!(recommendation(&bad, "chat", "Fragen")
            .unwrap()
            .contains("lohnt sich die Cloud-KI"));
        // Paare ohne klare Seite zählen nicht
        let unclear = vec![fb("api.x (m)", cloud, "a"); 6];
        assert!(recommendation(&unclear, "chat", "Fragen").is_none());
    }
}
