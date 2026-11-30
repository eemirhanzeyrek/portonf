# portonf

**An interactive terminal UI (TUI) for inspecting and managing active network ports and developer processes.**

Stop running `lsof -i :3000` and `kill -9 <PID>` by hand. `portonf` shows you which ports are occupied, identifies the actual project and framework behind each process, hides noisy OS background services by default, and lets you terminate processes safely with a single keystroke.

---

## Features

- **Smart Project & Context Detection**: Reads each process's working directory and inspects `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, or `.git` to display meaningful project names and frameworks (Next.js, Vite, NestJS, FastAPI, Rust, Go, PostgreSQL, Redis, Docker, etc.) instead of just `node` or `python3`.
- **Safe System Process Filtering**: Automatically hides critical macOS background daemons (`ControlCenter`, `rapportd`, `mDNSResponder`, `AirPlayXPCHelper`, etc.) by default. Press `s` to toggle them on anytime, with a safety confirmation modal if you attempt to signal a system or root-owned process.
- **Category Grouping & Live Search**: Filter instantly by port, project name, process, PID, or command (`/`), or cycle categories (`All`, `Dev`, `DB`, `Container`, `Other`) with `Tab`.
- **TCP + Optional UDP**: Focuses on TCP `LISTEN` ports by default; press `u` to toggle UDP sockets.
- **One-Key & Bulk Process Control**: Gracefully stop a process with `SIGTERM` (`x`), force kill with `SIGKILL` (`X`), or mark multiple ports with `Space` for bulk cleanup.
- **Live Resource Details**: Inspect working directory, full command line, bind address, user, CPU %, RAM usage, and uptime for the selected port.
- **Non-Interactive List Mode**: Run `portonf --list` for a clean plain-text table in scripts or quick checks.

---

## Installation

### From Source (Rust / Cargo)

```bash
git clone https://github.com/eemirhanzeyrek/portonf.git
cd portonf
cargo install --path .
```

> **Platform Support:** `v0.1.0` targets **macOS**. Cross-platform support for **Linux** (`/proc/net/tcp`) and **Windows** (`GetExtendedTcpTable`) is planned for `v0.2.0` via the modular `src/platform/` scanner architecture.

---

## Usage

Launch the interactive TUI:

```bash
portonf
```

### CLI Options

```text
Usage: portonf [OPTIONS]

Options:
  -a, --all                      Show system/OS background ports on startup
  -u, --udp                      Include UDP sockets in addition to TCP listening ports
  -l, --list                     Print active ports once in plain text and exit
  -i, --interval <INTERVAL_MS>   Auto-refresh interval in milliseconds [default: 2000]
  -h, --help                     Print help
  -V, --version                  Print version
```

### Keyboard Shortcuts

| Key | Action |
| :--- | :--- |
| `↑` / `↓` or `j` / `k` | Navigate ports |
| `g` / `G` | Jump to top / bottom |
| `Space` | Toggle multi-select on current port |
| `c` | Clear multi-selection |
| `x` / `Enter` | Gracefully terminate (`SIGTERM`) |
| `X` | Force kill (`SIGKILL`, with confirmation) |
| `/` | Live filter by port, project, process, PID, or command |
| `s` | Toggle system/OS background ports |
| `u` | Toggle UDP sockets |
| `Tab` | Cycle category filter (`All` / `Dev` / `DB` / `Container` / `Other`) |
| `r` | Refresh immediately |
| `?` | Show help dialog |
| `q` / `Ctrl+C` | Quit |

---

## Architecture

```text
src/
├── main.rs            # CLI argument parsing, terminal lifecycle, event loop
├── app.rs             # Application state, filtering, multi-select, kill workflow
├── model.rs           # Domain types (PortEntry, Protocol, ProcessCategory, KillSignal)
├── context.rs         # Project/framework manifest detection & system process classification
├── ui/
│   ├── mod.rs         # Ratatui layout, table, detail pane, search bar, modals
│   └── theme.rs       # Color palette and widget styles
└── platform/
    ├── mod.rs         # Cross-platform PortScanner trait
    ├── macos.rs       # macOS implementation (lsof + sysinfo/libproc + POSIX signals)
    ├── linux.rs       # Planned for v0.2.0
    └── windows.rs     # Planned for v0.2.0
```

---

## Roadmap

- [x] **v0.1.0**: macOS TUI, smart project/framework detection, system process filtering, TCP/UDP toggle, bulk kill, confirmation modals, `--list` mode.
- [ ] **v0.2.0**: Native Linux (`/proc/net/tcp`) & Windows (`GetExtendedTcpTable`) scanners, GitHub Actions CI, automated binary releases (`cargo-dist`), Homebrew tap.
- [ ] **v0.3.0**: Docker/OrbStack container name mapping, process restart support, custom color themes & config file.

---

## License

MIT — see [LICENSE](LICENSE) for details.
