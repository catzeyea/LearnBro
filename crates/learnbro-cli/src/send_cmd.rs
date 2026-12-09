//! `learnbro devices` / `learnbro send` – Lernpaket per USB aufs Handy (#30).

use std::path::Path;

use anyhow::Result;
use learnbro_core::transport::{AdbTransport, Transport};

fn transport(adb: Option<&str>) -> AdbTransport {
    match adb {
        Some(p) => AdbTransport::with_binary(p),
        None => AdbTransport::new(),
    }
}

/// Zeigt die per USB erreichbaren Geräte.
pub fn devices(adb: Option<&str>) -> Result<()> {
    let list = transport(adb).devices()?;
    if list.is_empty() {
        println!("Kein Gerät gefunden. USB-Debugging am Handy an, Kabel dran, Freigabe am Handy bestätigen.");
    }
    for d in list {
        println!("{}", d.id);
    }
    Ok(())
}

/// Schickt eine Paketdatei auf das (einzige) Gerät und benachrichtigt die App.
pub fn send(file: &Path, adb: Option<&str>) -> Result<()> {
    let remote = transport(adb).send(file)?;
    println!("Gesendet: {remote}");
    println!("Die App wurde benachrichtigt.");
    Ok(())
}
