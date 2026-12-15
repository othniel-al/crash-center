//! Crash Center — pusat laporan crash untuk Ubuntu XFCE.

#[cfg(feature = "gui")]
mod ui;

use crash_center::{collect, fmt, model::Status, state::State};

const HELP: &str = "Crash Center — laporan crash & kesehatan sistem untuk Ubuntu XFCE

Pemakaian: crash-center [OPSI]

  (tanpa opsi)   Buka aplikasi
  --scan         Cetak hasil pemindaian ke terminal lalu keluar
  --demo         Buka aplikasi dengan data contoh (untuk uji tampilan)
  -V, --version  Tampilkan versi
  -h, --help     Tampilkan bantuan
";

fn print_scan() {
    let report = collect::scan(&State::load());
    let status = match report.status() {
        Status::Healthy => "Sistem sehat",
        Status::Attention => "Sistem perlu perhatian",
        Status::Critical => "Ada masalah kritis",
    };
    println!(
        "{status} — {} perlu tindakan, {} total\n",
        report.open_count(),
        report.incidents.len()
    );
    for i in &report.incidents {
        let mark = if i.resolved { "selesai" } else { i.severity.label() };
        println!(
            "[{mark:<10}] {}  ({} · {})",
            i.title,
            i.subtitle,
            fmt::format_ts(i.last_ts)
        );
    }
    for w in &report.warnings {
        println!("\nCatatan: {w}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h") | Some("--help") => print!("{HELP}"),
        Some("-V") | Some("--version") => println!("crash-center {}", env!("CARGO_PKG_VERSION")),
        Some("--scan") => print_scan(),
        Some("--demo") | None => run_gui(!args.is_empty()),
        Some(other) => {
            eprintln!("Opsi tidak dikenal: {other}\n\n{HELP}");
            std::process::exit(2);
        }
    }
}

#[cfg(feature = "gui")]
fn run_gui(demo: bool) {
    use gtk::prelude::*;
    let app = gtk::Application::builder().application_id("id.crashcenter.App").build();
    app.connect_activate(move |a| ui::build(a, demo));
    // Argumen kita sendiri tidak diteruskan ke GApplication.
    app.run_with_args::<&str>(&[]);
}

#[cfg(not(feature = "gui"))]
fn run_gui(_demo: bool) {
    eprintln!("Dibangun tanpa GUI (fitur 'gui' nonaktif).");
    std::process::exit(1);
}
