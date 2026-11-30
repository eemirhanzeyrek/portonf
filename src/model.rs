use std::fmt;
use std::path::PathBuf;

/// Transport protocol of a listening socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Protocol {
    Tcp,
    Udp,
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Protocol::Tcp => f.pad("TCP"),
            Protocol::Udp => f.pad("UDP"),
        }
    }
}

/// High-level category for grouping and coloring active ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProcessCategory {
    DevServer,
    Database,
    Container,
    System,
    #[default]
    Other,
}

impl ProcessCategory {
    pub fn label(self) -> &'static str {
        match self {
            ProcessCategory::DevServer => "Dev",
            ProcessCategory::Database => "DB",
            ProcessCategory::Container => "Container",
            ProcessCategory::System => "System",
            ProcessCategory::Other => "Other",
        }
    }
}

/// Category filter cycled via Tab in the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    All,
    DevServer,
    Database,
    Container,
    Other,
}

impl CategoryFilter {
    pub fn next(self) -> Self {
        match self {
            CategoryFilter::All => CategoryFilter::DevServer,
            CategoryFilter::DevServer => CategoryFilter::Database,
            CategoryFilter::Database => CategoryFilter::Container,
            CategoryFilter::Container => CategoryFilter::Other,
            CategoryFilter::Other => CategoryFilter::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CategoryFilter::All => "All",
            CategoryFilter::DevServer => "Dev",
            CategoryFilter::Database => "DB",
            CategoryFilter::Container => "Container",
            CategoryFilter::Other => "Other",
        }
    }

    pub fn matches(self, cat: ProcessCategory) -> bool {
        match self {
            CategoryFilter::All => true,
            CategoryFilter::DevServer => cat == ProcessCategory::DevServer,
            CategoryFilter::Database => cat == ProcessCategory::Database,
            CategoryFilter::Container => cat == ProcessCategory::Container,
            CategoryFilter::Other => cat == ProcessCategory::Other,
        }
    }
}

/// Signal strength used when stopping a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KillSignal {
    /// Graceful termination (SIGTERM).
    Terminate,
    /// Immediate forced termination (SIGKILL).
    ForceKill,
}

impl KillSignal {
    pub fn name(self) -> &'static str {
        match self {
            KillSignal::Terminate => "SIGTERM",
            KillSignal::ForceKill => "SIGKILL",
        }
    }
}

/// Unique key identifying a row across refreshes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PortKey {
    pub pid: u32,
    pub port: u16,
    pub protocol: Protocol,
}

/// Enriched metadata for an active listening port and its owning process.
#[derive(Debug, Clone)]
pub struct PortEntry {
    pub port: u16,
    pub protocol: Protocol,
    pub bind_addresses: Vec<String>,
    pub pid: u32,
    pub parent_pid: Option<u32>,
    pub parent_name: Option<String>,
    pub process_name: String,
    pub user: String,
    pub command: String,
    pub cmd_args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub project_name: Option<String>,
    pub framework: Option<String>,
    pub category: ProcessCategory,
    pub is_system: bool,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub uptime_secs: u64,
}

impl PortEntry {
    pub fn key(&self) -> PortKey {
        PortKey {
            pid: self.pid,
            port: self.port,
            protocol: self.protocol,
        }
    }

    /// Human-readable project / context display string.
    pub fn display_project(&self) -> String {
        match (&self.project_name, &self.framework) {
            (Some(project), Some(fw)) => format!("{project} ({fw})"),
            (Some(project), None) => project.clone(),
            (None, Some(fw)) => format!("{} ({fw})", self.process_name),
            (None, None) => self.process_name.clone(),
        }
    }

    pub fn display_bind(&self) -> String {
        if self.bind_addresses.is_empty() {
            format!("*:{}", self.port)
        } else {
            self.bind_addresses.join(", ")
        }
    }

    pub fn display_memory(&self) -> String {
        format_bytes(self.memory_bytes)
    }

    pub fn display_uptime(&self) -> String {
        format_duration(self.uptime_secs)
    }

    pub fn display_parent(&self) -> Option<String> {
        match (&self.parent_name, self.parent_pid) {
            (Some(name), Some(ppid)) => Some(format!("{name} (PID {ppid})")),
            (None, Some(ppid)) => Some(format!("PID {ppid}")),
            _ => None,
        }
    }

    /// Whether this process can be safely restarted in place by `portonf`.
    pub fn is_restartable(&self) -> bool {
        !self.is_system
            && self.category != ProcessCategory::Container
            && self.cwd.is_some()
            && !self.cmd_args.is_empty()
    }

    /// Serialize this entry to a structured JSON object for `--json` CLI output.
    pub fn to_json_value(&self) -> serde_json::Value {
        serde_json::json!({
            "port": self.port,
            "protocol": self.protocol.to_string(),
            "bind_addresses": self.bind_addresses,
            "pid": self.pid,
            "parent_pid": self.parent_pid,
            "parent_name": self.parent_name,
            "process": self.process_name,
            "user": self.user,
            "project": self.project_name,
            "framework": self.framework,
            "category": self.category.label(),
            "is_system": self.is_system,
            "cwd": self.cwd.as_ref().map(|p| p.display().to_string()),
            "command": self.command,
            "memory_bytes": self.memory_bytes,
            "cpu_percent": (self.cpu_percent * 10.0).round() / 10.0,
            "uptime_secs": self.uptime_secs,
        })
    }
}

/// Format bytes into a compact human-readable string (e.g., "142 MB").
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if bytes == 0 {
        "-".to_string()
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Format seconds into a compact uptime string (e.g., "2h 14m", "45s").
pub fn format_duration(secs: u64) -> String {
    if secs == 0 {
        return "-".to_string();
    }
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let rem_secs = secs % 60;

    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else if mins > 0 {
        format!("{mins}m {rem_secs}s")
    } else {
        format!("{rem_secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_cleanly() {
        assert_eq!(format_bytes(0), "-");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(10 * 1024), "10 KB");
        assert_eq!(format_bytes(142 * 1024 * 1024), "142 MB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn formats_duration_cleanly() {
        assert_eq!(format_duration(0), "-");
        assert_eq!(format_duration(45), "45s");
        assert_eq!(format_duration(125), "2m 5s");
        assert_eq!(format_duration(8040), "2h 14m");
        assert_eq!(format_duration(90_000), "1d 1h");
    }
}
