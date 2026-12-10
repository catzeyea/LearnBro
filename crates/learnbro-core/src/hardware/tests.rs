//! Tests mit synthetischen Ausgaben. Keine echte Hardware nötig.

use super::*;

#[test]
fn parses_meminfo_nvidia_and_amd() {
    assert_eq!(
        parse::meminfo_total_mb("MemFree: 1 kB\nMemTotal:       16384000 kB\n"),
        Some(16000)
    );
    assert_eq!(parse::meminfo_total_mb("nichts"), None);
    let gpus = parse::nvidia_smi("NVIDIA GeForce RTX 4070, 12282\nQuadro, T1000, 4096\nmüll\n");
    assert_eq!(gpus.len(), 2);
    assert_eq!(gpus[0].name, "NVIDIA GeForce RTX 4070");
    assert_eq!(gpus[0].vram_mb, 12282);
    assert_eq!(gpus[1].name, "Quadro, T1000");
    // 16 GiB in Bytes
    let amd = parse::amd_gpu("0x1002\n", "17163091968\n").unwrap();
    assert_eq!(amd.vram_mb, 16368);
    assert!(parse::amd_gpu("0x10de", "17163091968").is_none());
    assert!(parse::amd_gpu("0x1002", "kaputt").is_none());
}

#[test]
fn recommends_largest_model_that_fits_vram() {
    // 16 GB VRAM (z.B. RX 9070 XT): gpt-oss:20b braucht 14 GB × 1,1 = 15,4 GB → passt,
    // qwen3:30b (20,9 GB) nicht
    let r = recommend(Some(16368), Some(32000));
    assert_eq!(r.model.unwrap().tag, "gpt-oss:20b");
    assert_eq!(r.placement, Some(Placement::Gpu));
    assert!(r.fitting.iter().all(|c| c.size_gb <= 14.0));
    // 24 GB VRAM: qwen3:32b (22 GB) passt
    assert_eq!(
        recommend(Some(24 * 1024), None).model.unwrap().tag,
        "qwen3:32b"
    );
    // 12 GB: qwen3:14b (10,2 GB)
    assert_eq!(
        recommend(Some(12 * 1024), None).model.unwrap().tag,
        "qwen3:14b"
    );
    // 8 GB VRAM
    assert_eq!(
        recommend(Some(8 * 1024), None).model.unwrap().tag,
        "qwen3:8b"
    );
}

#[test]
fn falls_back_to_cpu_and_then_to_cloud() {
    let r = recommend(None, Some(16 * 1024));
    assert_eq!(r.placement, Some(Placement::Cpu));
    assert_eq!(r.model.unwrap().tag, "qwen3:8b");
    assert!(r.reason.contains("langsamer"));
    // kleine Karte, genug RAM → CPU-Weg
    let r = recommend(Some(1024), Some(16 * 1024));
    assert_eq!(r.placement, Some(Placement::Cpu));
    // zu wenig von allem → Cloud-Hinweis
    let r = recommend(None, Some(4 * 1024));
    assert!(r.model.is_none());
    assert!(r.reason.contains("Cloud"));
    assert!(recommend(None, None).model.is_none());
}

#[test]
fn ollama_pull_reports_progress_and_errors() {
    use crate::llm::ollama::{OllamaProvider, PullProgress};
    use mockito::{Matcher, Server};
    use std::time::Duration;

    let mut server = Server::new();
    let body = "{\"status\":\"pulling manifest\"}\n\
                {\"status\":\"pulling abc\",\"total\":100,\"completed\":40}\n\
                {\"status\":\"pulling abc\",\"total\":100,\"completed\":100}\n\
                {\"status\":\"success\"}\n";
    let m = server
        .mock("POST", "/api/pull")
        .match_body(Matcher::PartialJson(
            serde_json::json!({"model": "qwen3:8b", "stream": true}),
        ))
        .with_status(200)
        .with_body(body)
        .create();
    let p = OllamaProvider::new(&server.url(), "-", Duration::from_secs(5)).unwrap();
    let mut seen: Vec<PullProgress> = Vec::new();
    p.pull("qwen3:8b", &mut |x| seen.push(x.clone())).unwrap();
    m.assert();
    assert_eq!(seen.len(), 4);
    assert_eq!(seen[1].completed, Some(40));
    assert_eq!(seen[1].total, Some(100));

    // Fehler mitten im Stream
    server
        .mock("POST", "/api/pull")
        .with_status(200)
        .with_body("{\"status\":\"pulling manifest\"}\n{\"error\":\"pull model manifest: file does not exist\"}\n")
        .create();
    let e = p.pull("gibts-nicht", &mut |_| {}).unwrap_err();
    assert!(e.to_string().contains("does not exist"), "{e}");
    assert!(p.pull("  ", &mut |_| {}).is_err());
}
