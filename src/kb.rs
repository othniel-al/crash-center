//! Basis pengetahuan: penyebab & langkah penanganan untuk tiap jenis masalah.

use crate::actions::{is_valid_package, Action};
use crate::model::Step;

fn pkg_step(package: Option<&str>) -> Option<Step> {
    let p = package?;
    if !is_valid_package(p) {
        return None;
    }
    Some(Step::auto(
        format!("Perbarui paket {p}"),
        Action::AptUpgradeOnly(p.to_string()),
    ))
}

/// Crash aplikasi (segfault / abort).
pub fn crash(name: &str, lib: Option<&str>, package: Option<&str>) -> (String, Vec<Step>) {
    let cause = match lib {
        Some(l) if !l.is_empty() && l != name => format!(
            "{name} berhenti mendadak di dalam pustaka {l}. Biasanya karena plugin/pustaka yang tidak cocok \
             dengan versi aplikasi (sering terjadi setelah update sebagian) atau berkas konfigurasi yang rusak."
        ),
        _ => format!(
            "{name} berhenti mendadak (segmentation fault). Penyebab umum: bug pada versi terpasang, \
             pustaka yang baru diperbarui, atau konfigurasi pengguna yang rusak."
        ),
    };
    let mut steps = Vec::new();
    match name {
        "xfce4-panel" => {
            steps.push(Step::manual(
                "Klik kanan panel → Panel → Preferensi Panel → Item, hapus plugin yang baru ditambahkan",
            ));
            steps.push(Step::auto("Muat ulang panel", Action::RestartPanel));
        }
        "xfwm4" => steps.push(Step::auto("Mulai ulang window manager", Action::RestartWm)),
        _ => steps.push(Step::manual(format!("Tutup lalu buka kembali {name}"))),
    }
    if let Some(s) = pkg_step(package) {
        steps.push(s);
    }
    steps.push(Step::manual(format!(
        "Jika berulang, ganti nama konfigurasi: mv ~/.config/{name} ~/.config/{name}.bak"
    )));
    (cause, steps)
}

/// Proses dimatikan kernel karena kehabisan memori.
pub fn oom(proc: &str) -> (String, Vec<Step>) {
    (
        format!(
            "Memori habis sehingga kernel (OOM killer) menghentikan {proc}. Biasanya karena terlalu banyak \
             tab/aplikasi terbuka atau kebocoran memori."
        ),
        vec![
            Step::manual(format!("Tutup tab/aplikasi yang tidak dipakai lalu buka {proc} lagi")),
            Step::manual("Pantau pemakaian memori dengan: htop"),
            Step::manual("Pertimbangkan menambah swap atau RAM bila terjadi rutin"),
        ],
    )
}

pub fn gpu_hang(driver: &str) -> (String, Vec<Step>) {
    (
        format!(
            "Driver grafis ({driver}) melaporkan GPU hang: GPU berhenti merespons sehingga layar bisa membeku \
             atau Xorg crash. Sering terkait kernel/driver/Mesa versi tertentu."
        ),
        vec![
            Step::manual("Pastikan sistem terbaru: sudo apt update && sudo apt full-upgrade"),
            Step::manual("Restart komputer agar driver dimuat ulang bersih"),
            Step::manual("Jika sering berulang, coba kernel sebelumnya dari menu GRUB → Advanced options"),
        ],
    )
}

pub fn failed_unit(unit: &str) -> (String, Vec<Step>) {
    let mut steps = Vec::new();
    if crate::actions::is_valid_unit(unit) {
        steps.push(Step::auto(
            format!("Mulai ulang {unit}"),
            Action::RestartUnit(unit.to_string()),
        ));
    }
    steps.push(Step::manual(format!("Lihat penyebab: journalctl -xeu {unit}")));
    (
        format!("Layanan systemd {unit} berstatus gagal (failed). Layanan ini tidak berjalan sampai dimulai ulang atau masalahnya diperbaiki."),
        steps,
    )
}

pub fn broken_packages() -> (String, Vec<Step>) {
    (
        "Ada paket yang belum terkonfigurasi sempurna atau dependensinya belum terpenuhi, biasanya karena \
         instalasi/upgrade terputus. Sampai diperbaiki, apt bisa menolak memasang atau memperbarui paket lain."
            .into(),
        vec![
            Step::auto("Selesaikan konfigurasi paket", Action::DpkgConfigure),
            Step::auto("Perbaiki dependensi yang rusak", Action::AptFixBroken),
            Step::manual("Jalankan ulang: sudo apt update && sudo apt upgrade"),
        ],
    )
}

pub fn disk(pct: u8) -> (String, Vec<Step>) {
    (
        format!(
            "Partisi / terisi {pct}%. Disk yang hampir penuh memperlambat sistem dan dapat menggagalkan update \
             maupun menyebabkan aplikasi crash."
        ),
        vec![
            Step::auto("Bersihkan cache paket apt", Action::AptClean),
            Step::manual("Cari berkas terbesar: du -xh / --max-depth=2 2>/dev/null | sort -h | tail"),
            Step::manual("Hapus kernel/paket lama: sudo apt autoremove --purge"),
        ],
    )
}

pub fn reboot_required(pkgs: &[String]) -> (String, Vec<Step>) {
    let list = if pkgs.is_empty() {
        "beberapa paket sistem".to_string()
    } else {
        pkgs.join(", ")
    };
    (
        format!("Pembaruan untuk {list} baru berlaku penuh setelah komputer dimulai ulang."),
        vec![
            Step::manual("Simpan pekerjaan dan tutup aplikasi lain"),
            Step::auto("Restart komputer", Action::Reboot),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_has_restart_action() {
        let (cause, steps) = crash("xfce4-panel", Some("libweather.so"), Some("xfce4-panel"));
        assert!(cause.contains("libweather.so"));
        assert!(steps.iter().any(|s| s.action == Some(Action::RestartPanel)));
        assert!(steps
            .iter()
            .any(|s| s.action == Some(Action::AptUpgradeOnly("xfce4-panel".into()))));
    }

    #[test]
    fn bad_package_is_not_actionable() {
        let (_, steps) = crash("foo", None, Some("x; rm -rf /"));
        assert!(steps.iter().all(|s| s.action.is_none()));
    }

    #[test]
    fn unit_step_validated() {
        assert!(failed_unit("cups.service").1.iter().any(|s| s.action.is_some()));
        assert!(failed_unit("bad name").1.iter().all(|s| s.action.is_none()));
    }
}
