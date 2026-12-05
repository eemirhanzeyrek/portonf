use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::model::ProcessCategory;

/// Result of analyzing a process's working directory, command, and binary path.
#[derive(Debug, Clone, Default)]
pub struct ProcessContext {
    pub project_name: Option<String>,
    pub framework: Option<String>,
    pub category: ProcessCategory,
    pub is_system: bool,
}

/// Known macOS / OS background daemons that should be hidden by default
/// to protect users from accidentally terminating critical services.
const SYSTEM_PROCESS_NAMES: &[&str] = &[
    "controlcenter",
    "controlce",
    "rapportd",
    "airplayxpchelper",
    "mdnsresponder",
    "sharingd",
    "identityservicesd",
    "bluetoothd",
    "airportd",
    "launchd",
    "configd",
    "usereventagent",
    "apsd",
    "wifiagent",
    "remoted",
    "usbmuxd",
    "systemuiserver",
    "windowserver",
    "loginwindow",
    "cupsd",
    "netbiosd",
    "symptomsd",
    "locationd",
    "trustd",
    "cloudd",
    "bird",
    "nsurlsessiond",
    "chronod",
    "mediaremoted",
    "coreaudiod",
    "systemd-resolved",
    "systemd-journald",
    "avahi-daemon",
    "sshd",
    "networkmanager",
    "dhclient",
    "dnsmasq",
    "rpcbind",
    "system",
    "svchost.exe",
    "lsass.exe",
    "services.exe",
    "wininit.exe",
    "spoolsv.exe",
    "winlogon.exe",
];

const DATABASE_PROCESS_NAMES: &[&str] = &[
    "postgres",
    "postmaster",
    "mysqld",
    "mariadbd",
    "redis-server",
    "valkey-server",
    "mongod",
    "clickhouse-server",
    "clickhouse",
    "cockroach",
    "influxd",
    "surreal",
    "memcached",
    "cassandra",
    "neo4j",
    "elasticsearch",
    "meilisearch",
    "qdrant",
    "minio",
];

const CONTAINER_PROCESS_NAMES: &[&str] = &[
    "com.docker.backend",
    "com.docker.vpnkit",
    "docker-proxy",
    "vpnkit",
    "orbstack",
    "orbstack helper",
    "limactl",
    "colima",
    "podman",
    "gvproxy",
    "containerd",
    "qemu-system",
];

const DEV_SERVER_PROCESS_NAMES: &[&str] = &[
    "node",
    "bun",
    "deno",
    "python",
    "python3",
    "uvicorn",
    "gunicorn",
    "ruby",
    "rails",
    "go",
    "cargo",
    "java",
    "dotnet",
    "php",
    "vite",
    "next-server",
    "esbuild",
    "tsx",
    "beam.smp",
    "elixir",
    "hugo",
    "zola",
    "air",
    "caddy",
    "nginx",
    "httpd",
    "traefik",
    "ngrok",
    "cloudflared",
    "storybook",
];

/// Analyze process metadata to infer project name, framework, category, and system status.
pub fn detect_context(
    process_name: &str,
    command: &str,
    user: &str,
    cwd: Option<&Path>,
    exe_path: Option<&Path>,
) -> ProcessContext {
    let proc_lower = process_name.to_lowercase();
    let proc_base = proc_lower.strip_suffix(".exe").unwrap_or(&proc_lower);
    let cmd_lower = command.to_lowercase();

    let is_db = is_database(proc_base, &cmd_lower);
    let is_container = is_container(proc_base, &cmd_lower);
    let is_dev = is_dev_server(proc_base, &cmd_lower);
    let is_system = is_system_process(proc_base, user, exe_path, is_db, is_container, is_dev);

    let category = if is_system {
        ProcessCategory::System
    } else if is_db {
        ProcessCategory::Database
    } else if is_container {
        ProcessCategory::Container
    } else if is_dev {
        ProcessCategory::DevServer
    } else {
        ProcessCategory::Other
    };

    let (mut project_name, mut framework) = cwd
        .map(|dir| detect_project_from_dir(dir, &cmd_lower))
        .unwrap_or((None, None));

    if framework.is_none() {
        framework = detect_framework_from_command(&proc_lower, &cmd_lower);
    }

    if project_name.is_none() && !is_system {
        if let Some(dir) = cwd {
            if !is_generic_dir(dir) {
                project_name = dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_string());
            }
        }
    }

    ProcessContext {
        project_name,
        framework,
        category,
        is_system,
    }
}

fn matches_process_name(proc_base: &str, candidate: &str) -> bool {
    let cand_base = candidate.strip_suffix(".exe").unwrap_or(candidate);
    if proc_base == cand_base {
        return true;
    }
    // Allow versioned suffixes like `python3.12` or `postgres-16`,
    // without matching unrelated names like `google chrome` against `go`
    // or `system-api` against `system`.
    if matches!(
        cand_base,
        "python" | "python3" | "ruby" | "php" | "postgres"
    ) {
        if let Some(rest) = proc_base.strip_prefix(cand_base) {
            return rest.starts_with('.') || rest.starts_with(|c: char| c.is_ascii_digit());
        }
    }
    false
}

