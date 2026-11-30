# Contributing to portonf

Thank you for considering contributing to `portonf`! All contributions, from bug reports and documentation improvements to new framework detectors and platform enhancements, are welcome.

## Development Setup

Requirements:
- Rust stable toolchain (1.75+)

```bash
git clone https://github.com/eemirhanzeyrek/portonf.git
cd portonf
cargo test
cargo run
```

## Before Opening a Pull Request

Please run the exact checks that GitHub Actions CI enforces:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Commit Messages

We follow [Conventional Commits](https://www.conventionalcommits.org/):
- `feat:` for new user-facing features
- `fix:` for bug fixes
- `docs:` for documentation updates
- `refactor:` for internal code improvements
- `test:` for adding or updating tests
- `chore:` for build/CI/maintenance tasks

## Where to Contribute

- **Framework & Project Detectors:** Add new manifest or runtime detectors in `src/context.rs`.
- **Platform Backends:** Improve macOS (`src/platform/macos.rs`), Linux (`src/platform/linux.rs`), or Windows (`src/platform/windows.rs`) scanning and enrichment.
- **TUI & UX:** Enhance layout, accessibility, or keyboard ergonomics in `src/ui/` and `src/app.rs`.
