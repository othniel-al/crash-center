//! Data contoh untuk `crash-center --demo` (tangkapan layar & pengembangan UI).

use crate::collect::finalize;
use crate::kb;
use crate::model::{Health, HistoryEntry, Incident, Method, Report, Severity};
use crate::state::State;

const H: i64 = 3_600;
const D: i64 = 86_400;

#[allow(clippy::too_many_arguments)]
fn inc(
    id: &str,
    title: &str,
    sub: &str,
    sev: Severity,
    count: u32,
    last: i64,
    meta: &[(&str, &str)],
    kbv: (String, Vec<crate::model::Step>),
) -> Incident {
    Incident {
        id: id.into(),
        title: title.into(),
        subtitle: sub.into(),
        severity: sev,
        count,
        first_ts: last - 6 * D,
        last_ts: last,
        meta: meta.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        cause: kbv.0,
        steps: kbv.1,
        resolved: false,
    }
}

pub fn report(now: i64, state: &State) -> Report {
    let incidents = vec![
        inc(
            "crash:xfce4-panel",
            "xfce4-panel berhenti",
            "Segmentation fault",
            Severity::Critical,
            3,
            now - 2 * H,
            &[("Sinyal", "SIGSEGV (11)"), ("Sumber", "xfce4-weather-plugin")],
            kb::crash("xfce4-panel", Some("libweather.so"), Some("xfce4-weather-plugin")),
        ),
        inc(
            "dpkg:broken",
            "Paket rusak",
            "dpkg · dependensi",
            Severity::Critical,
            1,
            now - D - 3 * H,
            &[],
            kb::broken_packages(),
        ),
        inc(
            "disk:root",
            "Disk hampir penuh",
            "Partisi / terisi 87%",
            Severity::Task,
            1,
            now - 2 * D,
            &[("Terisi", "87%")],
            kb::disk(87),
        ),
        inc(
            "gpu:i915",
            "GPU hang",
            "Driver i915",
            Severity::Warning,
            2,
            now - 3 * D,
            &[("Driver", "i915")],
            kb::gpu_hang("i915"),
        ),
        inc(
            "oom:firefox",
            "firefox kehabisan memori",
            "Dihentikan OOM killer",
            Severity::Warning,
            1,
            now - 6 * D,
            &[("Jenis", "Out of memory")],
            kb::oom("firefox"),
        ),
        inc(
            "crash:thunar",
            "thunar berhenti",
            "Segmentation fault",
            Severity::Warning,
            1,
            now - 12 * D,
            &[("Sinyal", "SIGSEGV (11)"), ("Sumber", "thunar")],
            kb::crash("thunar", None, Some("thunar")),
        ),
    ];
    let health = Health {
        disk_used_pct: 87,
        disk_free_bytes: 12_400_000_000,
        disk_readonly: false,
        mem_used_pct: 61,
        mem_used_bytes: 9_700_000_000,
        mem_total_bytes: 16_000_000_000,
        uptime_secs: 3 * D as u64 + 4 * H as u64,
        reboot_required: false,
    };
    let mut st = state.clone();
    st.mark_resolved("crash:thunar", now - 11 * D);
    finalize(incidents, health, now, vec![], &st)
}

pub fn history(now: i64) -> Vec<HistoryEntry> {
    let e = |ago: i64, id: &str, t: &str, d: &str, m: Method, ok: bool| HistoryEntry {
        ts: now - ago,
        incident_id: id.into(),
        title: t.into(),
        detail: d.into(),
        method: m,
        ok,
    };
    vec![
        e(
            H,
            "crash:xfce4-panel",
            "xfce4-panel dimuat ulang",
            "xfce4-panel -r",
            Method::Auto,
            true,
        ),
        e(
            4 * D,
            "dpkg:broken",
            "Konfigurasi dpkg diperbaiki",
            "sudo dpkg --configure -a",
            Method::Auto,
            true,
        ),
        e(
            4 * D,
            "dpkg:broken",
            "Perbarui libssl3",
            "apt-get gagal: repositori tidak dapat dijangkau",
            Method::Auto,
            false,
        ),
        e(
            7 * D,
            "disk:root",
            "Cache apt dibersihkan",
            "sudo apt-get clean",
            Method::Auto,
            true,
        ),
        e(
            10 * D,
            "unit:cups.service",
            "Layanan cups dimulai ulang",
            "sudo systemctl restart cups.service",
            Method::Auto,
            true,
        ),
        e(
            12 * D,
            "crash:thunar",
            "thunar: ditandai selesai",
            "Ditandai selesai secara manual",
            Method::Manual,
            true,
        ),
    ]
}
