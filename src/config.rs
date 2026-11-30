use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

/// Available accent color themes for the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeName {
    #[default]
    Cyan,
    Emerald,
    Amber,
    Rose,
    Mono,
}

impl ThemeName {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "emerald" | "green" => ThemeName::Emerald,
            "amber" | "yellow" | "gold" => ThemeName::Amber,
            "rose" | "magenta" | "pink" => ThemeName::Rose,
            "mono" | "minimal" | "white" => ThemeName::Mono,
            _ => ThemeName::Cyan,
        }
    }

    pub fn next(self) -> Self {
        match self {
            ThemeName::Cyan => ThemeName::Emerald,
            ThemeName::Emerald => ThemeName::Amber,
            ThemeName::Amber => ThemeName::Rose,
            ThemeName::Rose => ThemeName::Mono,
            ThemeName::Mono => ThemeName::Cyan,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Cyan => "Cyan",
            ThemeName::Emerald => "Emerald",
            ThemeName::Amber => "Amber",
            ThemeName::Rose => "Rose",
            ThemeName::Mono => "Mono",
        }
    }
}

/// User configuration loaded from `~/.config/portonf/config.toml`.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub refresh_interval_ms: u64,
    pub show_system: bool,
    pub include_udp: bool,
    pub theme: ThemeName,
    pub ignore_ports: Vec<u16>,
    pub ignore_processes: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            refresh_interval_ms: 2000,
            show_system: false,
            include_udp: false,
            theme: ThemeName::Cyan,
            ignore_ports: Vec::new(),
            ignore_processes: Vec::new(),
        }
    }
}

impl AppConfig {
    /// Resolve the standard config file path for the current OS.
    pub fn default_path() -> Option<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            std::env::var_os("APPDATA")
                .map(|dir| PathBuf::from(dir).join("portonf").join("config.toml"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
                return Some(PathBuf::from(xdg).join("portonf").join("config.toml"));
            }
            std::env::var_os("HOME").map(|home| {
                PathBuf::from(home)
                    .join(".config")
                    .join("portonf")
                    .join("config.toml")
            })
        }
    }

    /// Load configuration if present, otherwise return defaults.
    pub fn load() -> Self {
        let Some(path) = Self::default_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse_toml(&raw)
    }

    /// Write a documented starter config file to the default config path.
    pub fn write_default_file() -> Result<PathBuf> {
        let path = Self::default_path()
            .context("Could not determine home/config directory for portonf")?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create {}", parent.display()))?;
        }
        fs::write(&path, DEFAULT_CONFIG_TEMPLATE)
            .with_context(|| format!("Failed to write {}", path.display()))?;
        Ok(path)
    }

    /// Lightweight TOML parser for flat key-value settings.
    pub fn parse_toml(raw: &str) -> Self {
        let mut cfg = Self::default();

        for line in raw.lines() {
            // Strip inline comments
            let clean = line.split('#').next().unwrap_or("").trim();
            if clean.is_empty() || clean.starts_with('[') {
                continue;
            }
            let Some((key, val)) = clean.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();

            match key {
                "refresh_interval_ms" => {
                    if let Ok(ms) = val.parse::<u64>() {
                        cfg.refresh_interval_ms = ms.max(500);
                    }
                }
                "show_system" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.show_system = b;
                    }
                }
                "include_udp" => {
                    if let Ok(b) = val.parse::<bool>() {
                        cfg.include_udp = b;
                    }
                }
                "theme" => {
                    let unquoted = val.trim_matches('"').trim_matches('\'');
                    cfg.theme = ThemeName::from_str_lossy(unquoted);
                }
                "ignore_ports" => {
                    cfg.ignore_ports = parse_u16_array(val);
                }
                "ignore_processes" => {
                    cfg.ignore_processes = parse_string_array(val);
                }
                _ => {}
            }
        }

        cfg
    }
}

fn parse_u16_array(val: &str) -> Vec<u16> {
    let inner = val.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .filter_map(|item| item.trim().parse::<u16>().ok())
        .collect()
}

fn parse_string_array(val: &str) -> Vec<String> {
    let inner = val.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|item| {
            item.trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

const DEFAULT_CONFIG_TEMPLATE: &str = r#"# portonf configuration file
# Location: ~/.config/portonf/config.toml (Windows: %APPDATA%\portonf\config.toml)

# Auto-refresh interval in milliseconds (minimum: 500)
refresh_interval_ms = 2000

# Show system/OS background ports on startup
show_system = false

# Include UDP sockets by default
include_udp = false

# Accent theme: "cyan", "emerald", "amber", "rose", or "mono"
theme = "cyan"

# Extra ports to always hide unless system ports are toggled on
ignore_ports = []

# Extra process names (case-insensitive) to always hide by default
ignore_processes = []
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_config_toml() {
        let raw = r#"
# User overrides
refresh_interval_ms = 1200
show_system = true
include_udp = true
theme = "emerald"
ignore_ports = [5000, 7000]
ignore_processes = ["MyDaemon", "helper"]
"#;
        let cfg = AppConfig::parse_toml(raw);
        assert_eq!(cfg.refresh_interval_ms, 1200);
        assert!(cfg.show_system);
        assert!(cfg.include_udp);
        assert_eq!(cfg.theme, ThemeName::Emerald);
        assert_eq!(cfg.ignore_ports, vec![5000, 7000]);
        assert_eq!(cfg.ignore_processes, vec!["mydaemon", "helper"]);
    }
}
