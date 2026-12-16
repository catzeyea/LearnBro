//! KI-Funktionen für die Oberfläche (#75, #76): Fach-Chat, KI-Status und
//! -Test, Cloud-Erlaubnis. Dünne Schicht über Konfiguration, Anbieter und RAG;
//! die App braucht damit keine eigene Logik.

use std::path::Path;

use crate::db::Db;
use crate::error::{Error, Result};
use crate::llm::config::{AiConfig, ProviderChoice, Purpose};
use crate::llm::usage::{Metered, UsageLog};
use crate::llm::{ChatMessage, ChatRequest, LlmProvider, Locality, Models, Role};
use crate::moodle::token_store::KeyringStore;
use crate::sheet::{Length, Scope, Style};
use crate::{cards, paths, rag, sheet};

/// Höchstens so viele frühere Fragen/Antworten gehen mit.
const HISTORY_TURNS: usize = 3;

/// Eine zitierte Quelle einer Antwort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatSource {
    /// Nummer wie im Antworttext, z.B. `[2]`.
    pub n: usize,
    pub title: String,
    /// z.B. „S. 3“, leer ohne Seiten.
    pub pages: String,
}

/// Antwort des Fach-Chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatAnswer {
    pub text: String,
    pub sources: Vec<ChatSource>,
    /// Es gab Material, aber die Antwort zitiert nichts: mit Vorsicht lesen.
    pub uncited: bool,
}

/// Gesprächsverlauf: (ist_nutzer, Text), älteste zuerst.
pub type History = [(bool, String)];

fn to_messages(history: &History) -> Vec<ChatMessage> {
    let keep = HISTORY_TURNS * 2;
    let start = history.len().saturating_sub(keep);
    history[start..]
        .iter()
        .map(|(user, text)| ChatMessage {
            role: if *user { Role::User } else { Role::Assistant },
            content: text.clone(),
        })
        .collect()
}

/// Beantwortet eine Frage mit dem Material eines Fachs. Berechnet fehlende
/// Embeddings vorher nach (bei einem unveränderten Fach geht das schnell).
pub fn ask_subject(
    data_dir: &Path,
    subject_id: &str,
    question: &str,
    history: &History,
    ai: Option<ProviderChoice>,
) -> Result<ChatAnswer> {
    let question = question.trim();
    if question.is_empty() {
        return Err(Error::InvalidInput("Bitte eine Frage eingeben.".into()));
    }
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let subject = db
        .list_subjects()?
        .into_iter()
        .find(|s| s.id == subject_id)
        .ok_or_else(|| Error::NotFound("Fach".into()))?;
    let cfg = AiConfig::load(data_dir)?;
    let embedder = cfg.embedder()?;
    let log = UsageLog::new();
    let choice = cfg.choice_for(Purpose::Chat, ai);
    let model = Metered::new(cfg.build(choice, &KeyringStore)?, choice.id(), "chat", &log);

    rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
    let result = rag::ask(
        &db,
        &subject,
        &embedder,
        &model,
        question,
        &to_messages(history),
        rag::DEFAULT_K,
        &mut |_| {},
    );
    log.flush(&db)?;
    let a = result?;
    let sources = a
        .cited
        .iter()
        .map(|n| {
            let hit = &a.sources[n - 1];
            ChatSource {
                n: *n,
                title: hit.item_title.clone(),
                pages: rag::pages(hit),
            }
        })
        .collect();
    Ok(ChatAnswer {
        uncited: a.cited.is_empty() && !a.sources.is_empty(),
        text: a.text,
        sources,
    })
}

/// Eine Wahlmöglichkeit für den KI-Anbieter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub active: bool,
    /// Eingerichtet (Modell gewählt, Key vorhanden); bei Claude Code nur „Programm konfiguriert“.
    pub ready: bool,
    /// Wenn nicht eingerichtet: was fehlt.
    pub problem: Option<String>,
}

/// Fach mit Cloud-Erlaubnis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectCloud {
    pub id: String,
    pub name: String,
    pub cloud_allowed: bool,
}

/// Welche KI für eine Aufgabe (Chat, Lernzettel, Karten/Aufgaben, Kritik) arbeitet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurposeAi {
    /// `chat`, `sheet`, `task` (auch Karten) oder `critic`.
    pub purpose: &'static str,
    pub label: &'static str,
    pub provider_id: &'static str,
    pub provider_label: &'static str,
    /// Eigene Wahl für diese Aufgabe (sonst gilt der Standard).
    pub custom: bool,
    pub ready: bool,
    pub problem: Option<String>,
    /// Anzeigename des Modells, wenn startklar.
    pub model: Option<String>,
    /// Daten bleiben auf dem Rechner (nur wenn startklar bekannt).
    pub local: Option<bool>,
}

/// Zustand der KI-Einstellungen in Alltagssprache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiStatus {
    pub providers: Vec<ProviderInfo>,
    /// Aktiver Anbieter ist startklar (Modell gewählt, Key vorhanden).
    pub ready: bool,
    /// Wenn nicht startklar: was fehlt.
    pub problem: Option<String>,
    /// Anzeigename des Modells, wenn startklar.
    pub model: Option<String>,
    /// Daten bleiben auf dem Rechner (nur wenn startklar bekannt).
    pub local: Option<bool>,
    pub embedder_ready: bool,
    pub subjects: Vec<SubjectCloud>,
    /// Die KI je Aufgabe (Karten laufen unter `task`).
    pub purposes: Vec<PurposeAi>,
}

const CHOICES: [ProviderChoice; 4] = [
    ProviderChoice::Ollama,
    ProviderChoice::Claude,
    ProviderChoice::ClaudeCode,
    ProviderChoice::OpenAi,
];

