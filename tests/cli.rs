//! Tes CLI: `--help`, `--version`, opsi tidak dikenal, dan `--scan` (tanpa root, tanpa GUI).

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_crash-center"))
}

#[test]
fn help_and_version() {
    let o = bin().arg("--help").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("--scan"));
    let o = bin().arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("crash-center "));
}

#[test]
fn unknown_option_fails() {
    let o = bin().arg("--bukan-opsi").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn scan_runs_and_reports_status() {
    let d = tempfile::tempdir().unwrap();
    let o = bin()
        .arg("--scan")
        .env("CRASH_CENTER_STATE", d.path().join("s.json"))
        .output()
        .unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.starts_with("Sistem") || out.starts_with("Ada masalah"),
        "keluaran: {out}"
    );
}
