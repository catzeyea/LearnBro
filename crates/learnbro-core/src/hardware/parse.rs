//! Parser für die Ausgaben der Hardware-Quellen (getrennt, damit testbar).

use super::Gpu;

/// `MemTotal:   16318420 kB` → MB.
pub fn meminfo_total_mb(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024)
}

/// Zeilen `Name, MiB` aus `nvidia-smi --format=csv,noheader,nounits`.
pub fn nvidia_smi(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|l| {
            let (name, mem) = l.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().to_string(),
                vram_mb: mem.trim().parse().ok()?,
            })
        })
        .collect()
}

/// AMD-Karte aus den sysfs-Dateien `vendor` (`0x1002`) und `mem_info_vram_total` (Bytes).
pub fn amd_gpu(vendor: &str, vram_total: &str) -> Option<Gpu> {
    if !vendor.trim().eq_ignore_ascii_case("0x1002") {
        return None;
    }
    let bytes: u64 = vram_total.trim().parse().ok()?;
    Some(Gpu {
        name: "AMD-Grafikkarte".into(),
        vram_mb: bytes / (1024 * 1024),
    })
}
