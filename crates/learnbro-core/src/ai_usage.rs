//! KI-Verwaltung für die Einstellungen (#103): KI je Aufgabe wählen, Verbrauch und Kosten
//! ansehen, Preise pflegen. Dieselbe Logik wie `learnbro ai use`, `ai usage` und `ai price`.
//!
//! Preise pflegt der Nutzer selbst (je 1 Mio. Token, laut Preisliste des Anbieters); LearnBro
//! liefert keine eingebaute Preisliste, weil sie veraltet.

use std::path::Path;

use crate::assistant::parse_provider;
use crate::db::Db;
use crate::error::{Error, Result};
use crate::llm::config::{AiConfig, Purpose};
use crate::llm::usage::{find_price, month_start, Price};
use crate::moodle::token_store::KeyringStore;
use crate::paths;

/// Wählt die KI für eine Aufgabe (`chat`, `sheet`, `task`, `critic`); `None` = Standard
/// (bei `critic`: dieselbe KI wie der Schreiber). Der Anbieter muss einsatzbereit sein.
pub fn set_task_provider(data_dir: &Path, purpose: &str, provider: Option<&str>) -> Result<()> {
    let purpose = Purpose::ALL
        .iter()
        .copied()
        .find(|p| p.id() == purpose)
        .ok_or_else(|| Error::InvalidInput(format!("unbekannte Aufgabe „{purpose}“")))?;
    let mut cfg = AiConfig::load(data_dir)?;
    let choice = match provider.filter(|p| !p.is_empty()) {
        Some(id) => {
            let c = parse_provider(id)?;
            cfg.build(c, &KeyringStore)?;
            Some(c)
        }
        None => None,
    };
    cfg.tasks.set(purpose, choice);
    cfg.save(data_dir)
}