pub fn ai_status(data_dir: &Path) -> Result<AiStatus> {
    let cfg = AiConfig::load(data_dir)?;
    let db = Db::open(&paths::db_path(data_dir))?;
    let built = cfg.build(cfg.provider, &KeyringStore);
    let (ready, problem, model, local) = match &built {
        Ok(p) => (
            true,
            None,
            Some(p.name()),
            Some(p.locality() == Locality::Local),
        ),
        Err(e) => (false, Some(e.to_string()), None, None),
    };
    let mut subjects = Vec::new();
    for s in db.list_subjects()? {
        subjects.push(SubjectCloud {
            cloud_allowed: db.cloud_ai_allowed(&s.id)?,
            id: s.id,
            name: s.name,
        });
    }
    let purposes = Purpose::ALL
        .iter()
        .map(|&p| {
            let choice = cfg.choice_for(p, None);
            let built = cfg.build(choice, &KeyringStore);
            PurposeAi {
                purpose: p.id(),
                label: p.label(),
                provider_id: choice.id(),
                provider_label: choice.label(),
                custom: cfg.tasks.get(p).is_some(),
                ready: built.is_ok(),
                problem: built.as_ref().err().map(|e| e.to_string()),
                model: built.as_ref().ok().map(|b| b.name()),
                local: built.as_ref().ok().map(|b| b.locality() == Locality::Local),
            }
        })
        .collect();
    Ok(AiStatus {
        providers: CHOICES
            .iter()
            .map(|c| {
                let built = cfg.build(*c, &KeyringStore);
                ProviderInfo {
                    id: c.id(),
                    label: c.label(),
                    active: *c == cfg.provider,
                    ready: built.is_ok(),
                    problem: built.err().map(|e| e.to_string()),
                }
            })
            .collect(),
        ready,
        problem,
        model,
        local,
        embedder_ready: cfg.embedder().is_ok(),
        subjects,
        purposes,
    })
}

/// Zustand eines bestimmten Anbieters, z.B. für „KI nur für diesen Lauf“ (#98).
pub fn provider_status(data_dir: &Path, id: &str) -> Result<PurposeAi> {
    let choice = parse_provider(id)?;
    let cfg = AiConfig::load(data_dir)?;
    let built = cfg.build(choice, &KeyringStore);
    Ok(PurposeAi {
        purpose: "run",
        label: "Dieser Lauf",
        provider_id: choice.id(),
        provider_label: choice.label(),
        custom: true,
        ready: built.is_ok(),
        problem: built.as_ref().err().map(|e| e.to_string()),
        model: built.as_ref().ok().map(|b| b.name()),
        local: built.as_ref().ok().map(|b| b.locality() == Locality::Local),
    })
}

/// Wählt den Standard-Anbieter (`ollama`, `claude`, `claude-code`, `openai`).
pub fn set_provider(data_dir: &Path, id: &str) -> Result<()> {
    let choice = CHOICES
        .iter()
        .find(|c| c.id() == id)
        .ok_or_else(|| Error::InvalidInput(format!("unbekannter Anbieter „{id}“")))?;
    let mut cfg = AiConfig::load(data_dir)?;
    cfg.provider = *choice;
    cfg.save(data_dir)
}

/// Schickt eine winzige Testfrage an den aktiven Anbieter und gibt dessen Antwort zurück.
/// Es gehen keine Daten aus dem Material mit.
pub fn test_provider(data_dir: &Path) -> Result<String> {
    let cfg = AiConfig::load(data_dir)?;
    let p = cfg.build(cfg.provider, &KeyringStore)?;
    let r = p.chat(&ChatRequest::simple("Antworte nur mit dem Wort: bereit"))?;
    Ok(format!("{}: {}", p.name(), r.text.trim()))
}

/// Erlaubt oder verbietet Cloud-KI für ein Fach.
pub fn set_cloud(data_dir: &Path, subject_id: &str, allowed: bool) -> Result<()> {
    let db = Db::open(&paths::db_path(data_dir))?;
    if !db.list_subjects()?.iter().any(|s| s.id == subject_id) {
        return Err(Error::NotFound("Fach".into()));
    }
    db.set_cloud_ai(subject_id, allowed)
}

/// Was das Erzeugen geschafft hat.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    /// Anzahl neuer Karten bzw. Abschnitte im Lernzettel.
    pub count: usize,
    /// Verworfenes mit Grund (z.B. ohne gültige Quelle, Duplikat).
    pub dropped: Vec<String>,
    /// Anzahl Kritikpunkte, die eingearbeitet wurden.
    pub fixed: usize,
    /// IDs der neuen Karten bzw. (ein Eintrag) des neuen Lernzettels.
    pub ids: Vec<String>,
    /// Anzeigename der KI, die geschrieben hat.
    pub model: String,
    pub usage: RunUsage,
}

/// Verbrauch eines Erzeugen-Laufs (#106).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunUsage {
    pub calls: usize,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Mindestens ein Aufruf ging an einen Cloud-Anbieter.
    pub cloud: bool,
    /// Kosten laut eigener Preistabelle (Eingabe und Ausgabe) und Währung.
    pub cost: Option<(f64, String)>,
    /// Cloud-Aufrufe ohne hinterlegten Preis kommen in `cost` nicht vor.
    pub unpriced: bool,
}

/// Rechnet das Log eines Laufs zusammen. Kosten nur, wenn für alle Cloud-Modelle derselben
/// Währung ein Preis hinterlegt ist; sonst bleibt `unpriced` gesetzt.
fn run_usage(cfg: &AiConfig, log: &UsageLog) -> RunUsage {
    let mut u = RunUsage::default();
    let mut total = 0.0;
    let mut currency: Option<String> = None;
    for e in log.entries() {
        u.calls += 1;
        u.input_tokens += e.usage.input_tokens;
        u.output_tokens += e.usage.output_tokens;
        if !e.cloud {
            continue;
        }
        u.cloud = true;
        match crate::llm::usage::find_price(&cfg.prices, &e.model) {
            Some(p) if currency.as_deref().is_none_or(|c| c == p.currency) => {
                currency = Some(p.currency.clone());
                total += (e.usage.input_tokens as f64 * p.input_per_mtok
                    + e.usage.output_tokens as f64 * p.output_per_mtok)
                    / 1_000_000.0;
            }
            _ => u.unpriced = true,
        }
    }
    u.cost = currency.map(|c| (total, c));
    u
}

