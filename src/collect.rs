//! Pengumpul data: log kernel (journal), laporan apport, systemd, dpkg, disk, memori.
//! Semua pemindaian berjalan sebagai user biasa (tanpa root).

use crate::kb;
use crate::model::{Health, Incident, Report, Severity};
use crate::state::State;
use chrono::{Local, NaiveDateTime, TimeZone};
use std::collections::BTreeMap;
use std::process::Command;

const DAYS: i64 = 30;
const DAY: i64 = 86_400;
/// Komponen inti desktop: crash-nya selalu dianggap kritis.
const CORE: [&str; 6] = ["xfce4-panel", "xfwm4", "Xorg", "xfdesktop", "xfce4-session", "lightdm"];

#[derive(Debug, PartialEq, Eq)]
pub enum KernelEvent {
    Segfault { proc: String, lib: Option<String> },
    Oom { proc: String },
    GpuHang { driver: String },
}

/// Parse satu baris `journalctl -k -o short-unix`.
pub fn parse_kernel_line(line: &str) -> Option<(i64, KernelEvent)> {
    let (ts, rest) = line.split_once(' ')?;
    let ts = ts.parse::<f64>().ok()? as i64;
    let msg = rest.split_once(" kernel: ")?.1;

    if let Some(idx) = msg.find("]: segfault at ") {
        let proc = msg[..idx].rsplit_once('[')?.0.trim().to_string();
        let lib = msg
            .split_once(" in ")
            .map(|(_, r)| r.split('[').next().unwrap_or("").trim().to_string())
            .filter(|l| !l.is_empty());
        if proc.is_empty() {
            return None;
        }
        return Some((ts, KernelEvent::Segfault { proc, lib }));
    }
    if msg.contains("Out of memory: Killed process") {
        let proc = msg.split_once('(')?.1.split_once(')')?.0.trim().to_string();
        return Some((ts, KernelEvent::Oom { proc }));
    }
    if msg.contains("GPU HANG") || msg.contains("GPU hang") || (msg.contains("amdgpu") && msg.contains("timeout")) {
        let driver = if msg.contains("i915") {
            "i915"
        } else if msg.contains("amdgpu") {
            "amdgpu"
        } else if msg.contains("nouveau") {
            "nouveau"
        } else {
            "gpu"
        };
        return Some((
            ts,
            KernelEvent::GpuHang {
                driver: driver.to_string(),
            },
        ));
    }
    None
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CrashFile {
    pub exe: String,
    pub package: Option<String>,
    pub date: Option<NaiveDateTime>,
    pub signal_name: Option<String>,
}

pub fn parse_apport_date(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.trim(), "%a %b %e %H:%M:%S %Y").ok()
}

/// Parse header berkas `/var/crash/*.crash` (berhenti sebelum CoreDump biner).
pub fn parse_crash_file(text: &str) -> Option<CrashFile> {
    let mut f = CrashFile::default();
    for line in text.lines() {
        if line.starts_with("CoreDump:") || line.starts_with("Stacktrace:") {
            break;
        }
        if line.starts_with(' ') {
            continue;
        }
        let Some((k, v)) = line.split_once(": ") else { continue };
        match k {
            "ExecutablePath" => f.exe = v.trim().to_string(),
            "Package" => f.package = v.split_whitespace().next().map(str::to_string),
            "Date" => f.date = parse_apport_date(v),
            "SignalName" => f.signal_name = Some(v.trim().to_string()),
            _ => {}
        }
    }
    (!f.exe.is_empty()).then_some(f)
}

pub fn parse_meminfo(text: &str) -> (u64, u64) {
    let get = |key: &str| {
        text.lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|n| n.parse::<u64>().ok())
            .unwrap_or(0)
            * 1024
    };
    (get("MemTotal:"), get("MemAvailable:"))
}

pub fn parse_failed_units(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim_start_matches(['●', '*', ' ']).split_whitespace().next())
        .filter(|u| crate::actions::is_valid_unit(u))
        .map(str::to_string)
        .collect()
}