/// Eine Zeile der Verbrauchstabelle.
#[derive(Debug, Clone, PartialEq)]
pub struct UsageLine {
    pub provider: String,
    pub model: String,
    pub cloud: bool,
    pub calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Kosten laut Preistabelle (nur Cloud mit hinterlegtem Preis).
    pub cost: Option<f64>,
    pub currency: Option<String>,
    /// Cloud-Zeile ohne Preis.
    pub missing_price: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsageReport {
    /// Zeitraum: laufender Monat (UTC) oder gesamt.
    pub month: bool,
    pub lines: Vec<UsageLine>,
    /// Summen je Währung (nur Zeilen mit Preis).
    pub totals: Vec<(String, f64)>,
    pub prices: Vec<Price>,
}

/// Verbrauch und geschätzte Kosten. `now`: Unix-Sekunden (für den Monatsanfang).
pub fn usage_report(data_dir: &Path, month: bool, now: i64) -> Result<UsageReport> {
    let db = Db::open(&paths::db_path(data_dir))?;
    let cfg = AiConfig::load(data_dir)?;
    let rows = db.usage_summary(month.then(|| month_start(now)))?;
    let mut totals: Vec<(String, f64)> = Vec::new();
    let mut lines = Vec::new();
    for r in rows {
        let price = if r.cloud {
            find_price(&cfg.prices, &r.model)
        } else {
            None
        };
        let cost = price.map(|p| p.cost(&r));
        if let (Some(c), Some(p)) = (cost, price) {
            match totals.iter_mut().find(|t| t.0 == p.currency) {
                Some(t) => t.1 += c,
                None => totals.push((p.currency.clone(), c)),
            }
        }
        lines.push(UsageLine {
            missing_price: r.cloud && price.is_none(),
            currency: price.map(|p| p.currency.clone()),
            cost,
            provider: r.provider,
            model: r.model,
            cloud: r.cloud,
            calls: r.calls,
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
        });
    }
    Ok(UsageReport {
        month,
        lines,
        totals,
        prices: cfg.prices,
    })
}

/// Preis für ein Modell setzen oder ersetzen (je 1 Mio. Token).
pub fn set_price(
    data_dir: &Path,
    model: &str,
    input_per_mtok: f64,
    output_per_mtok: f64,
    currency: &str,
) -> Result<()> {
    let model = model.trim();
    let currency = currency.trim().to_uppercase();
    if model.is_empty() {
        return Err(Error::InvalidInput("Bitte ein Modell angeben.".into()));
    }
    if currency.is_empty() || currency.len() > 5 {
        return Err(Error::InvalidInput(
            "Bitte eine Währung angeben, z. B. EUR oder USD.".into(),
        ));
    }
    let ok = |v: f64| v.is_finite() && v >= 0.0;
    if !(ok(input_per_mtok) && ok(output_per_mtok)) {
        return Err(Error::InvalidInput(
            "Preise müssen Zahlen ab 0 sein.".into(),
        ));
    }
    let mut cfg = AiConfig::load(data_dir)?;
    cfg.prices.retain(|p| p.model != model);
    cfg.prices.push(Price {
        model: model.to_string(),
        input_per_mtok,
        output_per_mtok,
        currency,
    });
    cfg.save(data_dir)
}

/// Preis eines Modells entfernen.
pub fn remove_price(data_dir: &Path, model: &str) -> Result<()> {
    let mut cfg = AiConfig::load(data_dir)?;
    let n = cfg.prices.len();
    cfg.prices.retain(|p| p.model != model.trim());
    if cfg.prices.len() == n {
        return Err(Error::NotFound(format!("Preis für „{}“", model.trim())));
    }
    cfg.save(data_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::usage::UsageEntry;
    use crate::llm::Usage;

    fn temp_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lb_aiusage_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn entry(model: &str, cloud: bool) -> UsageEntry {
        UsageEntry {
            provider: if cloud { "claude" } else { "ollama" }.into(),
            model: model.into(),
            purpose: "task".into(),
            usage: Usage {
                input_tokens: 1_000_000,
                output_tokens: 200_000,
            },
            cloud,
        }
    }

    #[test]
    fn task_provider_is_validated_and_can_be_reset() {
        let dir = temp_dir();
        assert!(set_task_provider(&dir, "quatsch", None).is_err());
        assert!(set_task_provider(&dir, "sheet", Some("quatsch")).is_err());
        // Ollama ohne Modell ist nicht einsatzbereit: wird abgelehnt.
        assert!(set_task_provider(&dir, "sheet", Some("ollama")).is_err());
        let mut cfg = AiConfig::load(&dir).unwrap();
        cfg.ollama.model = Some("synth".into());
        cfg.save(&dir).unwrap();
        set_task_provider(&dir, "sheet", Some("ollama")).unwrap();
        assert!(AiConfig::load(&dir).unwrap().tasks.sheet.is_some());
        set_task_provider(&dir, "sheet", Some("")).unwrap();
        assert!(AiConfig::load(&dir).unwrap().tasks.sheet.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn usage_report_prices_cloud_lines_only_and_flags_missing_prices() {
        let dir = temp_dir();
        let db = Db::open(&paths::db_path(&dir)).unwrap();
        db.record_usage(&entry("lokal-modell", false)).unwrap();
        db.record_usage(&entry("wolke-a", true)).unwrap();
        db.record_usage(&entry("wolke-b", true)).unwrap();
        set_price(&dir, "wolke-a", 3.0, 15.0, "eur").unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let r = usage_report(&dir, true, now).unwrap();
        assert_eq!(r.lines.len(), 3);
        let a = r.lines.iter().find(|l| l.model == "wolke-a").unwrap();
        assert!((a.cost.unwrap() - 6.0).abs() < 1e-9 && a.currency.as_deref() == Some("EUR"));
        assert!(
            r.lines
                .iter()
                .find(|l| l.model == "wolke-b")
                .unwrap()
                .missing_price
        );
        let local = r.lines.iter().find(|l| l.model == "lokal-modell").unwrap();
        assert!(local.cost.is_none() && !local.missing_price);
        assert_eq!(r.totals.len(), 1);
        assert!((r.totals[0].1 - 6.0).abs() < 1e-9);
        // Aus Sicht eines späteren Monats zählen die Einträge nicht mehr zum „laufenden Monat“, aber zu „gesamt“.
        let later = now + 86_400 * 400;
        assert_eq!(usage_report(&dir, true, later).unwrap().lines.len(), 0);
        assert_eq!(usage_report(&dir, false, later).unwrap().lines.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prices_are_validated_replaced_and_removed() {
        let dir = temp_dir();
        assert!(set_price(&dir, " ", 1.0, 1.0, "EUR").is_err());
        assert!(set_price(&dir, "m", -1.0, 1.0, "EUR").is_err());
        assert!(set_price(&dir, "m", f64::NAN, 1.0, "EUR").is_err());
        assert!(set_price(&dir, "m", 1.0, 1.0, "").is_err());
        set_price(&dir, "m", 1.0, 2.0, "usd").unwrap();
        set_price(&dir, "m", 3.0, 4.0, "usd").unwrap();
        let cfg = AiConfig::load(&dir).unwrap();
        assert_eq!(cfg.prices.len(), 1);
        assert_eq!(cfg.prices[0].input_per_mtok, 3.0);
        remove_price(&dir, "m").unwrap();
        assert!(remove_price(&dir, "m").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
