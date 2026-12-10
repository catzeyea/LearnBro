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

    /// Datei auf das Gerät kopieren. Gibt den Pfad auf dem Gerät zurück.
    fn push(&self, device: &Device, local: &Path) -> Result<String>;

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
        check_package_name(package)?;
        let remote = self.push(&device, package)?;
        self.notify(&device, &remote)?;
        Ok(remote)
    }
}

/// Nur einfache Dateinamen: Der Name landet in einem Shell-Befehl auf dem Handy.
fn check_package_name(package: &Path) -> Result<()> {
    let name = package
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::InvalidInput("ungültiger Paketname".into()))?;
    let ok = !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !ok {
        return Err(Error::InvalidInput(format!(
            "Dateiname „{name}“ nicht erlaubt: nur Buchstaben, Ziffern, `.`, `_`, `-`"
        )));
    }
    if !package.is_file() {
        return Err(Error::InvalidInput(format!(
            "{} ist keine Datei",
            package.display()
        )));
    }
    Ok(())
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
    /// Paketname der Android-App (Annahme, bis LearnBroAndroid #31 ihn festlegt).
    pub const APP_ID: &'static str = "app.learnbro";

    /// Mit `adb` aus dem PATH.
    pub fn new() -> Self {
        Self { adb: "adb".into() }
    }

    /// Mit eigenem Pfad zur `adb`-Datei.
    pub fn with_binary(adb: impl Into<String>) -> Self {
        Self { adb: adb.into() }
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        // ETXTBSY (os error 26) kann kurz auftreten, wenn ein anderer Thread beim
        // Forken noch einen Schreibzugriff auf die frisch geschriebene Datei hält
        // (v.a. in Tests mit selbst erzeugtem `adb`): ein paar Mal wiederholen.
        let mut tries = 0;
        let out = loop {
            match Command::new(&self.adb).args(args).output() {
                Err(e) if e.raw_os_error() == Some(26) && tries < 5 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                r => break r,
            }
        }
        .map_err(|e| Error::Transport(format!("adb konnte nicht gestartet werden ({e})")))?;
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

    fn push(&self, device: &Device, local: &Path) -> Result<String> {
        check_package_name(local)?;
        // Absoluter Pfad, damit der Name nie als Option gelesen wird.
        let abs = local.canonicalize()?;
        let abs = abs
            .to_str()
            .ok_or_else(|| Error::InvalidInput("Pfad ist kein gültiger Text".into()))?;
        let name = local
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let remote = format!("{}/{name}", Self::REMOTE_DIR);
        self.run(&["-s", &device.id, "shell", "mkdir", "-p", Self::REMOTE_DIR])?;
        self.run(&["-s", &device.id, "push", abs, &remote])?;
        Ok(remote)
    }

    fn notify(&self, device: &Device, remote_file: &str) -> Result<()> {
        self.run(&[
            "-s",
            &device.id,
            "shell",
            "am",
            "broadcast",
            "-p",
            Self::APP_ID,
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
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    #[test]
    fn adb_ausgabe_wird_gelesen() {
        let out = "List of devices attached\nABC123\tdevice\nXYZ\tunauthorized\nQ\toffline\n\n";
        assert_eq!(
            parse_adb_devices(out),
            vec![Device {
                id: "ABC123".into()
            }]
        );
        assert!(parse_adb_devices("List of devices attached\n\n").is_empty());
    }

    /// Falsches `adb`: schreibt jeden Aufruf in `calls` und gibt `devices` aus.
    struct FakeAdb {
        dir: PathBuf,
    }

    impl FakeAdb {
        fn new(devices_output: &str, fail_push: bool) -> Self {
            let dir = std::env::temp_dir().join(crate::ids::new_id("lbadb"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("devices"), devices_output).unwrap();
            let script = format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{d}/calls'\n\
                 case \"$1\" in devices) cat '{d}/devices';; esac\n\
                 case \"$*\" in *' push '*) {push};; esac\nexit 0\n",
                d = dir.display(),
                push = if fail_push {
                    "echo 'error: closed' >&2; exit 1"
                } else {
                    ":"
                }
            );
            let p = dir.join("adb");
            std::fs::write(&p, script).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            Self { dir }
        }
        fn transport(&self) -> AdbTransport {
            AdbTransport::with_binary(self.dir.join("adb").to_str().unwrap())
        }
        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.dir.join("calls"))
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect()
        }
        fn package(&self, name: &str) -> PathBuf {
            let p = self.dir.join(name);
            std::fs::write(&p, "{}").unwrap();
            p
        }
    }

    impl Drop for FakeAdb {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    const ONE: &str = "List of devices attached\nABC123\tdevice\n\n";

    #[test]
    fn send_pushes_and_notifies_the_single_device() {
        let f = FakeAdb::new(ONE, false);
        let pkg = f.package("lf7.learnbro.json");
        let remote = f.transport().send(&pkg).unwrap();
        assert_eq!(
            remote,
            "/sdcard/Android/data/app.learnbro/files/import/lf7.learnbro.json"
        );
        let calls = f.calls();
        assert_eq!(calls[0], "devices");
        assert!(
            calls[1].starts_with("-s ABC123 shell mkdir -p "),
            "{calls:?}"
        );
        assert!(calls[2].starts_with("-s ABC123 push /"), "{calls:?}");
        assert!(calls[2].ends_with(&remote), "{calls:?}");
        assert!(
            calls[3].starts_with("-s ABC123 shell am broadcast -p app.learnbro -a app.learnbro.IMPORT_PACKAGE --es path "),
            "{calls:?}"
        );
        assert!(calls[3].ends_with(&remote));
    }

    #[test]
    fn no_or_many_devices_is_an_error_and_pushes_nothing() {
        let f = FakeAdb::new("List of devices attached\n\n", false);
        let err = f
            .transport()
            .send(&f.package("a.json"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("kein Gerät"), "{err}");
        assert_eq!(f.calls(), vec!["devices"]);

        let f = FakeAdb::new("List of devices attached\nA\tdevice\nB\tdevice\n", false);
        let err = f
            .transport()
            .send(&f.package("a.json"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("2 Geräte"), "{err}");
        assert_eq!(f.calls(), vec!["devices"]);
    }

    #[test]
    fn failed_push_does_not_notify() {
        let f = FakeAdb::new(ONE, true);
        let err = f
            .transport()
            .send(&f.package("a.json"))
            .unwrap_err()
            .to_string();
        assert!(err.contains("closed"), "{err}");
        assert!(!f.calls().iter().any(|c| c.contains("broadcast")));
    }

    #[test]
    fn unsafe_names_and_missing_files_are_rejected() {
        let f = FakeAdb::new(ONE, false);
        for bad in ["a b.json", "x;rm.json", "-evil.json", "a$(x).json"] {
            let err = f.transport().send(&f.package(bad));
            assert!(err.is_err(), "{bad} wurde akzeptiert");
        }
        assert!(f.transport().send(&f.dir.join("fehlt.json")).is_err());
        assert!(!f.calls().iter().any(|c| c.contains("push")));
    }

    #[test]
    fn missing_adb_binary_is_a_clear_error() {
        let t = AdbTransport::with_binary("/nicht/vorhanden/adb");
        let err = t.devices().unwrap_err().to_string();
        assert!(err.contains("adb konnte nicht gestartet"), "{err}");
    }
}