/// Verwirft frisch erzeugte Karten, die noch nicht gelernt wurden (#106).
pub fn discard_cards(data_dir: &Path, ids: &[String]) -> Result<usize> {
    let mut db = Db::open(&paths::db_path(data_dir))?;
    crate::study::discard_cards(&mut db, ids)
}

/// Verwirft einen frisch erzeugten Lernzettel (#106).
pub fn discard_sheet(data_dir: &Path, id: &str) -> Result<()> {
    let db = Db::open(&paths::db_path(data_dir))?;
    if db.delete_study_sheet(id)? {
        Ok(())
    } else {
        Err(Error::NotFound("Lernzettel".into()))
    }
}

/// Fortschritt: `draft`, `critique` oder `revise`.
pub type OnStep<'a> = &'a mut dyn FnMut(&'static str);

/// Woraus erzeugt wird: ganzes Fach, ein Material oder ein Thema (Suche).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Subject,
    Item(String),
    /// Mehrere Materialien des Fachs.
    Items(Vec<String>),
    Topic(String),
}

/// Wie Karten erzeugt werden sollen (#98).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardRequest {
    /// 1–30
    pub count: usize,
    pub difficulty: cards::Difficulty,
    pub card_type: cards::CardType,
    /// KI nur für diesen Lauf; sonst gilt die Einstellung für Karten/Aufgaben.
    pub ai: Option<ProviderChoice>,
}

impl Default for CardRequest {
    fn default() -> Self {
        Self {
            count: 10,
            difficulty: cards::Difficulty::default(),
            card_type: cards::CardType::default(),
            ai: None,
        }
    }
}

/// Anbieter aus seinem Kurznamen (`ollama`, `claude`, `claude-code`, `openai`).
pub fn parse_provider(id: &str) -> Result<ProviderChoice> {
    CHOICES
        .iter()
        .copied()
        .find(|c| c.id() == id)
        .ok_or_else(|| Error::InvalidInput(format!("unbekannter Anbieter „{id}“")))
}

/// Scope-Teil, der aus `Source` ohne Suche entsteht.
fn plain_scope(source: &Source) -> Option<Scope<'_>> {
    match source {
        Source::Subject => Some(Scope::Subject),
        Source::Item(id) => Some(Scope::Item { item_id: id }),
        Source::Items(ids) => Some(Scope::Items { item_ids: ids }),
        Source::Topic(_) => None,
    }
}

type Gen = (Box<dyn LlmProvider>, Option<Box<dyn LlmProvider>>);

fn generator(
    cfg: &AiConfig,
    purpose: Purpose,
    critic: bool,
    ai: Option<ProviderChoice>,
    log: &UsageLog,
) -> Result<Gen> {
    let choice = cfg.choice_for(purpose, ai);
    let tag = match purpose {
        Purpose::Chat => "chat",
        Purpose::Sheet => "sheet",
        Purpose::Task => "task",
        Purpose::Critic => "critic",
    };
    let main: Box<dyn LlmProvider> = Box::new(Metered::new(
        cfg.build(choice, &KeyringStore)?,
        choice.id(),
        tag,
        log,
    ));
    let critic = if critic {
        cfg.critic_for(choice, &KeyringStore)?.map(|c| {
            let id = cfg.tasks.critic.unwrap_or(choice).id();
            Box::new(Metered::new(c, id, "critic", log)) as Box<dyn LlmProvider>
        })
    } else {
        None
    };
    Ok((main, critic))
}

fn subject_of(db: &Db, id: &str) -> Result<crate::model::Subject> {
    db.list_subjects()?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| Error::NotFound("Fach".into()))
}

/// Vorab-Schätzung vor dem Erzeugen (#107). Alles nur Richtwerte.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// Was die Auswahl umfasst (bei Thema: höchstens 12 Chunks, Größe geschätzt).
    pub chunks: usize,
    pub chars: usize,
    /// Richtwert: ein Token entspricht etwa vier Zeichen.
    pub approx_tokens: usize,
    /// Anzahl KI-Aufrufe: Entwurf, Kritik und – falls nötig – Überarbeitung.
    pub calls_min: usize,
    pub calls_max: usize,
    /// Die Größe stammt aus einem Durchschnitt (Thema), nicht aus dem echten Text.
    pub approximate: bool,
    /// Wenn das Erzeugen so nicht geht (zu viel/kein Material): der Grund.
    pub blocker: Option<String>,
    /// Anzeigename des Modells, wenn startklar.
    pub model: Option<String>,
    pub local: Option<bool>,
    pub ready: bool,
    pub problem: Option<String>,
    /// Fach ist für Cloud-KI freigegeben.
    pub cloud_allowed: bool,
    /// Nur Cloud: Eingabekosten (von, bis) aus deiner Preistabelle und Währung; ohne Preis `None`.
    pub input_cost: Option<(f64, f64, String)>,
}

