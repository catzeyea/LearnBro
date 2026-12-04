//! ID-Schema.
//!
//! - **Rohmaterial (Items):** deterministisch aus (Quelle, remote id). Ein
//!   erneuter Import findet so dasselbe Item wieder, ohne erst nachzuschlagen.
//!   SHA-256 über beide Teile mit Trennbyte, davon 128 Bit (32 Hex-Zeichen):
//!   Kollisionen sind bei unseren Mengen praktisch ausgeschlossen.
//! - **Alles andere:** zufällige UUID v4 mit Präfix. Abgeleitetes soll neu
//!   erzeugt werden können, ohne mit alten IDs zu kollidieren.
//!
//! Präfixe (`itm_`, `chk_`, ...) machen IDs in Logs und DB lesbar.

use sha2::{Digest, Sha256};

/// Deterministische Item-ID.
pub fn item_id(source_id: &str, remote_id: &str) -> String {
    let mut h = Sha256::new();
    h.update(source_id.as_bytes());
    h.update([0u8]);
    h.update(remote_id.as_bytes());
    let digest = h.finalize();
    let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
    format!("itm_{hex}")
}

/// Neue zufällige ID mit Präfix, z.B. `new_id("q")` → `q_3f2a…`.
pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::new_v4().simple())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_id_is_deterministic() {
        assert_eq!(item_id("src_moodle", "42"), item_id("src_moodle", "42"));
        assert!(item_id("src_moodle", "42").starts_with("itm_"));
        assert_eq!(item_id("a", "b").len(), 4 + 32);
    }

    #[test]
    fn item_id_differs_per_source_and_remote() {
        assert_ne!(item_id("src_a", "42"), item_id("src_b", "42"));
        assert_ne!(item_id("src_a", "42"), item_id("src_a", "43"));
        // Trennbyte verhindert ("ab","c") == ("a","bc")
        assert_ne!(item_id("ab", "c"), item_id("a", "bc"));
    }

    #[test]
    fn new_ids_are_unique() {
        assert_ne!(new_id("q"), new_id("q"));
    }
}