fn signal_label(sig: &str) -> String {
    match sig {
        "SIGSEGV" => "Segmentation fault".into(),
        "SIGABRT" => "Aborted (SIGABRT)".into(),
        "SIGBUS" => "Bus error".into(),
        other => other.to_string(),
    }
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).env("LC_ALL", "C").output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn uptime_secs() -> u64 {
    std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|t| t.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()))
        .unwrap_or(0.0) as u64
}

fn disk_usage() -> (u8, u64) {
    let path = std::ffi::CString::new("/").unwrap();
    // SAFETY: struct di-zero, pointer valid.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return (0, 0);
    }
    #[allow(clippy::unnecessary_cast)]
    let (frsize, blocks, bfree, bavail) = (
        s.f_frsize as u64,
        s.f_blocks as u64,
        s.f_bfree as u64,
        s.f_bavail as u64,
    );
    let used = blocks.saturating_sub(bfree) * frsize;
    let avail = bavail * frsize;
    let total = used + avail;
    // pembulatan ke atas seperti `df`; total 0 → 0%
    let pct = (used * 100 + total.saturating_sub(1)).checked_div(total).unwrap_or(0);
    (pct.min(100) as u8, avail)
}

/// True bila "/" berupa image read-only (squashfs/iso9660/erofs/udf atau dipasang `ro`).
/// Pada kasus itu statvfs selalu melaporkan 100% terisi & 0 byte kosong, jadi bukan "disk penuh".
fn root_is_readonly_image() -> bool {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|t| parse_root_readonly(&t))
        .unwrap_or(false)
}

fn parse_root_readonly(mountinfo: &str) -> bool {
    let mut readonly = false;
    for line in mountinfo.lines() {
        let Some((pre, post)) = line.split_once(" - ") else { 
            continue;
        };
        let f: Vec<&str> = pre.split_whitespace().collect();
        if f.len() < 6 || f[4] != "/" {
            continue;
        }
        let fstype = post.split_whitespace().next().unwrap_or("");
        let ro = f[5].split(',').any(|o| o == "ro");
        // entri "/" terakhir adalah yang berlaku (mis. overlay di atas squashfs)
        readonly = ro || matches!(fstype, "squashfs" | "iso9660" | "erofs" | "udf");
    }
    readonly
}

#[derive(Default)]
struct Agg {
    count: u32,
    first: i64,
    last: i64,
    lib: Option<String>,
    package: Option<String>,
    signal: Option<String>,
}

impl Agg {
    fn add(&mut self, ts: i64) {
        self.count += 1;
        if self.first == 0 || ts < self.first {
            self.first = ts;
        }
        self.last = self.last.max(ts);
    }
}

