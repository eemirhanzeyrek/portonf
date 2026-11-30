use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};

use crate::docker::discover_container_ports;
use crate::model::{KillSignal, PortEntry, ProcessCategory};

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "windows")]
mod windows;

/// Platform-agnostic interface for discovering listening ports and controlling processes.
pub trait PortScanner {
    /// Scan active listening ports on the host.
    fn scan(&mut self, include_udp: bool) -> Result<Vec<PortEntry>>;

    /// Send a termination signal to the given PID.
    fn kill_process(&self, pid: u32, signal: KillSignal) -> Result<()>;

    /// Scan active ports and enrich container-forwarded ports with Docker container metadata.
    fn scan_enriched(&mut self, include_udp: bool) -> Result<Vec<PortEntry>> {
        let mut entries = self.scan(include_udp)?;

        let has_container_candidate = entries.iter().any(|e| {
            e.category == ProcessCategory::Container
                || e.process_name.to_lowercase().contains("docker")
                || e.process_name.to_lowercase().contains("orbstack")
                || e.process_name.to_lowercase().contains("vpnkit")
        });

        if has_container_candidate {
            let containers = discover_container_ports();
            if !containers.is_empty() {
                for entry in &mut entries {
                    if let Some(container) = containers.get(&(entry.port, entry.protocol)) {
                        entry.project_name = Some(container.name.clone());
                        entry.framework = Some(container.framework_label());
                        entry.category = ProcessCategory::Container;
                        entry.is_system = false;
                    }
                }
            }
        }

        Ok(entries)
    }

    /// Gracefully stop a developer process and relaunch it detached in its original working directory.
    fn restart_process(&self, entry: &PortEntry) -> Result<u32> {
        if entry.is_system {
            return Err(anyhow!("Refusing to restart a system process"));
        }
        if entry.category == ProcessCategory::Container {
            return Err(anyhow!(
                "Cannot restart container-managed ports directly (use `docker restart`)"
            ));
        }
        let Some(ref cwd) = entry.cwd else {
            return Err(anyhow!(
                "Cannot restart PID {}: working directory is unavailable",
                entry.pid
            ));
        };
        let Some((program, args)) = entry.cmd_args.split_first() else {
            return Err(anyhow!(
                "Cannot restart PID {}: launch command is unavailable",
                entry.pid
            ));
        };

        // 1. Gracefully terminate the existing process
        self.kill_process(entry.pid, KillSignal::Terminate)?;

        // 2. Give the process a short grace window to release its port
        thread::sleep(Duration::from_millis(600));

        // 3. Relaunch detached in the original working directory
        let child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("Failed to relaunch `{program}` in {}", cwd.display()))?;

        Ok(child.id())
    }
}

/// Create the native scanner implementation for the current operating system.
pub fn current_scanner() -> Box<dyn PortScanner> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsScanner::new())
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxScanner::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsScanner::new())
    }
}
