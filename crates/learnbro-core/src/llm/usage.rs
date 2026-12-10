//! Verbrauch und Kosten der KI (#48).
//!
//! Jeder Aufruf über [`Metered`] schreibt Anbieter, Modell, Zweck und
//! Token-Zahlen in ein [`UsageLog`]; der Aufrufer speichert es danach mit
//! [`UsageLog::flush`] in die DB (Tabelle `ai_usage`, nur Zähler, keine
//! Inhalte). Das Log ist getrennt von der DB, weil Generatoren die DB
//! exklusiv (`&mut`) brauchen, während sie das Modell aufrufen.
//!
//! Kosten werden erst bei der Anzeige aus einer **vom Nutzer gepflegten**
//! Preistabelle ([`Price`], `ai.json`) berechnet. Es sind keine Preise
//! eingebaut: sie ändern sich und hier gibt es keine verlässliche Quelle.
//! Lokale Aufrufe haben nie Kosten.

use std::cell::RefCell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::{ChatRequest, ChatResponse, LlmProvider, Locality, Usage};
use crate::db::{Db, UsageRow};
use crate::error::Result;

/// Ein gemessener Aufruf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageEntry {
    /// Kurzname des Anbieters, z.B. `ollama`, `claude`.
    pub provider: String,
    pub model: String,
    /// Wofür: `chat`, `sheet`, `task`, `critic`, `ask`.
    pub purpose: String,
    pub usage: Usage,
    /// Geht der Aufruf an einen Anbieter (Cloud)?
    pub cloud: bool,
}

/// Gesammelte Aufrufe, geteilt zwischen allen [`Metered`] eines Befehls.
#[derive(Clone, Default)]
pub struct UsageLog(Rc<RefCell<Vec<UsageEntry>>>);

impl UsageLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, e: UsageEntry) {
        self.0.borrow_mut().push(e);
    }

    pub fn len(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// Alle bisher gesammelten Aufrufe (vor `flush`).
    pub fn entries(&self) -> Vec<UsageEntry> {
        self.0.borrow().clone()
    }

    /// Schreibt alle gesammelten Aufrufe in die DB und leert das Log.
    /// Auch nach einem Fehler aufrufen: der Verbrauch ist trotzdem entstanden.
    pub fn flush(&self, db: &Db) -> Result<usize> {
        let entries: Vec<UsageEntry> = self.0.borrow_mut().drain(..).collect();
        for e in &entries {
            db.record_usage(e)?;
        }
        Ok(entries.len())
    }
}

/// Umhüllt einen Anbieter und zählt den Verbrauch mit.
pub struct Metered {
    inner: Box<dyn LlmProvider>,
    provider: String,
    purpose: String,
    log: UsageLog,
}

impl Metered {
    pub fn new(inner: Box<dyn LlmProvider>, provider: &str, purpose: &str, log: &UsageLog) -> Self {
        Self {
            inner,
            provider: provider.into(),
            purpose: purpose.into(),
            log: log.clone(),
        }
    }

    fn note(&self, r: &ChatResponse) {
        if let Some(usage) = r.usage {
            self.log.push(UsageEntry {
                provider: self.provider.clone(),
                model: r.model.clone(),
                purpose: self.purpose.clone(),
                usage,
                cloud: self.inner.locality() == Locality::Cloud,
            });
        }
    }
}

impl LlmProvider for Metered {
    fn name(&self) -> String {
        self.inner.name()
    }

    fn locality(&self) -> Locality {
        self.inner.locality()
    }

    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse> {
        let r = self.inner.chat(req)?;
        self.note(&r);
        Ok(r)
    }

    fn chat_stream(
        &self,
        req: &ChatRequest,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<ChatResponse> {
        let r = self.inner.chat_stream(req, on_text)?;
        self.note(&r);
        Ok(r)
    }
}

/// Preis eines Modells, vom Nutzer gepflegt (pro Million Token).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Price {
    pub model: String,
    pub input_per_mtok: f64,
    pub output_per_mtok: f64,
    /// Währung nur zur Anzeige, z.B. `EUR` oder `USD`.
    pub currency: String,
}

impl Price {
    /// Kosten für die Tokens einer Zeile. Lokale Zeilen kosten nichts.
    pub fn cost(&self, row: &UsageRow) -> f64 {
        if !row.cloud {
            return 0.0;
        }
        (row.input_tokens as f64 * self.input_per_mtok
            + row.output_tokens as f64 * self.output_per_mtok)
            / 1_000_000.0
    }
}

/// Preis für `model` (genauer Treffer, sonst Groß-/Kleinschreibung egal).
pub fn find_price<'a>(prices: &'a [Price], model: &str) -> Option<&'a Price> {
    prices
        .iter()
        .find(|p| p.model == model)
        .or_else(|| prices.iter().find(|p| p.model.eq_ignore_ascii_case(model)))
}

/// Beginn des Monats (UTC, Unix-Sekunden), in dem `ts` liegt.
pub fn month_start(ts: i64) -> i64 {
    let days = ts.div_euclid(86_400);
    // Tage seit 1970-01-01 → Tag des Monats (Algorithmus nach H. Hinnant,
    // https://howardhinnant.github.io/date_algorithms.html#civil_from_days)
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    (days - (day - 1)) * 86_400
}
