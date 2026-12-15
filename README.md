# Crash Center

Pusat laporan crash untuk **Ubuntu XFCE** (Xubuntu / Ubuntu + XFCE), ditulis dengan **Rust** dan **GTK3**.
Mengumpulkan crash aplikasi dan masalah sistem, menjelaskan **penyebabnya**, memberi **langkah penanganan** yang
bisa dijalankan sekali klik, dan mencatat **riwayat perbaikan**. Tampilan minimalis dengan tema **terang dan gelap**.

| Terang | Gelap |
|---|---|
| ![Laporan crash (terang)](docs/laporan-terang.png) | ![Laporan crash (gelap)](docs/laporan-gelap.png) |
| ![Ringkasan (terang)](docs/ringkasan-terang.png) | ![Riwayat (gelap)](docs/riwayat-gelap.png) |

## Fitur

- **Ringkasan kesehatan**: status sistem, crash 7 hari terakhir, jumlah tugas, pemakaian disk dan memori
- **Laporan crash**: daftar kejadian (Kritis / Peringatan / Tugas / Selesai) dengan detail, penyebab, dan langkah penanganan
- **Perbaikan sekali klik**: langkah otomatis dijalankan berurutan (dengan konfirmasi); langkah manual tetap berupa panduan
- **Riwayat perbaikan**: apa yang dijalankan, kapan, otomatis/manual, berhasil/gagal; bisa difilter
- **Tema terang/gelap** (mengikuti sistem, bisa diganti dari tombol di pojok kanan atas)
- Berjalan sebagai **user biasa**; hanya langkah tertentu (apt/dpkg/systemctl) meminta kata sandi lewat `pkexec`

## Apa yang dideteksi

| Sumber | Yang dicari |
|---|---|
| Log kernel (`journalctl -k`, 30 hari) | segfault aplikasi, OOM killer, GPU hang (i915/amdgpu/nouveau) |
| Laporan apport (`/var/crash/*.crash`) | crash aplikasi: paket, sinyal, waktu |
| `systemctl --failed` | layanan systemd yang gagal |
| `dpkg --audit` | paket rusak / belum terkonfigurasi |
| Disk `/` | terisi ≥ 80% (Tugas) atau ≥ 90% (Kritis) |
| `/var/run/reboot-required` | pembaruan yang menunggu restart |

> Agar log kernel bisa dibaca, pengguna harus ada di grup `adm` (default pada akun pertama Ubuntu).
> Jika tidak, aplikasi menampilkan catatan di halaman Ringkasan.

## Instalasi (paket .deb)

Unduh `.deb` terbaru dari halaman **Releases**, lalu:

```bash
sudo apt install ./crash-center_*_amd64.deb
```

Buka dari menu aplikasi (**Sistem → Crash Center**) atau jalankan `crash-center`.
Dependensi runtime (`libgtk-3-0`, `pkexec`) dipasang otomatis oleh `apt`.

## Kebutuhan

| Kebutuhan | Keterangan |
|---|---|
| OS | Ubuntu / Xubuntu 22.04 atau lebih baru, `amd64` |
| Desktop | XFCE (GTK3 juga jalan di desktop lain) |
| Runtime | `libgtk-3-0`, `pkexec` (polkit); disarankan `systemd` (journalctl) dan `apport` |

## Build dari sumber

```bash
git clone https://github.com/USERNAME/crash-center.git
cd crash-center

sudo apt update
sudo apt install -y build-essential pkg-config libgtk-3-dev curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # jika Rust belum ada
. "$HOME/.cargo/env"

make deb
sudo apt install ./target/debian/crash-center_*.deb
```

| Perintah | Fungsi |
|---|---|
| `make run` | Jalankan aplikasi (debug) |
| `make demo` | Jalankan dengan **data contoh** (untuk melihat tampilan) |
| `make test` | Unit test + tes CLI |
| `make lint` / `make fmt` | clippy / rustfmt |
| `make deb` | Bangun paket `.deb` |

## Penggunaan lewat terminal

```bash
crash-center            # buka aplikasi
crash-center --scan     # cetak hasil pemindaian ke terminal
crash-center --demo     # data contoh (tidak menyimpan apa pun)
```

## Keamanan

- Aplikasi **tidak** menjalankan perintah bebas. Hanya daftar aksi tetap: muat ulang panel/window manager,
  `systemctl restart <unit>`, `dpkg --configure -a`, `apt-get install -f`, `apt-get install --only-upgrade <paket>`,
  `apt-get clean`, dan restart.
- Perintah dijalankan **tanpa shell** (argumen eksplisit), nama paket/unit divalidasi ketat, dan setiap eksekusi
  didahului dialog konfirmasi yang menampilkan perintahnya.
- Tidak ada layanan latar belakang dan tidak ada koneksi jaringan.

## Batasan

- Deteksi bersifat **berbasis aturan** (pola log), bukan analisis mendalam; penyebab yang ditampilkan adalah
  kemungkinan umum, bukan kepastian.
- Hanya 30 hari terakhir yang dipindai; crash berulang pada aplikasi yang sama digabung menjadi satu laporan.
- "Tandai selesai" menyembunyikan laporan sampai terjadi kejadian baru pada aplikasi/komponen yang sama.
- Pemindaian dijalankan saat aplikasi dibuka, saat tombol **Pindai ulang** ditekan, dan saat jendela kembali fokus
  setelah > 2 menit.

## Struktur proyek

```
src/
  collect.rs   pemindaian & parser (journal, apport, systemd, dpkg, disk, memori)
  kb.rs        basis pengetahuan: penyebab + langkah penanganan
  actions.rs   aksi perbaikan yang diizinkan (tanpa shell, tervalidasi)
  state.rs     tema, laporan selesai, riwayat (~/.local/share/crash-center/state.json)
  model.rs fmt.rs demo.rs
  main.rs      CLI (--scan / --demo) + GUI GTK3
  ui/          jendela, halaman, tema terang/gelap (style.css)
data/          desktop entry & ikon
tests/cli.rs   tes CLI
.github/       CI & rilis otomatis (.deb)
```

## Rilis

```bash
git tag v0.1.0 && git push origin v0.1.0   # GitHub Actions membangun .deb dan membuat rilis
```

## Lisensi

[MIT](LICENSE)
