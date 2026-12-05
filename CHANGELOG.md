# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.1] - 2026-12-05

### Fixed
- Prevented short process-name prefix false positives in `src/context.rs` (e.g., `Google Chrome` matching `go` or `system-api` matching `system`), added clean `.exe` normalization for Windows, and checked `USERPROFILE` alongside `HOME` for generic directory detection.
- Made `portonf list` honor `config.toml` settings (`show_system`, `include_udp`, `ignore_ports`, `ignore_processes`).
- Added Linux ARM64 (`aarch64-unknown-linux-gnu`) support to `install.sh`.
- Deduplicated and filtered parent PIDs before secondary `sysinfo` refresh across macOS, Linux, and Windows scanners.

## [0.5.0] - 2026-11-30

### Added
- Mouse support in the TUI: click any row to select it and use the scroll wheel to navigate.
- One-key URL clipboard copy (`y`) copying `http://localhost:<port>` using native OS clipboard utilities (`pbcopy`, `wl-copy`/`xclip`/`xsel`, `clip`).
- Parent process (`PPID` + parent name) tracking across macOS, Linux, and Windows, displayed in the TUI details panel, `portonf find`, and `--json` output.
- `portonf check <PORT>` CLI subcommand (`--udp`, `--quiet`) returning exit code `0` when free and `1` when occupied for CI/script checks.
- `portonf completions <SHELL>` (`bash`, `zsh`, `fish`, `powershell`, `elvish`) powered by `clap_complete`.
- `crates.io` packaging metadata and verified release tarball (`cargo package`).
- Real terminal demo GIF (`assets/demo.gif`) recorded with VHS and embedded in `README.md`.

## [0.4.0] - 2026-11-30

### Added
- Configuration file support (`src/config.rs`) reading `~/.config/portonf/config.toml` (`%APPDATA%\portonf\config.toml` on Windows) for custom refresh interval, default toggles, accent theme, `ignore_ports`, and `ignore_processes`, plus `portonf init-config`.
- Interactive TUI sorting by `Port`, `RAM`, `CPU`, `PID`, or `Project` (`S` to cycle column, `v` to reverse order) with `▲`/`▼` indicators and a dedicated `CPU` column.
- Open in browser (`o`) to launch `http://localhost:<port>` in the default OS browser.
- Live accent theme switcher (`t`) supporting `Cyan`, `Emerald`, `Amber`, `Rose`, and `Mono`.
- One-line shell installer (`install.sh`) with SHA-256 verification for macOS & Linux and Homebrew formula (`Formula/portonf.rb`).
- Open-source community files (`CONTRIBUTING.md`, GitHub YAML issue templates, PR template) and Charmbracelet VHS demo script (`assets/demo.tape`).

## [0.3.0] - 2026-11-30

### Added
- Docker and OrbStack container port mapping (`src/docker.rs`): resolves published host ports to actual container names and images (e.g. `my-postgres-1 (Docker · postgres:16)`).
- Quick CLI subcommands for non-interactive workflows and scripting:
  - `portonf find <PORT>` (with `--udp` and `--json`)
  - `portonf kill <PORT>...` (with `--force`, `--udp`, and `--yes` safety override)
  - `portonf list` (with `--all`, `--udp`, and `--json`)
- In-place process restart (`R`) in the TUI with a confirmation modal showing the exact working directory and launch command before stopping and relaunching detached.

## [0.2.0] - 2026-11-30

### Added
- Native Linux port scanner reading `/proc/net/{tcp,tcp6,udp,udp6}` and `/proc/<pid>/fd` socket inodes directly in Rust with POSIX signal control (`src/platform/linux.rs`).
- Native Windows port scanner using Win32 IP Helper API (`GetExtendedTcpTable`, `GetExtendedUdpTable`) via `windows-sys` and safe `TerminateProcess` handling (`src/platform/windows.rs`).
- Cross-platform system process filtering for Linux (`systemd-resolved`, `avahi-daemon`, `sshd`) and Windows (`System`, `svchost.exe`, `lsass.exe`).
- Multi-platform GitHub Actions CI matrix (`macos-latest`, `ubuntu-latest`, `windows-latest`).
- Automated multi-platform GitHub Release workflow publishing binaries and SHA-256 checksums for macOS (Apple Silicon & Intel), Linux (x86_64), and Windows (x86_64).

### Changed
- Updated `README.md` with badges, usage examples, platform support matrix, and full repository tree.

## [0.1.0] - 2026-11-30

### Added
- Initial macOS interactive TUI built with Rust, Ratatui, Crossterm, and `sysinfo`.
- Smart project and framework detection from `package.json`, `Cargo.toml`, `go.mod`, `pyproject.toml`, and `.git`.
- Safe default hiding of macOS system background services (`ControlCenter`, `rapportd`, `mDNSResponder`, `AirPlayXPCHelper`) with one-key toggle (`s`) and safety confirmation modals.
- Live search (`/`), category filtering (`Tab`), TCP `LISTEN` + optional UDP toggle (`u`), multi-select bulk cleanup (`Space`), graceful `SIGTERM` (`x`), and force `SIGKILL` (`X`).
- Process details panel showing working directory, full command, bind address, user, CPU %, RAM usage, and uptime.
- Non-interactive plain-text `--list` CLI mode.

[0.5.1]: https://github.com/eemirhanzeyrek/portonf/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/eemirhanzeyrek/portonf/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/eemirhanzeyrek/portonf/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/eemirhanzeyrek/portonf/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/eemirhanzeyrek/portonf/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/eemirhanzeyrek/portonf/releases/tag/v0.1.0