pub fn scan(state: &State) -> Report {
    let now = Local::now().timestamp();
    let since = now - DAYS * DAY;
    let mut warnings = Vec::new();
    let mut crashes: BTreeMap<String, Agg> = BTreeMap::new();
    let mut ooms: BTreeMap<String, Agg> = BTreeMap::new();
    let mut gpus: BTreeMap<String, Agg> = BTreeMap::new();

    // 1) Log kernel
    match run(
        "journalctl",
        &["-k", "--no-pager", "-o", "short-unix", "--since", "30 days ago"],
    ) {
        Some(log) => {
            for line in log.lines() {
                match parse_kernel_line(line) {
                    Some((ts, KernelEvent::Segfault { proc, lib })) => {
                        let a = crashes.entry(proc).or_default();
                        a.add(ts);
                        a.lib = lib.or(a.lib.take());
                        a.signal.get_or_insert_with(|| "SIGSEGV".into());
                    }
                    Some((ts, KernelEvent::Oom { proc })) => ooms.entry(proc).or_default().add(ts),
                    Some((ts, KernelEvent::GpuHang { driver })) => gpus.entry(driver).or_default().add(ts),
                    None => {}
                }
            }
        }
        None => warnings.push(
            "Log kernel tidak bisa dibaca. Tambahkan pengguna ke grup 'adm' agar segfault/OOM/GPU hang terdeteksi."
                .into(),
        ),
    }

    // 2) Laporan apport
    if let Ok(rd) = std::fs::read_dir("/var/crash") {
        for e in rd.flatten() {
            if e.path().extension().and_then(|x| x.to_str()) != Some("crash") {
                continue;
            }
            let Ok(text) = read_head(&e.path(), 256 * 1024) else {
                continue;
            };
            let Some(cf) = parse_crash_file(&text) else { continue };
            let name = cf.exe.rsplit('/').next().unwrap_or(&cf.exe).to_string();
            let ts = cf
                .date
                .and_then(|d| Local.from_local_datetime(&d).single())
                .map(|d| d.timestamp())
                .unwrap_or(now);
            if ts < since {
                continue;
            }
            let a = crashes.entry(name).or_default();
            // Hindari menghitung ganda kejadian yang sama dengan log kernel (±2 menit).
            if a.count == 0 || (a.last - ts).abs() > 120 {
                a.add(ts);
            }
            a.package = cf.package.or(a.package.take());
            a.signal = cf.signal_name.or(a.signal.take());
        }
    }

    let mut incidents = Vec::new();
    for (name, a) in crashes {
        let (cause, steps) = kb::crash(&name, a.lib.as_deref(), a.package.as_deref());
        let sig = a.signal.clone().unwrap_or_else(|| "SIGSEGV".into());
        let sev = if a.count >= 3 || CORE.contains(&name.as_str()) {
            Severity::Critical
        } else {
            Severity::Warning
        };
        let mut meta = vec![("Sinyal".to_string(), sig.clone())];
        if let Some(src) = a.lib.clone().or(a.package.clone()) {
            meta.push(("Sumber".into(), src));
        }
        incidents.push(Incident {
            id: format!("crash:{name}"),
            title: format!("{name} berhenti"),
            subtitle: signal_label(&sig),
            severity: sev,
            count: a.count,
            first_ts: a.first,
            last_ts: a.last,
            meta,
            cause,
            steps,
            resolved: false,
        });
    }
    for (proc, a) in ooms {
        let (cause, steps) = kb::oom(&proc);
        incidents.push(Incident {
            id: format!("oom:{proc}"),
            title: format!("{proc} kehabisan memori"),
            subtitle: "Dihentikan OOM killer".into(),
            severity: Severity::Warning,
            count: a.count,
            first_ts: a.first,
            last_ts: a.last,
            meta: vec![("Jenis".into(), "Out of memory".into())],
            cause,
            steps,
            resolved: false,
        });
    }
    for (driver, a) in gpus {
        let (cause, steps) = kb::gpu_hang(&driver);
        incidents.push(Incident {
            id: format!("gpu:{driver}"),
            title: "GPU hang".into(),
            subtitle: format!("Driver {driver}"),
            severity: Severity::Warning,
            count: a.count,
            first_ts: a.first,
            last_ts: a.last,
            meta: vec![("Driver".into(), driver.clone())],
            cause,
            steps,
            resolved: false,
        });
    }

    // 3) Layanan systemd gagal
    let uptime = uptime_secs();
    let boot = now - uptime as i64;
    if let Some(txt) = run("systemctl", &["--failed", "--no-legend", "--plain", "--no-pager"]) {
        for unit in parse_failed_units(&txt) {
            let ts = run(
                "systemctl",
                &["show", "-p", "StateChangeTimestampMonotonic", "--value", &unit],
            )
            .and_then(|v| v.trim().parse::<i64>().ok())
            .map(|us| boot + us / 1_000_000)
            .unwrap_or(boot);
            let (cause, steps) = kb::failed_unit(&unit);
            incidents.push(Incident {
                id: format!("unit:{unit}"),
                title: format!("Layanan {unit} gagal"),
                subtitle: "systemd".into(),
                severity: Severity::Warning,
                count: 1,
                first_ts: ts,
                last_ts: ts,
                meta: vec![("Unit".into(), unit.clone())],
                cause,
                steps,
                resolved: false,
            });
        }
    }

    // 4) Paket dpkg rusak
    if run("dpkg", &["--audit"]).map(|o| !o.trim().is_empty()).unwrap_or(false) {
        let ts = std::fs::metadata("/var/lib/dpkg/status")
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(now);
        let (cause, steps) = kb::broken_packages();
        incidents.push(persistent(
            "dpkg:broken",
            "Paket rusak",
            "dpkg · dependensi",
            Severity::Critical,
            ts,
            vec![],
            cause,
            steps,
        ));
    }

    // 5) Disk
    let (disk_pct, disk_free) = disk_usage();
    let disk_readonly = root_is_readonly_image();
    if disk_pct >= 80 && !disk_readonly {
        let week = now / (7 * DAY) * (7 * DAY);
        let (cause, steps) = kb::disk(disk_pct);
        let sev = if disk_pct >= 90 {
            Severity::Critical
        } else {
            Severity::Task
        };
        let meta = vec![("Terisi".to_string(), format!("{disk_pct}%"))];
        incidents.push(persistent(
            "disk:root",
            "Disk hampir penuh",
            &format!("Partisi / terisi {disk_pct}%"),
            sev,
            week,
            meta,
            cause,
            steps,
        ));
    }

    // 6) Perlu restart
    let reboot = std::path::Path::new("/var/run/reboot-required").exists();
    if reboot {
        let ts = std::fs::metadata("/var/run/reboot-required")
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(now);
        let pkgs: Vec<String> = std::fs::read_to_string("/var/run/reboot-required.pkgs")
            .map(|t| {
                t.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let (cause, steps) = kb::reboot_required(&pkgs);
        incidents.push(persistent(
            "reboot:required",
            "Perlu restart",
            "Pembaruan menunggu",
            Severity::Task,
            ts,
            vec![],
            cause,
            steps,
        ));
    }

    // Kesehatan
    let (mem_total, mem_avail) = std::fs::read_to_string("/proc/meminfo")
        .map(|t| parse_meminfo(&t))
        .unwrap_or((0, 0));
    let mem_used = mem_total.saturating_sub(mem_avail);
    let health = Health {
        disk_used_pct: disk_pct,
        disk_free_bytes: disk_free,
        disk_readonly,
        mem_used_pct: (mem_used * 100).checked_div(mem_total).unwrap_or(0) as u8,
        mem_used_bytes: mem_used,
        mem_total_bytes: mem_total,
        uptime_secs: uptime,
        reboot_required: reboot,
    };

    finalize(incidents, health, now, warnings, state)
}

#[allow(clippy::too_many_arguments)]
fn persistent(
    id: &str,
    title: &str,
    subtitle: &str,
    severity: Severity,
    ts: i64,
    meta: Vec<(String, String)>,
    cause: String,
    steps: Vec<crate::model::Step>,
) -> Incident {
    Incident {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        severity,
        count: 1,
        first_ts: ts,
        last_ts: ts,
        meta,
        cause,
        steps,
        resolved: false,
    }
}

/// Terapkan status "selesai" dan urutkan: terbuka dulu (berat → ringan, terbaru dulu).
pub fn finalize(
    mut incidents: Vec<Incident>,
    health: Health,
    now: i64,
    warnings: Vec<String>,
    state: &State,
) -> Report {
    for i in &mut incidents {
        i.resolved = state.resolved.get(&i.id).map(|&r| r >= i.last_ts).unwrap_or(false);
    }
    incidents.sort_by(|a, b| {
        a.resolved
            .cmp(&b.resolved)
            .then(a.severity.cmp(&b.severity))
            .then(b.last_ts.cmp(&a.last_ts))
    });
    Report {
        incidents,
        health,
        scanned_at: now,
        warnings,
    }
}

fn read_head(path: &std::path::Path, max: usize) -> std::io::Result<String> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(path)?.take(max as u64).read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_segfault() {
        let l = "1734166920.123456 host kernel: xfce4-panel[1234]: segfault at 0 ip 00007f sp 00007ff error 4 in libweather.so[7f1+1000] likely on CPU 2 (core 1)";
        let (ts, ev) = parse_kernel_line(l).unwrap();
        assert_eq!(ts, 1734166920);
        assert_eq!(
            ev,
            KernelEvent::Segfault {
                proc: "xfce4-panel".into(),
                lib: Some("libweather.so".into())
            }
        );
    }

    #[test]
    fn kernel_name_with_space_and_oom_gpu() {
        let l = "1.5 h kernel: Web Content[99]: segfault at 8 ip 1 sp 2 error 6 in libxul.so[1+2]";
        assert!(
            matches!(parse_kernel_line(l), Some((_, KernelEvent::Segfault { ref proc, .. })) if proc == "Web Content")
        );
        let o = "2.0 h kernel: Out of memory: Killed process 4242 (firefox) total-vm:1kB, anon-rss:1kB";
        assert_eq!(
            parse_kernel_line(o).unwrap().1,
            KernelEvent::Oom { proc: "firefox".into() }
        );
        let g = "3.0 h kernel: i915 0000:00:02.0: [drm] GPU HANG: ecode 9:1:85dffffb";
        assert_eq!(
            parse_kernel_line(g).unwrap().1,
            KernelEvent::GpuHang { driver: "i915".into() }
        );
        assert!(parse_kernel_line("4.0 h kernel: usb 1-1: new device").is_none());
        assert!(parse_kernel_line("bukan log").is_none());
    }

    #[test]
    fn apport_file() {
        let t = "ProblemType: Crash\nDate: Mon Dec 14 08:42:00 2026\nExecutablePath: /usr/bin/xfce4-panel\nPackage: xfce4-panel 4.18.4-1\nSignalName: SIGSEGV\nStacktrace:\n x\nCoreDump: base64\n";
        let f = parse_crash_file(t).unwrap();
        assert_eq!(f.exe, "/usr/bin/xfce4-panel");
        assert_eq!(f.package.as_deref(), Some("xfce4-panel"));
        assert_eq!(f.signal_name.as_deref(), Some("SIGSEGV"));
        assert_eq!(f.date.unwrap().to_string(), "2026-12-14 08:42:00");
        assert!(parse_crash_file("ProblemType: Crash\n").is_none());
    }

    #[test]
    fn meminfo_and_units() {
        let (t, a) = parse_meminfo("MemTotal:  16000000 kB\nMemFree: 1 kB\nMemAvailable:  6000000 kB\n");
        assert_eq!((t, a), (16_000_000 * 1024, 6_000_000 * 1024));
        let u = parse_failed_units("● cups.service loaded failed failed CUPS\nfoo.timer loaded failed failed X\n  \n");
        assert_eq!(u, vec!["cups.service", "foo.timer"]);
    }

    #[test]
    fn finalize_resolves_and_sorts() {
        let mk = |id: &str, sev, last| Incident {
            id: id.into(),
            title: id.into(),
            subtitle: String::new(),
            severity: sev,
            count: 1,
            first_ts: last,
            last_ts: last,
            meta: vec![],
            cause: String::new(),
            steps: vec![],
            resolved: false,
        };
        let mut st = State::default();
        st.mark_resolved("crash:a", 100);
        st.mark_resolved("crash:b", 50); // kejadian baru (ts 60) setelah selesai → terbuka lagi
        let r = finalize(
            vec![
                mk("crash:a", Severity::Critical, 100),
                mk("crash:b", Severity::Warning, 60),
                mk("disk:root", Severity::Critical, 70),
            ],
            Health::default(),
            0,
            vec![],
            &st,
        );
        let ids: Vec<_> = r.incidents.iter().map(|i| (i.id.as_str(), i.resolved)).collect();
        assert_eq!(ids, vec![("disk:root", false), ("crash:b", false), ("crash:a", true)]);
        assert_eq!(r.open_count(), 2);
    }

    #[test]
    fn readonly_root_detection() {
        let live = "20 1 7:0 / / ro,relatime shared:1 - squashfs /dev/loop0 ro\n";
        assert!(parse_root_readonly(live));
        let ext4 = "25 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n";
        assert!(!parse_root_readonly(ext4));
        // overlay rw di atas squashfs → entri terakhir menang
        let both = format!("{live}30 20 0:25 / / rw,relatime - overlay overlay rw\n");
        assert!(!parse_root_readonly(&both));
    }
}
