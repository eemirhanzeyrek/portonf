# portonf

[![CI](https://github.com/eemirhanzeyrek/portonf/actions/workflows/ci.yml/badge.svg)](https://github.com/eemirhanzeyrek/portonf/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/eemirhanzeyrek/portonf)](https://github.com/eemirhanzeyrek/portonf/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**Inspect Active Ports & Stop Stuck Processes Safely.**

`portonf` is a fast, lightweight terminal UI (TUI) written in Rust that eliminates the manual `lsof -i :3000` and `kill -9 <PID>` loop. It discovers occupied ports, identifies the actual developer project and framework behind each process, hides critical OS background daemons by default, and lets you terminate processes safely with a single keystroke.

---

## What It Does

`portonf` combines native OS port discovery, project manifest analysis, and a responsive Ratatui interface so you always know what is running on your machine before stopping it:

1. **Smart Project & Context Detection (`src/context.rs`)**
   - Reads each process's working directory (`cwd`) and walks up to locate `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, or `.git`.
   - Displays meaningful project names and frameworks (Next.js, Vite, NestJS, Nuxt, Astro, Express, FastAPI, Django, Rust, Go, PostgreSQL, Redis, MongoDB, Docker, OrbStack) instead of generic `node` or `python3` entries.
   - Automatically classifies processes into `Dev`, `DB`, `Container`, `System`, and `Other` categories.
2. **Safe System Process Filtering**
   - Hides critical macOS background services (`ControlCenter`, `rapportd`, `mDNSResponder`, `AirPlayXPCHelper`, `/System/`, `/usr/libexec/`, and root/system daemons) by default to prevent accidental termination.
   - Press `s` to toggle system ports on anytime. Attempting to signal a system or root-owned process always triggers an explicit confirmation dialog.
3. **Interactive TUI & Bulk Process Control (`src/ui/`, `src/app.rs`)**
   - Navigate with arrow keys or Vim bindings (`j` / `k`, `g` / `G`), filter live by port, project, process, PID, or command (`/`), and cycle categories (`Tab`).
   - Focuses on TCP `LISTEN` ports by default, with an optional UDP toggle (`u`).
   - Send graceful `SIGTERM` (`x` / `Enter`), force kill with `SIGKILL` (`X`, with confirmation), or mark multiple ports with `Space` for bulk cleanup.
4. **Live Resource & Process Details**
   - Continuously refreshes every 2 seconds (configurable) while keeping your cursor locked to the selected process.
   - Bottom inspection panel shows working directory, full launch command, bind address (with IPv4/IPv6 deduplication), user, CPU %, RAM usage, and uptime.
5. **Non-Interactive List Mode (`--list`)**
   - Run `portonf --list` for a clean plain-text table suitable for quick terminal checks, piping, or shell scripts.

---

## Installation

### Pre-Built Binaries (macOS)

Download the latest release archive from [GitHub Releases](https://github.com/eemirhanzeyrek/portonf/releases) (`aarch64-apple-darwin` for Apple Silicon or `x86_64-apple-darwin` for Intel):

```bash
tar -xzf portonf-v0.1.0-aarch64-apple-darwin.tar.gz
cd portonf-v0.1.0-aarch64-apple-darwin
sudo mv portonf /usr/local/bin/
```

### Build from Source (Rust / Cargo)

Requires Rust 1.75+:

```bash
git clone https://github.com/eemirhanzeyrek/portonf.git
cd portonf
cargo install --path .
```

### Platform Support

| Platform | Status | Backend |
| :--- | :--- | :--- |
| **macOS** (Apple Silicon & Intel) | Supported (`v0.1.0`) | `lsof` + `sysinfo` (`libproc`) + POSIX signals |
| **Linux** | Planned (`v0.2.0`) | Native `/proc/net/tcp` + `/proc/<pid>/fd` |
| **Windows** | Planned (`v0.2.0`) | Native Win32 `GetExtendedTcpTable` |

---

## Usage

Launch the interactive TUI:

```bash
portonf
```

### CLI Options

```bash
# Start with system/OS background ports visible
portonf --all

# Include UDP sockets alongside TCP LISTEN ports
portonf --udp

# Print active ports once in plain text and exit
portonf --list

# Custom auto-refresh interval (in milliseconds, default: 2000)
portonf --interval 1000
```

#### Example `--list` Output

```text
PORT    PROTO PROJECT / CONTEXT            TYPE       PROCESS         PID      RAM       COMMAND
------------------------------------------------------------------------------------------------------------
3000    TCP   my-storefront (Next.js)      Dev        node            18492    142 MB    next dev
5173    TCP   admin-dashboard (Vite)       Dev        node            22910    94 MB     vite --port 5173
5432    TCP   postgres (PostgreSQL)        DB         postgres        9104     68 MB     postgres -D /opt/homebrew/var/postgresql
8080    TCP   ecommerce-api (NestJS)       Dev        node            21044    118 MB    nest start --watch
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
| `/` | Live search by port, project, process, PID, or command |
| `s` | Toggle system/OS background ports |
| `u` | Toggle UDP sockets |
| `Tab` | Cycle category filter (`All` / `Dev` / `DB` / `Container` / `Other`) |
| `r` | Refresh port list immediately |
| `?` | Show help dialog |
| `q` / `Ctrl+C` | Quit |

---

## Repository Structure

```text
portonf/
├── Cargo.toml                  # Crate manifest, dependencies & optimized release profile
├── Cargo.lock                  # Reproducible dependency lockfile
├── README.md                   # Documentation
├── LICENSE                     # MIT License
├── .gitignore                  # Build, OS, IDE & secret exclusions
├── .github/
│   └── workflows/
│       ├── ci.yml              # Automated rustfmt, clippy, test & release build CI
│       └── release.yml         # Automated macOS (arm64 + x64) GitHub Releases on v* tags
└── src/
    ├── main.rs                 # CLI argument parsing, terminal lifecycle & event loop
    ├── app.rs                  # Application state, filtering, multi-select & kill workflow
    ├── model.rs                # Domain types (PortEntry, Protocol, ProcessCategory, KillSignal)
    ├── context.rs              # Project/framework manifest detection & system process classifier
    ├── ui/
    │   ├── mod.rs              # Ratatui layout, table, detail pane, search bar & modals
    │   └── theme.rs            # Color palette and widget styles
    └── platform/
        ├── mod.rs              # Cross-platform PortScanner trait & OS factory
        ├── macos.rs            # macOS scanner (lsof + sysinfo/libproc + POSIX signals)
        ├── linux.rs            # Linux scanner stub (planned for v0.2.0)
        └── windows.rs          # Windows scanner stub (planned for v0.2.0)
```

---

## License

portonf is available under the MIT license. See the [LICENSE](LICENSE) file for more info.

## Authors

[@eemirhanzeyrek](https://github.com/eemirhanzeyrek)