/// Größe von `Quelle` abschätzen, ohne die KI zu rufen. `purpose`: `task` (Karten) oder `sheet`.
pub fn estimate(
    data_dir: &Path,
    subject_id: &str,
    source: &Source,
    purpose: &str,
    ai: Option<ProviderChoice>,
) -> Result<Estimate> {
    let purpose = Purpose::ALL
        .iter()
        .copied()
        .find(|p| p.id() == purpose)
        .ok_or_else(|| Error::InvalidInput(format!("unbekannte Aufgabe „{purpose}“")))?;
    let db = Db::open(&paths::db_path(data_dir))?;
    let subject = subject_of(&db, subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let mut all_chunks = 0usize;
    let mut all_chars = 0usize;
    let items = db.list_items(&subject.id)?;
    for i in &items {
        for c in db.list_chunks(&i.id)? {
            all_chunks += 1;
            all_chars += c.text.len();
        }
    }
    let (chunks, chars, approximate, blocker) = match source {
        Source::Topic(_) => {
            let n = all_chunks.min(12);
            let avg = all_chars.checked_div(all_chunks).unwrap_or(0);
            let b = (all_chunks == 0).then(|| {
                "kein Material gefunden – erst importieren (und für Themen indexieren)".to_string()
            });
            (n, n * avg, true, b)
        }
        Source::Subject | Source::Item(_) | Source::Items(_) => {
            let scope = plain_scope(source).unwrap_or(Scope::Subject);
            match sheet::collect_sources(&db, &subject, &scope) {
                Ok(src) => (
                    src.len(),
                    src.iter().map(|s| s.chunk.text.len()).sum(),
                    false,
                    None,
                ),
                Err(Error::InvalidInput(m)) => (0, 0, false, Some(m)),
                Err(e) => return Err(e),
            }
        }
    };
    let choice = cfg.choice_for(purpose, ai);
    let built = cfg.build(choice, &KeyringStore);
    let local = built.as_ref().ok().map(|b| b.locality() == Locality::Local);
    let approx_tokens = chars / 4;
    let (calls_min, calls_max) = (2, 3);
    let input_cost = match (local, price_model(&cfg, choice)) {
        (Some(false), Some(model)) => {
            input_cost_range(&cfg.prices, &model, approx_tokens, calls_min, calls_max)
        }
        _ => None,
    };
    Ok(Estimate {
        chunks,
        chars,
        approx_tokens,
        calls_min,
        calls_max,
        approximate,
        blocker,
        model: built.as_ref().ok().map(|b| b.name()),
        local,
        ready: built.is_ok(),
        problem: built.as_ref().err().map(|e| e.to_string()),
        cloud_allowed: db.cloud_ai_allowed(&subject.id)?,
        input_cost,
    })
}

/// Eingabekosten (von, bis, Währung) für `tokens` je Aufruf, wenn ein Preis hinterlegt ist.
fn input_cost_range(
    prices: &[crate::llm::usage::Price],
    model: &str,
    tokens: usize,
    calls_min: usize,
    calls_max: usize,
) -> Option<(f64, f64, String)> {
    let p = crate::llm::usage::find_price(prices, model)?;
    let per = |calls: usize| (tokens * calls) as f64 * p.input_per_mtok / 1_000_000.0;
    Some((per(calls_min), per(calls_max), p.currency.clone()))
}

/// Modellname, wie ihn der Anbieter in der Verbrauchstabelle meldet.
fn price_model(cfg: &AiConfig, choice: ProviderChoice) -> Option<String> {
    match choice {
        ProviderChoice::Ollama => cfg.ollama.model.clone(),
        ProviderChoice::Claude => Some(cfg.claude.model.clone()),
        ProviderChoice::ClaudeCode => cfg.claude_code.model.clone(),
        ProviderChoice::OpenAi => cfg.openai.model.clone(),
    }
}

/// Erzeugt Lernkarten (jede mit Quelle). `count` 1–30.
pub fn make_cards(
    data_dir: &Path,
    subject_id: &str,
    source: &Source,
    req: &CardRequest,
    on_step: OnStep,
) -> Result<Made> {
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let subject = subject_of(&db, subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Task, true, req.ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    let embedder;
    let scope = match (plain_scope(source), source) {
        (Some(scope), _) => scope,
        (None, Source::Topic(t)) => {
            embedder = cfg.embedder()?;
            rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
            Scope::Topic {
                topic: t,
                embedder: &embedder,
                k: 12,
            }
        }
        (None, _) => unreachable!("nur Thema hat keinen einfachen Bereich"),
    };
    let opts = cards::Options {
        count: req.count,
        difficulty: req.difficulty,
        card_type: req.card_type,
        critic: true,
        focus: match source {
            Source::Topic(t) => Some(t.as_str()),
            _ => None,
        },
        hint: None,
    };
    let g = cards::generate(&mut db, &subject, models, &scope, &opts, &mut |s| {
        on_step(match s {
            cards::Step::Draft => "draft",
            cards::Step::Critique => "critique",
            cards::Step::Revise => "revise",
        })
    });
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let g = g?;
    Ok(Made {
        count: g.cards.len(),
        ids: g.cards.iter().map(|c| c.id.clone()).collect(),
        dropped: g.dropped,
        fixed: g.problems.len(),
        model,
        usage,
    })
}

/// Ergebnis der KI-Themensuche (#129).
#[derive(Debug, Clone, PartialEq)]
pub struct SpotsMade {
    pub recommendations: usize,
    pub gaps: usize,
    pub dropped: Vec<String>,
    pub fixed: usize,
    pub model: String,
    pub usage: RunUsage,
}

/// Sucht die besten Lernstellen für eine Arbeit und speichert sie (ersetzt frühere Ergebnisse
/// der gesuchten Themen). `only_topic`: nur dieses Thema neu suchen („Mehr dazu suchen“).
pub fn find_study_spots(
    data_dir: &Path,
    assessment_id: &str,
    only_topic: Option<&str>,
    ai: Option<ProviderChoice>,
    on_step: OnStep,
) -> Result<SpotsMade> {
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let a = db
        .assessment_get(assessment_id)?
        .ok_or_else(|| Error::NotFound("Arbeit".into()))?;
    let subject = subject_of(&db, &a.subject_id)?;
    let topics: Vec<String> = match only_topic {
        Some(t) => vec![a
            .topics
            .iter()
            .find(|x| x.eq_ignore_ascii_case(t.trim()))
            .cloned()
            .ok_or_else(|| Error::InvalidInput(format!("„{t}“ gehört nicht zu dieser Arbeit")))?],
        None => a.topics.clone(),
    };
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Task, true, ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    let embedder = cfg.embedder()?;
    rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
    let found = crate::studyplan::search(
        &db,
        &subject,
        models,
        &embedder,
        &topics,
        &a.notes,
        &mut |s| {
            on_step(match s {
                crate::studyplan::Step::Draft => "draft",
                crate::studyplan::Step::Critique => "critique",
                crate::studyplan::Step::Revise => "revise",
            })
        },
    );
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let found = found?;
    db.topic_hits_replace(
        assessment_id,
        &topics,
        &found.recommendations,
        &found.gaps,
        &model,
    )?;
    Ok(SpotsMade {
        recommendations: found.recommendations.len(),
        gaps: found.gaps.len(),
        dropped: found.dropped,
        fixed: found.problems.len(),
        model,
        usage,
    })
}

/// Erzeugt zu einem vorhandenen Lernzettel einen neuen aus denselben Quellen, mit einer anderen KI
/// (#142). Der alte bleibt bestehen, bis er bewusst gelöscht wird; `ids` enthält den neuen.
pub fn regenerate_sheet(
    data_dir: &Path,
    sheet_id: &str,
    ai: Option<ProviderChoice>,
    on_step: OnStep,
) -> Result<Made> {
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let old = db
        .get_study_sheet(sheet_id)?
        .ok_or_else(|| Error::NotFound("Lernzettel".into()))?;
    let subject = subject_of(&db, &old.subject_id)?;
    let mut chunk_ids: Vec<String> = Vec::new();
    for s in &old.sections {
        for c in &s.source_chunk_ids {
            if !chunk_ids.contains(c) {
                chunk_ids.push(c.clone());
            }
        }
    }
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Sheet, true, ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    let g = sheet::generate_styled(
        &mut db,
        &subject,
        models,
        &Scope::Chunks {
            chunk_ids: &chunk_ids,
        },
        Some(old.title.as_str()),
        Length::Normal,
        Style::Standard,
        true,
        &mut |s| {
            on_step(match s {
                sheet::Step::Draft => "draft",
                sheet::Step::Critique => "critique",
                sheet::Step::Revise => "revise",
            })
        },
    );
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let g = g?;
    Ok(Made {
        count: g.sheet.sections.len(),
        ids: vec![g.sheet.id.clone()],
        dropped: g.dropped,
        fixed: g.problems.len(),
        model,
        usage,
    })
}

/// Welche KI als „zweite Meinung“ taugt, wenn `ai` (sonst der Standard für `purpose`) die erste ist (#137).
/// Zur lokalen KI kommt eine Cloud-KI, zur Cloud-KI die lokale; nur eingerichtete Anbieter zählen.
pub fn second_opinion_partner(
    data_dir: &Path,
    purpose: Purpose,
    ai: Option<ProviderChoice>,
) -> Result<Option<PurposeAi>> {
    let cfg = AiConfig::load(data_dir)?;
    let first = cfg.choice_for(purpose, ai);
    let first_is_local = match provider_status(data_dir, first.id())?.local {
        Some(l) => l,
        None => first == ProviderChoice::Ollama,
    };
    let ready = |c: ProviderChoice| cfg.build(c, &KeyringStore).is_ok();
    match crate::opinion::partner_choice(first, first_is_local, &ready) {
        Some(c) => Ok(Some(provider_status(data_dir, c.id())?)),
        None => Ok(None),
    }
}

/// Eine andere KI prüft einen vorhandenen Lernzettel gegen seine Quellen (#137). Ändert nichts.
pub fn critique_sheet(
    data_dir: &Path,
    sheet_id: &str,
    ai: Option<ProviderChoice>,
) -> Result<(Vec<String>, String)> {
    let db = Db::open(&paths::db_path(data_dir))?;
    let sheet = db
        .get_study_sheet(sheet_id)?
        .ok_or_else(|| Error::NotFound("Lernzettel".into()))?;
    let subject = subject_of(&db, &sheet.subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let choice = cfg.choice_for(Purpose::Critic, ai);
    let critic: Box<dyn LlmProvider> = Box::new(Metered::new(
        cfg.build(choice, &KeyringStore)?,
        choice.id(),
        "critic",
        &log,
    ));
    crate::llm::ensure_allowed(&db, &subject, critic.as_ref())?;
    let name = critic.name();
    let result = sheet::review(&db, &subject, critic.as_ref(), &sheet);
    log.flush(&db)?;
    Ok((result?, name))
}

/// Ergebnis einer Probearbeit (#140).
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeMade {
    pub exam_id: String,
    pub title: String,
    pub questions: usize,
    pub dropped: Vec<String>,
    pub fixed: usize,
    pub time_limit_minutes: Option<i64>,
    pub model: String,
    pub usage: RunUsage,
}

/// Erzeugt aus den Themen einer Arbeit eine Probearbeit (Übungsblatt mit Zeitlimit).
pub fn make_probe(
    data_dir: &Path,
    assessment_id: &str,
    opts: &crate::probe::ProbeOptions,
    ai: Option<ProviderChoice>,
    on_step: OnStep,
) -> Result<ProbeMade> {
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let a = db
        .assessment_get(assessment_id)?
        .ok_or_else(|| Error::NotFound("Arbeit".into()))?;
    let subject = subject_of(&db, &a.subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Task, opts.critic, ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    // Embeddings nur, wenn es weder Lernstellen noch Foto-Material gibt.
    let needs_search =
        db.topic_hits_list(&a.id)?.is_empty() && db.assessment_items(&a.id)?.is_empty();
    let embedder;
    let emb: Option<&dyn crate::llm::Embedder> = if needs_search {
        embedder = cfg.embedder()?;
        rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
        Some(&embedder)
    } else {
        None
    };
    let g = crate::probe::generate(&mut db, &subject, &a, models, emb, opts, &mut |s| {
        on_step(match s {
            crate::exercise::Step::Draft => "draft",
            crate::exercise::Step::Critique => "critique",
            crate::exercise::Step::Revise => "revise",
        })
    });
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let g = g?;
    Ok(ProbeMade {
        exam_id: g.exam.id.clone(),
        title: g.exam.title.clone(),
        questions: g.questions.len(),
        dropped: g.dropped,
        fixed: g.problems.len(),
        time_limit_minutes: g.exam.time_limit_minutes,
        model,
        usage,
    })
}

/// Wie ein Übungsblatt aus dem Fach-Chat heraus erzeugt werden soll (#175).
#[derive(Debug, Clone)]
pub struct ExamRequest {
    /// 1 bis [`crate::exercise::MAX_COUNT`]
    pub count: usize,
    pub types: Vec<crate::model::QuestionType>,
    pub difficulty: crate::model::Difficulty,
    /// Zeitlimit in Minuten, `None` = ohne.
    pub time_limit_minutes: Option<i64>,
    /// KI nur für diesen Lauf; sonst gilt die Einstellung für Aufgaben.
    pub ai: Option<ProviderChoice>,
    /// Titel des Blatts; `None` = Titel vom Modell.
    pub title: Option<String>,
}

/// Erzeugt ein Übungsblatt („Arbeit“) aus einem Fach, Material oder Thema, ohne dass es eine
/// eingetragene Arbeit geben muss (#175). Jede Aufgabe hat eine Quelle.
pub fn make_exam(
    data_dir: &Path,
    subject_id: &str,
    source: &Source,
    req: &ExamRequest,
    on_step: OnStep,
) -> Result<ProbeMade> {
    if let Some(m) = req.time_limit_minutes {
        if !(1..=600).contains(&m) {
            return Err(Error::InvalidInput(
                "Das Zeitlimit muss zwischen 1 und 600 Minuten liegen.".into(),
            ));
        }
    }
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let subject = subject_of(&db, subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Task, true, req.ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    let embedder;
    let scope = match (plain_scope(source), source) {
        (Some(scope), _) => scope,
        (None, Source::Topic(t)) => {
            embedder = cfg.embedder()?;
            rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
            Scope::Topic {
                topic: t,
                embedder: &embedder,
                k: 12,
            }
        }
        (None, _) => unreachable!("nur Thema hat keinen einfachen Bereich"),
    };
    let sources = sheet::collect_sources(&db, &subject, &scope)?;
    let opts = crate::exercise::Options {
        count: req.count,
        types: req.types.clone(),
        difficulty: req.difficulty,
        critic: true,
        focus: match source {
            Source::Topic(t) => Some(t.as_str()),
            _ => None,
        },
    };
    let extra = crate::exercise::Extra {
        instructions: None,
        time_limit_minutes: req.time_limit_minutes,
        derived_from_item_id: None,
    };
    if let Scope::Topic { embedder, .. } = &scope {
        crate::llm::ensure_locality(&db, &subject, embedder.locality())?;
    }
    let g = crate::exercise::generate_from_sources(
        &mut db,
        &subject,
        models,
        sources,
        &opts,
        &extra,
        &mut |s| {
            on_step(match s {
                crate::exercise::Step::Draft => "draft",
                crate::exercise::Step::Critique => "critique",
                crate::exercise::Step::Revise => "revise",
            })
        },
    );
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let mut g = g?;
    if let Some(t) = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        db.set_exam_title(&g.exam.id, t)?;
        g.exam.title = t.to_string();
    }
    Ok(ProbeMade {
        exam_id: g.exam.id.clone(),
        title: g.exam.title.clone(),
        questions: g.questions.len(),
        dropped: g.dropped,
        fixed: g.problems.len(),
        time_limit_minutes: g.exam.time_limit_minutes,
        model,
        usage,
    })
}

/// Ergebnis der Gegenprüfung eines Übungsblatts (#175).
#[derive(Debug, Clone, PartialEq)]
pub struct CrossChecked {
    pub checks: Vec<crate::crosscheck::QuestionCheck>,
    /// Anzeigename der prüfenden KI.
    pub model: String,
    /// `Some(true)` = lokal, `Some(false)` = Cloud.
    pub local: bool,
    pub usage: RunUsage,
}

/// Eine zweite KI löst jede Aufgabe des Übungsblatts selbst und vergleicht (#175). `ai` ist die
/// prüfende KI; sonst gilt die Einstellung „Kritiker“. Es wird nichts verändert.
pub fn crosscheck_exam(
    data_dir: &Path,
    exam_id: &str,
    ai: Option<ProviderChoice>,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<CrossChecked> {
    let db = Db::open(&paths::db_path(data_dir))?;
    let exam = db
        .get_exam(exam_id)?
        .ok_or_else(|| Error::NotFound("Prüfung".into()))?;
    let subject_id = exam
        .subject_ids
        .first()
        .ok_or_else(|| Error::NotFound("Fach".into()))?;
    let subject = subject_of(&db, subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let choice = cfg.choice_for(Purpose::Critic, ai);
    let checker: Box<dyn LlmProvider> = Box::new(Metered::new(
        cfg.build(choice, &KeyringStore)?,
        choice.id(),
        "critic",
        &log,
    ));
    crate::llm::ensure_allowed(&db, &subject, checker.as_ref())?;
    let model = checker.name();
    let local = checker.locality() == crate::llm::Locality::Local;
    let checks = crate::crosscheck::crosscheck_exam(&db, checker.as_ref(), exam_id, on_progress);
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    Ok(CrossChecked {
        checks: checks?,
        model,
        local,
        usage,
    })
}

/// Erzeugt einen Lernzettel. `style`: `standard`, `glossary`, `cheatsheet`,
/// `mindmap`, `comparison`, `beginner`; `length`: `short`, `normal`, `long`.
pub fn make_sheet(
    data_dir: &Path,
    subject_id: &str,
    source: &Source,
    style: &str,
    length: &str,
    ai: Option<ProviderChoice>,
    on_step: OnStep,
) -> Result<Made> {
    let style = match style {
        "standard" => Style::Standard,
        "glossary" => Style::Glossary,
        "cheatsheet" => Style::CheatSheet,
        "mindmap" => Style::Mindmap,
        "comparison" => Style::Comparison,
        "beginner" => Style::Beginner,
        other => return Err(Error::InvalidInput(format!("unbekanntes Format „{other}“"))),
    };
    let length = match length {
        "short" => Length::Short,
        "normal" => Length::Normal,
        "long" => Length::Long,
        other => return Err(Error::InvalidInput(format!("unbekannte Länge „{other}“"))),
    };
    let mut db = Db::open(&paths::db_path(data_dir))?;
    let subject = subject_of(&db, subject_id)?;
    let cfg = AiConfig::load(data_dir)?;
    let log = UsageLog::new();
    let (main, critic) = generator(&cfg, Purpose::Sheet, true, ai, &log)?;
    let model = main.name();
    let models = Models::with_critic(main.as_ref(), critic.as_deref());
    let embedder;
    let scope = match (plain_scope(source), source) {
        (Some(scope), _) => scope,
        (None, Source::Topic(t)) => {
            embedder = cfg.embedder()?;
            rag::index_subject(&mut db, &subject, &embedder, false, &mut |_, _| {})?;
            Scope::Topic {
                topic: t,
                embedder: &embedder,
                k: 12,
            }
        }
        (None, _) => unreachable!("nur Thema hat keinen einfachen Bereich"),
    };
    let focus = match source {
        Source::Topic(t) => Some(t.as_str()),
        _ => None,
    };
    let g = sheet::generate_styled(
        &mut db,
        &subject,
        models,
        &scope,
        focus,
        length,
        style,
        true,
        &mut |s| {
            on_step(match s {
                sheet::Step::Draft => "draft",
                sheet::Step::Critique => "critique",
                sheet::Step::Revise => "revise",
            })
        },
    );
    let usage = run_usage(&cfg, &log);
    log.flush(&db)?;
    let g = g?;
    Ok(Made {
        count: g.sheet.sections.len(),
        ids: vec![g.sheet.id.clone()],
        dropped: g.dropped,
        fixed: g.problems.len(),
        model,
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lb_assist_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn status_without_setup_says_what_is_missing() {
        let dir = temp_dir();
        let s = ai_status(&dir).unwrap();
        assert!(!s.ready);
        assert!(s.problem.is_some());
        assert!(!s.embedder_ready);
        assert_eq!(s.providers.iter().filter(|p| p.active).count(), 1);
        assert_eq!(s.providers.len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn provider_choice_is_saved_and_validated() {
        let dir = temp_dir();
        assert!(set_provider(&dir, "quatsch").is_err());
        set_provider(&dir, "claude-code").unwrap();
        let s = ai_status(&dir).unwrap();
        assert!(s
            .providers
            .iter()
            .any(|p| p.id == "claude-code" && p.active));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn provider_status_names_a_specific_provider() {
        let dir = temp_dir();
        assert!(provider_status(&dir, "quatsch").is_err());
        let p = provider_status(&dir, "ollama").unwrap();
        assert_eq!(p.provider_id, "ollama");
        assert!(!p.ready, "ohne Modell nicht startklar");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_lists_the_ai_for_each_purpose() {
        let dir = temp_dir();
        let mut cfg = AiConfig::load(&dir).unwrap();
        cfg.tasks
            .set(Purpose::Sheet, Some(ProviderChoice::ClaudeCode));
        cfg.save(&dir).unwrap();
        let s = ai_status(&dir).unwrap();
        let ids: Vec<_> = s.purposes.iter().map(|p| p.purpose).collect();
        assert_eq!(ids, ["chat", "sheet", "task", "critic"]);
        let sheet = s.purposes.iter().find(|p| p.purpose == "sheet").unwrap();
        assert_eq!(sheet.provider_id, "claude-code");
        assert!(sheet.custom);
        let chat = s.purposes.iter().find(|p| p.purpose == "chat").unwrap();
        assert_eq!(chat.provider_id, "ollama");
        assert!(!chat.custom);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Fach mit einem Material aus `n` synthetischen Chunks à `len` Zeichen.
    fn subject_with_chunks(dir: &std::path::Path, n: usize, len: usize) -> (String, String) {
        use crate::db::{NewChunk, NewItem};
        use crate::model::{ItemKind, Source as SourceRow, SourceType};
        let mut db = Db::open(&paths::db_path(dir)).unwrap();
        db.upsert_source(&SourceRow {
            id: "src_t".into(),
            source_type: SourceType::Upload,
            base_url: None,
            name: "synthetisch".into(),
        })
        .unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let item = db
            .upsert_item(&NewItem {
                subject_id: s.id.clone(),
                source_id: "src_t".into(),
                remote_id: "r1".into(),
                kind: ItemKind::File,
                title: "Test.pdf".into(),
                section: None,
                mime: None,
                content_hash: None,
                remote_modified: None,
                url: None,
            })
            .unwrap();
        let chunks: Vec<_> = (0..n)
            .map(|_| NewChunk {
                text: "a".repeat(len),
                page_from: None,
                page_to: None,
            })
            .collect();
        db.replace_chunks(&item.id, &chunks).unwrap();
        (s.id, item.id)
    }

    #[test]
    fn estimate_counts_material_and_flags_too_much() {
        let dir = temp_dir();
        let (subject, item) = subject_with_chunks(&dir, 10, 400);
        let e = estimate(&dir, &subject, &Source::Item(item.clone()), "task", None).unwrap();
        assert_eq!((e.chunks, e.chars, e.approx_tokens), (10, 4000, 1000));
        assert!(e.blocker.is_none() && !e.approximate);
        // Ollama ohne Modell: nicht bereit, aber die Schätzung kommt trotzdem.
        assert!(!e.ready && e.input_cost.is_none());
        // Thema: höchstens 12 Chunks, Größe aus dem Durchschnitt.
        let t = estimate(&dir, &subject, &Source::Topic("x".into()), "sheet", None).unwrap();
        assert_eq!((t.chunks, t.chars, t.approximate), (10, 4000, true));
        assert!(estimate(&dir, &subject, &Source::Subject, "kaputt", None).is_err());
        let _ = std::fs::remove_dir_all(&dir);

        let dir = temp_dir();
        let (subject, _) = subject_with_chunks(&dir, 100, 400);
        let big = estimate(&dir, &subject, &Source::Subject, "task", None).unwrap();
        assert!(big.blocker.unwrap().contains("zu viel Material"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_usage_sums_calls_and_prices_only_known_cloud_models() {
        use crate::llm::usage::{Price, UsageEntry};
        use crate::llm::Usage;
        let mut cfg = AiConfig::default();
        cfg.prices.push(Price {
            model: "wolke".into(),
            input_per_mtok: 3.0,
            output_per_mtok: 15.0,
            currency: "EUR".into(),
        });
        let entry = |model: &str, cloud: bool| UsageEntry {
            provider: "x".into(),
            model: model.into(),
            purpose: "task".into(),
            usage: Usage {
                input_tokens: 1_000_000,
                output_tokens: 100_000,
            },
            cloud,
        };
        let log = UsageLog::new();
        log.push(entry("lokal", false));
        log.push(entry("wolke", true));
        let u = run_usage(&cfg, &log);
        assert_eq!(
            (u.calls, u.input_tokens, u.cloud, u.unpriced),
            (2, 2_000_000, true, false)
        );
        let (cost, cur) = u.cost.unwrap();
        assert!((cost - 4.5).abs() < 1e-9 && cur == "EUR");
        log.push(entry("unbekannt", true));
        assert!(run_usage(&cfg, &log).unpriced);
        // Nur lokal: keine Kosten, keine Cloud.
        let local = UsageLog::new();
        local.push(entry("lokal", false));
        let u = run_usage(&cfg, &local);
        assert!(!u.cloud && u.cost.is_none() && !u.unpriced);
    }

    #[test]
    fn input_cost_uses_the_price_table() {
        let prices = vec![crate::llm::usage::Price {
            model: "test-modell".into(),
            input_per_mtok: 3.0,
            output_per_mtok: 15.0,
            currency: "EUR".into(),
        }];
        let (lo, hi, cur) = input_cost_range(&prices, "TEST-modell", 1000, 2, 3).unwrap();
        assert!((lo - 0.006).abs() < 1e-9 && (hi - 0.009).abs() < 1e-9 && cur == "EUR");
        assert!(input_cost_range(&prices, "anderes", 1000, 2, 3).is_none());
    }

    #[test]
    fn cloud_permission_roundtrip() {
        let dir = temp_dir();
        let db = Db::open(&paths::db_path(&dir)).unwrap();
        let s = db.create_subject("Testfach").unwrap();
        assert!(set_cloud(&dir, "gibt-es-nicht", true).is_err());
        set_cloud(&dir, &s.id, true).unwrap();
        assert!(ai_status(&dir).unwrap().subjects[0].cloud_allowed);
        set_cloud(&dir, &s.id, false).unwrap();
        assert!(!ai_status(&dir).unwrap().subjects[0].cloud_allowed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chat_without_question_or_setup_fails_friendly() {
        let dir = temp_dir();
        assert!(ask_subject(&dir, "x", "  ", &[], None).is_err());
        let db = Db::open(&paths::db_path(&dir)).unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let e = ask_subject(&dir, &s.id, "Was ist X?", &[], None).unwrap_err();
        assert!(e.to_string().contains("Embedding"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generating_without_ai_setup_fails_friendly_and_validates_input() {
        let dir = temp_dir();
        let db = Db::open(&paths::db_path(&dir)).unwrap();
        let s = db.create_subject("Testfach").unwrap();
        let e = make_cards(
            &dir,
            &s.id,
            &Source::Subject,
            &CardRequest {
                count: 5,
                ..Default::default()
            },
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.to_string().contains("Modell"), "{e}");
        assert!(make_cards(
            &dir,
            "gibt-es-nicht",
            &Source::Subject,
            &CardRequest::default(),
            &mut |_| {}
        )
        .is_err());
        assert!(make_sheet(
            &dir,
            &s.id,
            &Source::Subject,
            "quatsch",
            "short",
            None,
            &mut |_| {}
        )
        .is_err());
        assert!(make_sheet(
            &dir,
            &s.id,
            &Source::Subject,
            "standard",
            "riesig",
            None,
            &mut |_| {}
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_is_trimmed() {
        let h: Vec<(bool, String)> = (0..20).map(|i| (i % 2 == 0, format!("{i}"))).collect();
        assert_eq!(to_messages(&h).len(), HISTORY_TURNS * 2);
        assert_eq!(to_messages(&h).last().unwrap().content, "19");
    }
}
