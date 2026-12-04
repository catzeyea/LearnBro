//! Speicherort für den Moodle-Token.
//!
//! Standard: Schlüsselbund des Betriebssystems über das Crate `keyring`
//! (https://docs.rs/keyring), Modus `v1`. Unter Linux ist das der Secret
//! Service (GNOME Keyring, KWallet o.ä. über D-Bus). Läuft keiner, schlägt
//! das Speichern mit einer verständlichen Meldung fehl – es gibt bewusst
//! keinen unverschlüsselten Datei-Fallback.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::secret::Secret;

/// Dienstname im Schlüsselbund.
pub const KEYRING_SERVICE: &str = "learnbro";

/// Ablage für Tokens. `key` identifiziert Konto + Instanz, z.B.
/// `moodle:moodle.example.org:alek`.
pub trait TokenStore {
    fn get(&self, key: &str) -> Result<Option<Secret<String>>>;
    fn set(&self, key: &str, token: &Secret<String>) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
}

/// Schlüssel für einen Moodle-Token.
pub fn moodle_key(host: &str, username: &str) -> String {
    format!("moodle:{host}:{username}")
}

fn keyring_err(e: keyring::Error) -> Error {
    Error::Keyring(format!(
        "{e} – läuft ein Schlüsselbund-Dienst (Secret Service, z.B. GNOME Keyring oder KWallet)?"
    ))
}

/// Schlüsselbund des Betriebssystems.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringStore;

impl TokenStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<Secret<String>>> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(keyring_err)?;
        match entry.get_password() {
            Ok(t) => Ok(Some(Secret::new(t))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(keyring_err(e)),
        }
    }

    fn set(&self, key: &str, token: &Secret<String>) -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(keyring_err)?;
        entry.set_password(token.expose()).map_err(keyring_err)
    }

    fn delete(&self, key: &str) -> Result<()> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, key).map_err(keyring_err)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(keyring_err(e)),
        }
    }
}

/// Speicher im Arbeitsspeicher, für Tests.
#[derive(Default)]
pub struct MemoryTokenStore {
    map: RefCell<HashMap<String, String>>,
}

impl TokenStore for MemoryTokenStore {
    fn get(&self, key: &str) -> Result<Option<Secret<String>>> {
        Ok(self.map.borrow().get(key).cloned().map(Secret::new))
    }
    fn set(&self, key: &str, token: &Secret<String>) -> Result<()> {
        self.map
            .borrow_mut()
            .insert(key.to_string(), token.expose().clone());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<()> {
        self.map.borrow_mut().remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_roundtrip() {
        let s = MemoryTokenStore::default();
        let k = moodle_key("m.example", "alek");
        assert!(s.get(&k).unwrap().is_none());
        s.set(&k, &Secret::new("t".into())).unwrap();
        assert_eq!(s.get(&k).unwrap().unwrap().expose(), "t");
        s.delete(&k).unwrap();
        assert!(s.get(&k).unwrap().is_none());
    }
}