fn is_database(proc_base: &str, cmd_lower: &str) -> bool {
    DATABASE_PROCESS_NAMES
        .iter()
        .any(|name| matches_process_name(proc_base, name))
        || cmd_lower.contains("postgres")
        || cmd_lower.contains("redis-server")
        || cmd_lower.contains("mongod")
}

fn is_container(proc_base: &str, cmd_lower: &str) -> bool {
    CONTAINER_PROCESS_NAMES
        .iter()
        .any(|name| proc_base == *name || proc_base.contains(name))
        || cmd_lower.contains("docker")
        || cmd_lower.contains("orbstack")
        || cmd_lower.contains("colima")
}

fn is_dev_server(proc_base: &str, cmd_lower: &str) -> bool {
    DEV_SERVER_PROCESS_NAMES
        .iter()
        .any(|name| matches_process_name(proc_base, name))
        || cmd_lower.contains("vite")
        || cmd_lower.contains("next dev")
        || cmd_lower.contains("next-server")
        || cmd_lower.contains("webpack")
        || cmd_lower.contains("uvicorn")
        || cmd_lower.contains("manage.py runserver")
        || cmd_lower.contains("rails server")
}

fn is_system_process(
    proc_base: &str,
    user: &str,
    exe_path: Option<&Path>,
    is_db: bool,
    is_container: bool,
    is_dev: bool,
) -> bool {
    if SYSTEM_PROCESS_NAMES
        .iter()
        .any(|name| matches_process_name(proc_base, name))
    {
        return true;
    }

    if let Some(exe) = exe_path {
        let exe_str = exe.to_string_lossy();
        let exe_lower = exe_str.to_lowercase();
        if exe_str.starts_with("/System/")
            || exe_str.starts_with("/usr/libexec/")
            || exe_str.starts_with("/usr/sbin/")
            || exe_str.starts_with("/sbin/")
            || exe_str.starts_with("/usr/lib/systemd/")
            || exe_str.starts_with("/lib/systemd/")
            || exe_lower.starts_with("c:\\windows\\system32\\")
            || exe_lower.starts_with("c:\\windows\\syswow64\\")
        {
            return true;
        }
    }

    // macOS system users start with '_' (e.g. _mdnsresponder, _windowserver)
    if user.starts_with('_') && !is_db && !is_container {
        return true;
    }

    let user_lower = user.to_lowercase();
    (user_lower == "root" || user_lower == "system" || user_lower.starts_with("nt authority\\"))
        && !is_db
        && !is_container
        && !is_dev
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn is_generic_dir(dir: &Path) -> bool {
    if dir == Path::new("/") || dir == Path::new("/tmp") || dir == Path::new("/var") {
        return true;
    }
    if let Some(home) = user_home_dir() {
        if dir == home {
            return true;
        }
    }
    false
}

/// Walk up from `start_dir` (up to 4 levels) looking for project manifest files.
fn detect_project_from_dir(start_dir: &Path, cmd_lower: &str) -> (Option<String>, Option<String>) {
    let home = user_home_dir();
    let mut current = Some(start_dir);

    for _ in 0..4 {
        let Some(dir) = current else { break };
        if dir == Path::new("/") || home.as_deref() == Some(dir) {
            break;
        }

        // 1. Node.js / JS / TS: package.json
        let pkg_json = dir.join("package.json");
        if pkg_json.is_file() {
            if let Some((name, fw)) = parse_package_json(&pkg_json, cmd_lower) {
                return (Some(name), fw);
            }
        }

        // 2. Rust: Cargo.toml
        let cargo_toml = dir.join("Cargo.toml");
        if cargo_toml.is_file() {
            if let Some(name) = parse_toml_package_name(&cargo_toml) {
                return (Some(name), Some("Rust".to_string()));
            }
        }

        // 3. Go: go.mod
        let go_mod = dir.join("go.mod");
        if go_mod.is_file() {
            if let Some(name) = parse_go_mod(&go_mod) {
                return (Some(name), Some("Go".to_string()));
            }
        }

        // 4. Python: pyproject.toml
        let pyproject = dir.join("pyproject.toml");
        if pyproject.is_file() {
            let name = parse_toml_package_name(&pyproject).or_else(|| folder_name(dir));
            let fw = detect_python_framework(cmd_lower).unwrap_or_else(|| "Python".to_string());
            if let Some(name) = name {
                return (Some(name), Some(fw));
            }
        }

        // 5. Git repository root fallback
        if dir.join(".git").exists() {
            if let Some(name) = folder_name(dir) {
                return (Some(name), None);
            }
        }

        current = dir.parent();
    }

    (None, None)
}

fn folder_name(dir: &Path) -> Option<String> {
    dir.file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

fn parse_package_json(path: &Path, cmd_lower: &str) -> Option<(String, Option<String>)> {
    let raw = fs::read_to_string(path).ok()?;
    let json: Value = serde_json::from_str(&raw).ok()?;

    let name = json
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .or_else(|| path.parent().and_then(folder_name))?;

    let has_dep = |dep: &str| -> bool {
        json.get("dependencies").and_then(|d| d.get(dep)).is_some()
            || json
                .get("devDependencies")
                .and_then(|d| d.get(dep))
                .is_some()
    };

    let framework = if cmd_lower.contains("next") || has_dep("next") {
        Some("Next.js")
    } else if cmd_lower.contains("nuxt") || has_dep("nuxt") {
        Some("Nuxt")
    } else if cmd_lower.contains("astro") || has_dep("astro") {
        Some("Astro")
    } else if cmd_lower.contains("nest") || has_dep("@nestjs/core") {
        Some("NestJS")
    } else if cmd_lower.contains("vite") || has_dep("vite") {
        Some("Vite")
    } else if has_dep("@sveltejs/kit") {
        Some("SvelteKit")
    } else if has_dep("@remix-run/node") || has_dep("@remix-run/react") {
        Some("Remix")
    } else if has_dep("@angular/core") {
        Some("Angular")
    } else if has_dep("fastify") {
        Some("Fastify")
    } else if has_dep("express") {
        Some("Express")
    } else if has_dep("react") {
        Some("React")
    } else if has_dep("vue") {
        Some("Vue")
    } else {
        Some("Node.js")
    };

    Some((name, framework.map(|s| s.to_string())))
}

/// Lightweight TOML parser for `name = "..."` inside `[package]` or `[project]`.
fn parse_toml_package_name(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let mut in_section = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == "[package]" || trimmed == "[project]";
            continue;
        }
        if in_section && trimmed.starts_with("name") {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let value = rhs.trim().trim_matches('"').trim_matches('\'');
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn parse_go_mod(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("module ") {
            let module_path = rest.trim();
            let short = module_path.rsplit('/').next().unwrap_or(module_path);
            if !short.is_empty() {
                return Some(short.to_string());
            }
        }
    }
    None
}

fn detect_python_framework(cmd_lower: &str) -> Option<String> {
    if cmd_lower.contains("uvicorn") || cmd_lower.contains("fastapi") {
        Some("FastAPI".to_string())
    } else if cmd_lower.contains("manage.py") || cmd_lower.contains("django") {
        Some("Django".to_string())
    } else if cmd_lower.contains("flask") {
        Some("Flask".to_string())
    } else if cmd_lower.contains("streamlit") {
        Some("Streamlit".to_string())
    } else {
        None
    }
}

fn detect_framework_from_command(proc_lower: &str, cmd_lower: &str) -> Option<String> {
    if let Some(py) = detect_python_framework(cmd_lower) {
        return Some(py);
    }
    if cmd_lower.contains("next dev") || cmd_lower.contains("next-server") {
        Some("Next.js".to_string())
    } else if cmd_lower.contains("vite") {
        Some("Vite".to_string())
    } else if cmd_lower.contains("nest start") {
        Some("NestJS".to_string())
    } else if cmd_lower.contains("storybook") {
        Some("Storybook".to_string())
    } else if proc_lower.contains("postgres") {
        Some("PostgreSQL".to_string())
    } else if proc_lower.contains("redis") {
        Some("Redis".to_string())
    } else if proc_lower.contains("mongod") {
        Some("MongoDB".to_string())
    } else if proc_lower.contains("mysqld") || proc_lower.contains("mariadbd") {
        Some("MySQL".to_string())
    } else if proc_lower.contains("docker") || cmd_lower.contains("docker") {
        Some("Docker".to_string())
    } else if proc_lower.contains("orbstack") {
        Some("OrbStack".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avoids_short_prefix_false_positives() {
        let chrome = detect_context("Google Chrome", "Google Chrome", "alice", None, None);
        assert_eq!(chrome.category, ProcessCategory::Other);
        assert!(!chrome.is_system);

        let user_svc = detect_context(
            "system-api",
            "./system-api --port 8080",
            "alice",
            None,
            None,
        );
        assert_eq!(user_svc.category, ProcessCategory::Other);
        assert!(!user_svc.is_system);
    }

    #[test]
    fn detects_versioned_and_windows_binaries() {
        let py = detect_context(
            "python3.12",
            "python3.12 -m http.server 8000",
            "alice",
            None,
            None,
        );
        assert_eq!(py.category, ProcessCategory::DevServer);

        let win_node = detect_context("node.exe", "node.exe server.js", "alice", None, None);
        assert_eq!(win_node.category, ProcessCategory::DevServer);

        let win_sys = detect_context(
            "svchost.exe",
            "svchost.exe -k netsvcs",
            "SYSTEM",
            None,
            None,
        );
        assert_eq!(win_sys.category, ProcessCategory::System);
        assert!(win_sys.is_system);

        let mac_sys = detect_context("ControlCenter", "ControlCenter", "alice", None, None);
        assert_eq!(mac_sys.category, ProcessCategory::System);
        assert!(mac_sys.is_system);
    }
}
