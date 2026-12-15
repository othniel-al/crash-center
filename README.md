# Crash Center

A crash & system health center for **Ubuntu XFCE** (Xubuntu / Ubuntu + XFCE), written in **Rust** and **GTK3**.
It collects application crashes and system issues, explains **why they happened**, provides **one-click remediation steps**, and keeps a **fix history**—all in a responsive UI with **light and dark themes**.

| Light | Dark |
|---|---|
| ![Crash reports (light)](docs/laporan-terang.png) | ![Crash reports (dark)](docs/laporan-gelap.png) |
| ![Summary (light)](docs/ringkasan-terang.png) | ![History (dark)](docs/riwayat-gelap.png) |

## Features

- **Health summary**: overall system status, 7-day crash count, open action items, disk and memory usage
- **Crash reports**: incident list (Critical / Warning / Task / Resolved) with details, root causes, and fix steps
- **One-click fixes**: automated steps run sequentially (with confirmation); manual steps remain clear checklists
- **Fix history**: tracks what ran, when, auto vs. manual, and success/failure with filters
- **Responsive layout**: adapts to window width (switches sidebar to a compact top bar and master-detail to single-pane navigation on narrow windows)
- **Light/dark theme**: follows system preference or toggles from the header bar
- Runs as a **regular user**; only privileged steps (`apt`/`dpkg`/`systemctl`) prompt for a password via `pkexec`

## What It Detects

| Source | What is checked |
|---|---|
| Kernel logs (`journalctl -k`, 30 days) | application segfaults, OOM killer, GPU hangs (`i915`/`amdgpu`/`nouveau`) |
| Apport reports (`/var/crash/*.crash`) | application crashes: package, signal, timestamp |
| `systemctl --failed` | failed systemd units |
| `dpkg --audit` | broken / unconfigured packages |
| `/` disk usage | ≥ 80% (Task) or ≥ 90% (Critical) |
| `/var/run/reboot-required` | pending system updates requiring a reboot |

> To read kernel logs, your user must belong to the `adm` group (enabled by default for the first Ubuntu user).
> Otherwise, the app displays a notice on the Summary page.

## Installation

### Quick install (1 command from GitHub Releases)

```bash
curl -fsSL https://raw.githubusercontent.com/othniel-al/crash-center/main/scripts/install.sh | bash
```

### Manual install (`.deb` package)

Download the latest `.deb` from the **Releases** page, then run:

```bash
sudo apt install ./crash-center_*_amd64.deb
```

Launch from the application menu (**System → Crash Center**) or run `crash-center`.
Runtime dependencies (`libgtk-3-0`, `pkexec`) are installed automatically by `apt`.

To uninstall:

```bash
sudo apt remove crash-center
```

## Requirements

| Requirement | Details |
|---|---|
| OS | Ubuntu / Xubuntu 22.04 or newer, `amd64` |
| Desktop | XFCE (GTK3 also works on other desktop environments) |
| Runtime | `libgtk-3-0`, `pkexec` (polkit); `systemd` (`journalctl`) and `apport` recommended |

## Build & Install from Source

```bash
git clone https://github.com/othniel-al/crash-center.git
cd crash-center
make install
```

`make install` automatically installs build dependencies (`build-essential`, `pkg-config`, `libgtk-3-dev`, and `rustup` if missing), builds the `.deb` package, and installs it with `apt`.

| Command | Purpose |
|---|---|
| `make install` | Install build deps, build `.deb`, and install via `apt` |
| `make uninstall` | Remove the `crash-center` package |
| `make run` | Run the app (debug) |
| `make demo` | Run with **sample data** (preview UI without system changes) |
| `make test` | Run unit tests + CLI tests |
| `make lint` / `make fmt` | Run `clippy` / `rustfmt` |
| `make deb` | Build the `.deb` package |

## CLI Usage

```bash
crash-center            # launch GUI
crash-center --scan     # print scan results to terminal
crash-center --demo     # launch with sample data (does not save state)
```

## Security

- The app **never** executes arbitrary commands. Only a fixed allowlist of actions is supported: reloading the panel/window manager,
  `systemctl restart <unit>`, `dpkg --configure -a`, `apt-get install -f`, `apt-get install --only-upgrade <package>`,
  `apt-get clean`, and rebooting.
- Commands run **without a shell** (explicit argument arrays), package/unit names are strictly validated, and every execution
  requires confirmation in a dialog showing the exact commands.
- No background daemon and no network connections.

## Limitations

- Detection is **rule-based** (log pattern matching), not deep root-cause analysis; displayed causes are common explanations.
- Only the last 30 days are scanned; repeated crashes for the same app/component are grouped into one report.
- "Mark done" hides a report until a new incident occurs for the same app/component.
- Scans run on startup, when **Rescan** is clicked, and when the window regains focus after > 2 minutes.

## Project Structure

```
src/
  collect.rs   system scanner & parsers (journal, apport, systemd, dpkg, disk, memory)
  kb.rs        knowledge base: root causes + remediation steps
  actions.rs   allowlisted remediation actions (no shell, validated)
  state.rs     theme, resolved reports, history (~/.local/share/crash-center/state.json)
  model.rs fmt.rs demo.rs
  main.rs      CLI (--scan / --demo) + GTK3 GUI
  ui/          window, pages, light/dark theme (style.css)
data/          desktop entry & icon
scripts/       dependency & one-command installer scripts (install.sh)
tests/cli.rs   CLI integration tests
.github/       CI & automated .deb releases
```

## License

[MIT](LICENSE)
