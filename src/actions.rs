//! Aksi perbaikan yang boleh dijalankan aplikasi.
//!
//! Hanya aksi dari daftar tetap ini yang bisa dieksekusi. Perintah dijalankan
//! TANPA shell (argv eksplisit) dan nama paket/unit divalidasi ketat.

use anyhow::{bail, Context, Result};
use std::process::{Command, Stdio};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    RestartPanel,
    RestartWm,
    RestartUnit(String),
    DpkgConfigure,
    AptFixBroken,
    AptUpgradeOnly(String),
    AptClean,
    Reboot,
}

pub fn is_valid_package(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+.-:".contains(c))
}

pub fn is_valid_unit(s: &str) -> bool {
    const SUFFIXES: [&str; 5] = [".service", ".socket", ".timer", ".mount", ".path"];
    !s.is_empty()
        && s.len() <= 128
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "@:_.-\\".contains(c))
        && SUFFIXES.iter().any(|x| s.ends_with(x))
}

impl Action {
    pub fn validate(&self) -> Result<()> {
        match self {
            Action::RestartUnit(u) if !is_valid_unit(u) => bail!("Nama unit tidak valid: {u}"),
            Action::AptUpgradeOnly(p) if !is_valid_package(p) => bail!("Nama paket tidak valid: {p}"),
            _ => Ok(()),
        }
    }

    pub fn privileged(&self) -> bool {
        !matches!(self, Action::RestartPanel | Action::RestartWm)
    }

    /// Proses yang tetap hidup setelah dijalankan (jangan ditunggu).
    pub fn detached(&self) -> bool {
        matches!(self, Action::RestartWm)
    }

    /// Argumen perintah *tanpa* pkexec.
    pub fn command(&self) -> Vec<String> {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        match self {
            Action::RestartPanel => v(&["xfce4-panel", "-r"]),
            Action::RestartWm => v(&["xfwm4", "--replace"]),
            Action::RestartUnit(u) => {
                let mut c = v(&["systemctl", "restart"]);
                c.push(u.clone());
                c
            }
            Action::DpkgConfigure => v(&["dpkg", "--configure", "-a"]),
            Action::AptFixBroken => v(&["apt-get", "install", "-f", "-y"]),
            Action::AptUpgradeOnly(p) => {
                let mut c = v(&["apt-get", "install", "--only-upgrade", "-y"]);
                c.push(p.clone());
                c
            }
            Action::AptClean => v(&["apt-get", "clean"]),
            Action::Reboot => v(&["systemctl", "reboot"]),
        }
    }

    /// Teks perintah yang ditampilkan ke pengguna.
    pub fn display(&self) -> String {
        let cmd = self.command().join(" ");
        if self.privileged() {
            format!("sudo {cmd}")
        } else {
            cmd
        }
    }

    pub fn run(&self) -> Result<String> {
        self.validate()?;
        let mut argv = self.command();
        if self.privileged() && !matches!(self, Action::Reboot) {
            argv.insert(0, "pkexec".to_string());
        }
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..])
            .env("DEBIAN_FRONTEND", "noninteractive")
            .stdin(Stdio::null());
        if self.detached() {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
            cmd.spawn().with_context(|| format!("Gagal menjalankan {}", argv[0]))?;
            return Ok("Dimulai".into());
        }
        let out = cmd
            .output()
            .with_context(|| format!("Gagal menjalankan {} (apakah terpasang?)", argv[0]))?;
        if !out.status.success() {
            let code = out.status.code().unwrap_or(-1);
            if code == 126 || code == 127 && self.privileged() {
                bail!("Autentikasi dibatalkan atau tidak diizinkan.");
            }
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("tanpa pesan error");
            bail!("{} gagal (kode {code}): {}", self.display(), last.trim());
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .last()
            .unwrap_or("Selesai")
            .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators() {
        assert!(is_valid_package("xfce4-weather-plugin"));
        assert!(is_valid_package("libc6:amd64"));
        assert!(!is_valid_package("-oAPT::x"));
        assert!(!is_valid_package("a b"));
        assert!(!is_valid_package("a;rm"));
        assert!(is_valid_unit("cups.service"));
        assert!(is_valid_unit("user@1000.service"));
        assert!(!is_valid_unit("cups"));
        assert!(!is_valid_unit("--now.service"));
        assert!(!is_valid_unit("a b.service"));
    }

    #[test]
    fn commands() {
        assert_eq!(Action::RestartPanel.display(), "xfce4-panel -r");
        assert_eq!(Action::AptClean.display(), "sudo apt-get clean");
        assert!(Action::RestartUnit("x y.service".into()).validate().is_err());
        assert!(Action::AptUpgradeOnly("bad;pkg".into()).run().is_err());
    }
}
