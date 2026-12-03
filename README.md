# portonf

[![CI](https://github.com/eemirhanzeyrek/portonf/actions/workflows/ci.yml/badge.svg)](https://github.com/eemirhanzeyrek/portonf/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/eemirhanzeyrek/portonf)](https://github.com/eemirhanzeyrek/portonf/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

![portonf cover](assets/cover.png)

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
   - Hides critical OS background services by default across macOS (`ControlCenter`, `rapportd`, `mDNSResponder`, `AirPlayXPCHelper`), Linux (`systemd-resolved`, `avahi-daemon`, `sshd`), and Windows (`System`, `svchost.exe`, `lsass.exe`) to prevent accidental termination.
   - Press `s` to toggle system ports on anytime. Attempting to signal a system or root-owned process always triggers an explicit confirmation dialog.
3. **Interactive TUI, Process Restart & Bulk Control (`src/ui/`, `src/app.rs`)**
   - Navigate with arrow keys or Vim bindings (`j` / `k`, `g` / `G`), filter live by port, project, process, PID, or command (`/`), and cycle categories (`Tab`).
   - Focuses on TCP `LISTEN` ports by default, with an optional UDP toggle (`u`).
   - Send graceful `SIGTERM` (`x` / `Enter`), force kill with `SIGKILL` (`X`, with confirmation), restart developer processes in their original working directory (`R`, with confirmation), or mark multiple ports with `Space` for bulk cleanup.
4. **Docker & Container Port Mapping (`src/docker.rs`)**
   - Automatically detects published Docker/OrbStack container ports and displays the real container name and image (e.g., `my-postgres-1 (Docker · postgres:16)`) instead of a generic proxy process.
5. **Quick CLI Subcommands & JSON Output**
   - Use `portonf find <PORT>`, `portonf kill <PORT>...`, and `portonf list --json` directly from the terminal or scripts without entering the TUI.

---

## Installation

### Homebrew (macOS & Linux)

```bash
brew install eemirhanzeyrek/tap/portonf
```

### Quick Install Script (macOS & Linux)

Downloads the latest verified release binary and installs it to `/usr/local/bin` (or `~/.local/bin`):

```bash
curl -fsSL https://raw.githubusercontent.com/eemirhanzeyrek/portonf/main/install.sh | sh
```

### Pre-Built Binaries (macOS, Linux & Windows)

Download the latest release archive for your platform from [GitHub Releases](https://github.com/eemirhanzeyrek/portonf/releases):

- **macOS (Apple Silicon):** `portonf-v0.5.0-aarch64-apple-darwin.tar.gz`
- **macOS (Intel):** `portonf-v0.5.0-x86_64-apple-darwin.tar.gz`
- **Linux (x86_64):** `portonf-v0.5.0-x86_64-unknown-linux-gnu.tar.gz`
- **Windows (x86_64):** `portonf-v0.5.0-x86_64-pc-windows-msvc.zip`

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
| **macOS** (Apple Silicon & Intel) | Supported | `lsof` + `sysinfo` (`libproc`) + POSIX signals |
| **Linux** (x86_64) | Supported | Native `/proc/net/{tcp,tcp6,udp,udp6}` + `/proc/<pid>/fd` + POSIX signals |
| **Windows** (x86_64) | Supported | Native Win32 `GetExtendedTcpTable` / `GetExtendedUdpTable` + `TerminateProcess` |

---

## Usage

Launch the interactive TUI:

```bash
portonf
```

![portonf interactive demo](assets/demo.gif)

### CLI Commands & Options

```bash
# List active ports in plain text or JSON
portonf list
portonf list --all --udp --json

# Inspect what is running on a specific port
portonf find 3000
portonf find 5432 --json

# Terminate process(es) on one or more ports
portonf kill 3000
portonf kill 3000 8080 --force

# Check if a port is free (exit 0) or in use (exit 1) for scripts & CI
portonf check 3000
portonf check 3000 --quiet

# Generate shell completions (zsh, bash, fish, powershell, elvish)
portonf completions zsh > _portonf

# Generate a starter config file (~/.config/portonf/config.toml)
portonf init-config

# Launch TUI with custom startup options
portonf --all --udp --interval 1000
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
| `R` | Restart process in original directory (with confirmation) |
| `o` | Open `http://localhost:<port>` in default browser |
| `y` | Copy `http://localhost:<port>` to clipboard |
| `Mouse` | Click row to select / scroll wheel to navigate |
| `/` | Live search by port, project, process, PID, or command |
| `S` / `v` | Cycle sort column (`Port`/`RAM`/`CPU`/`PID`/`Project`) / reverse order |
| `s` | Toggle system/ignored background ports |
| `u` | Toggle UDP sockets |
| `Tab` | Cycle category filter (`All` / `Dev` / `DB` / `Container` / `Other`) |
| `t` | Cycle accent theme (`Cyan` / `Emerald` / `Amber` / `Rose` / `Mono`) |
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
├── CHANGELOG.md                # Release history (Keep a Changelog)
├── CONTRIBUTING.md             # Contributor guide & development workflow
├── LICENSE                     # MIT License
├── .gitignore                  # Build, OS, IDE & secret exclusions
├── install.sh                  # One-line macOS & Linux installer with SHA-256 verification
├── Formula/
│   └── portonf.rb              # Homebrew formula
├── assets/
│   ├── cover.png               # Project hero banner & social preview
│   ├── demo.gif                # Live terminal recording
│   └── demo.tape               # Charmbracelet VHS script for recording README demo GIF
├── .github/
│   ├── ISSUE_TEMPLATE/         # Bug report & feature request forms
│   ├── PULL_REQUEST_TEMPLATE.md
│   └── workflows/
│       ├── ci.yml              # Automated rustfmt, clippy, test & release build CI (macOS, Linux, Windows)
│       └── release.yml         # Automated multi-platform GitHub Releases on v* tags
└── src/
    ├── main.rs                 # CLI subcommands, argument parsing, terminal lifecycle & event loop
    ├── app.rs                  # Application state, sorting, filtering, multi-select & kill/restart
    ├── config.rs               # User config loader (~/.config/portonf/config.toml) & theme enum
    ├── model.rs                # Domain types (PortEntry, Protocol, ProcessCategory, KillSignal)
    ├── context.rs              # Project/framework manifest detection & system process classifier
    ├── docker.rs               # Docker/OrbStack container port mapping via `docker ps`
    ├── ui/
    │   ├── mod.rs              # Ratatui layout, table, detail pane, search bar & modals
    │   └── theme.rs            # Color palette and widget styles
    └── platform/
        ├── mod.rs              # Cross-platform PortScanner trait & OS factory
        ├── macos.rs            # macOS scanner (lsof + sysinfo/libproc + POSIX signals)
        ├── linux.rs            # Linux scanner (native /proc/net + /proc/<pid>/fd + POSIX signals)
        └── windows.rs          # Windows scanner (native Win32 IP Helper API + TerminateProcess)
```

---

## License

portonf is available under the MIT license. See the [LICENSE](LICENSE) file for more info.

## Authors

[@eemirhanzeyrek](https://github.com/eemirhanzeyrek)
