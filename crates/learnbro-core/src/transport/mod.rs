//! Übertragung des Lernpakets vom PC aufs Handy (#30).
//!
//! `Transport` ist die gemeinsame Schnittstelle; die erste Implementierung
//! ist USB/adb (`AdbTransport`). WLAN/Tailscale kann später als weitere
//! Implementierung ergänzt werden.

use std::path::Path;
use std::process::Command;

use crate::error::{Error, Result};

/// Ein erkanntes Zielgerät.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Eindeutige Kennung (bei adb die Seriennummer).
    pub id: String,
}

/// Weg, ein Paket aufs Handy zu bringen.
pub trait Transport {
    /// Erreichbare Geräte auflisten.
    fn devices(&self) -> Result<Vec<Device>>;

    /// Datei auf das Gerät kopieren.
    fn push(&self, device: &Device, local: &Path) -> Result<()>;

    /// Die App über das neue Paket informieren.
    fn notify(&self, device: &Device, remote_file: &str) -> Result<()>;

    /// Einziges Gerät wählen; Fehler bei keinem oder mehreren.
    fn single_device(&self) -> Result<Device> {
        let mut devices = self.devices()?;
        match devices.len() {
            0 => Err(Error::Transport("kein Gerät gefunden".into())),
            1 => Ok(devices.remove(0)),
            n => Err(Error::Transport(format!(
                "{n} Geräte gefunden – bitte nur eines anschließen"
            ))),
        }
    }

    /// Gerät erkennen, Paket pushen, App informieren. Gibt den Zielpfad zurück.
    fn send(&self, package: &Path) -> Result<String> {
        let device = self.single_device()?;
        let name = package
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::InvalidInput("ungültiger Paketname".into()))?;
        let remote = format!("{}/{name}", AdbTransport::REMOTE_DIR);
        self.push(&device, package)?;
        self.notify(&device, &remote)?;
        Ok(remote)
    }
}

/// Übertragung per USB mit `adb`.
pub struct AdbTransport {
    adb: String,
}

impl AdbTransport {
    /// Zielordner auf dem Handy.
    pub const REMOTE_DIR: &'static str = "/sdcard/Android/data/app.learnbro/files/import";
    /// Broadcast-Aktion, auf die die App hört.
    pub const ACTION: &'static str = "app.learnbro.IMPORT_PACKAGE";

    /// Mit `adb` aus dem PATH.
    pub fn new() -> Self {
        Self { adb: "adb".into() }
    }

    /// Mit eigenem Pfad zur `adb`-Datei.
    pub fn with_binary(adb: impl Into<String>) -> Self {
        Self { adb: adb.into() }
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let out = Command::new(&self.adb).args(args).output().map_err(|e| {
            Error::Transport(format!("adb konnte nicht gestartet werden ({e})"))
        })?;
        if !out.status.success() {
            return Err(Error::Transport(format!(
                "adb fehlgeschlagen: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

impl Default for AdbTransport {
    fn default() -> Self {
        Self::new()
    }
}

/// Ausgabe von `adb devices` auswerten (nur Geräte im Zustand `device`).
pub fn parse_adb_devices(output: &str) -> Vec<Device> {
    output
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            match (p.next(), p.next()) {
                (Some(id), Some("device")) => Some(Device { id: id.into() }),
                _ => None,
            }
        })
        .collect()
}

impl Transport for AdbTransport {
    fn devices(&self) -> Result<Vec<Device>> {
        Ok(parse_adb_devices(&self.run(&["devices"])?))
    }

    fn push(&self, device: &Device, local: &Path) -> Result<()> {
        let local = local
            .to_str()
            .ok_or_else(|| Error::InvalidInput("Pfad ist kein gültiger Text".into()))?;
        self.run(&["-s", &device.id, "shell", "mkdir", "-p", Self::REMOTE_DIR])?;
        self.run(&["-s", &device.id, "push", local, Self::REMOTE_DIR])?;
        Ok(())
    }

    fn notify(&self, device: &Device, remote_file: &str) -> Result<()> {
        self.run(&[
            "-s",
            &device.id,
            "shell",
            "am",
            "broadcast",
            "-a",
            Self::ACTION,
            "--es",
            "path",
            remote_file,
        ])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adb_ausgabe_wird_gelesen() {
        let out = "List of devices attached\nABC123\tdevice\nXYZ\tunauthorized\n\n";
        assert_eq!(parse_adb_devices(out), vec![Device { id: "ABC123".into() }]);
    }
}
