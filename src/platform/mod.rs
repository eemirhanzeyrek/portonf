use anyhow::Result;

use crate::model::{KillSignal, PortEntry};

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
