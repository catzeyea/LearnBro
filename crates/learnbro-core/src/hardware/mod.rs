//! Hardware-Check und Modellempfehlung (#15).
//!
//! Gelesen wird unter Linux:
//! - RAM und Threads: `/proc/meminfo` (`MemTotal`, in kB) und `/proc/cpuinfo`.
//! - NVIDIA: `nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits`
//!   (VRAM in MiB), https://docs.nvidia.com/deploy/nvidia-smi/
//! - AMD: `/sys/class/drm/card*/device/mem_info_vram_total` (Bytes, Treiber
//!   amdgpu, https://docs.kernel.org/gpu/amdgpu/driver-misc.html) und die PCI-Vendor-ID
//!   `0x1002`. Den Produktnamen liefert das sysfs nicht zuverlässig, daher steht
//!   dort „AMD-Grafikkarte“.
//!
//! Auf anderen Systemen oder ohne diese Quellen bleibt das Feld leer; mit
//! `--vram`/`--ram` lässt sich der Wert von Hand angeben.
//!
//! Die Empfehlung ist eine Faustregel, kein Benchmark: Modellgrößen stammen
//! von den Ollama-Modellseiten (Download-Größe der Standard-Quantisierung,
//! Stand Dez. 2026: https://ollama.com/library/qwen3,
//! https://ollama.com/library/gpt-oss). Dazu kommt ein Aufschlag für Kontext
//! und Laufzeit ([`OVERHEAD`]), der **geschätzt** ist.

pub mod parse;

use std::path::Path;
use std::process::Command;

/// Eine Grafikkarte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub name: String,
    pub vram_mb: u64,
}

/// Erkannte Hardware.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hardware {
    pub ram_mb: Option<u64>,
    pub threads: Option<usize>,
    pub gpus: Vec<Gpu>,
}

impl Hardware {
    /// VRAM der größten Karte (Modelle werden hier nicht auf mehrere Karten verteilt).
    pub fn best_vram_mb(&self) -> Option<u64> {
        self.gpus.iter().map(|g| g.vram_mb).max()
    }
}

/// Liest die Hardware dieses Rechners (Linux). Fehlende Quellen bleiben leer.
pub fn detect() -> Hardware {
    let mut hw = Hardware::default();
    if let Ok(t) = std::fs::read_to_string("/proc/meminfo") {
        hw.ram_mb = parse::meminfo_total_mb(&t);
    }
    hw.threads = std::thread::available_parallelism().ok().map(|n| n.get());
    if let Ok(out) = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
    {
        if out.status.success() {
            hw.gpus
                .extend(parse::nvidia_smi(&String::from_utf8_lossy(&out.stdout)));
        }
    }
    if hw.gpus.is_empty() {
        hw.gpus.extend(amd_from_sysfs(Path::new("/sys/class/drm")));
    }
    hw
}

fn amd_from_sysfs(drm: &Path) -> Vec<Gpu> {
    let mut gpus = Vec::new();
    let Ok(entries) = std::fs::read_dir(drm) else {
        return gpus;
    };
    let mut cards: Vec<_> = entries
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("card") && n[4..].chars().all(|c| c.is_ascii_digit())
        })
        .collect();
    cards.sort_by_key(|e| e.file_name());
    for e in cards {
        let dev = e.path().join("device");
        let vendor = std::fs::read_to_string(dev.join("vendor")).unwrap_or_default();
        let vram = std::fs::read_to_string(dev.join("mem_info_vram_total")).unwrap_or_default();
        if let Some(g) = parse::amd_gpu(&vendor, &vram) {
            gpus.push(g);
        }
    }
    gpus
}

/// Ein Modell, das Ollama anbietet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub tag: &'static str,
    /// Download-Größe in GB laut Ollama-Modellseite.
    pub size_gb: f64,
}

/// Kandidaten, aufsteigend nach Größe (Quelle im Modulkopf).
pub const CANDIDATES: &[Candidate] = &[
    Candidate {
        tag: "qwen3:4b",
        size_gb: 2.5,
    },
    Candidate {
        tag: "qwen3:8b",
        size_gb: 5.2,
    },
    Candidate {
        tag: "qwen3:14b",
        size_gb: 9.3,
    },
    Candidate {
        tag: "gpt-oss:20b",
        size_gb: 14.0,
    },
    Candidate {
        tag: "qwen3:30b",
        size_gb: 19.0,
    },
    Candidate {
        tag: "qwen3:32b",
        size_gb: 20.0,
    },
];

/// Aufschlag auf die Modellgröße für Kontext (KV-Cache) und Laufzeit. Geschätzt.
pub const OVERHEAD: f64 = 1.1;

/// Wo das Modell laufen würde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Passt in den VRAM: schnell.
    Gpu,
    /// Nur im Arbeitsspeicher: läuft, aber deutlich langsamer.
    Cpu,
}

/// Ergebnis der Empfehlung.
#[derive(Debug, Clone, PartialEq)]
pub struct Recommendation {
    /// Empfohlenes Modell, `None` → lieber Cloud-KI.
    pub model: Option<Candidate>,
    pub placement: Option<Placement>,
    /// Begründung in einem Satz.
    pub reason: String,
    /// Alle Modelle, die passen (aufsteigend).
    pub fitting: Vec<Candidate>,
}

fn need_mb(c: &Candidate) -> f64 {
    c.size_gb * 1024.0 * OVERHEAD
}

/// Empfiehlt das größte Modell, das in den VRAM passt. Ohne passende GPU:
/// das größte Modell bis 8B, das mit Aufschlag in den Arbeitsspeicher passt
/// (größere sind auf der CPU zu langsam). Sonst Hinweis auf Cloud-KI.
pub fn recommend(vram_mb: Option<u64>, ram_mb: Option<u64>) -> Recommendation {
    if let Some(v) = vram_mb.filter(|v| *v > 0) {
        let fitting: Vec<Candidate> = CANDIDATES
            .iter()
            .copied()
            .filter(|c| need_mb(c) <= v as f64)
            .collect();
        if let Some(best) = fitting.last().copied() {
            return Recommendation {
                model: Some(best),
                placement: Some(Placement::Gpu),
                reason: format!(
                    "{} ({} GB) passt mit Platz für den Kontext in {:.0} GB VRAM.",
                    best.tag,
                    best.size_gb,
                    v as f64 / 1024.0
                ),
                fitting,
            };
        }
    }
    if let Some(r) = ram_mb.filter(|r| *r > 0) {
        let fitting: Vec<Candidate> = CANDIDATES
            .iter()
            .copied()
            .filter(|c| c.size_gb <= 5.2 && need_mb(c) <= r as f64 * 0.5)
            .collect();
        if let Some(best) = fitting.last().copied() {
            let why = if vram_mb.is_some_and(|v| v > 0) {
                "Die Grafikkarte hat zu wenig VRAM für ein brauchbares Modell"
            } else {
                "Keine passende Grafikkarte erkannt"
            };
            return Recommendation {
                model: Some(best),
                placement: Some(Placement::Cpu),
                reason: format!(
                    "{why}. {} ({} GB) läuft im Arbeitsspeicher ({:.0} GB), aber deutlich langsamer.",
                    best.tag,
                    best.size_gb,
                    r as f64 / 1024.0
                ),
                fitting,
            };
        }
    }
    Recommendation {
        model: None,
        placement: None,
        reason: "Dein Rechner ist für lokale Modelle zu schwach (oder die Hardware wurde nicht \
                 erkannt). Nutze eine Cloud-KI (`learnbro ai setup claude` / `openai`) oder gib \
                 mit --vram/--ram Werte an."
            .into(),
        fitting: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
