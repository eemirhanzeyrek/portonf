use anyhow::{anyhow, Result};

use crate::model::{KillSignal, PortEntry};
use crate::platform::PortScanner;

pub struct LinuxScanner;

impl LinuxScanner {
    pub fn new() -> Self {
        Self
    }
}

impl PortScanner for LinuxScanner {
    fn scan(&mut self, _include_udp: bool) -> Result<Vec<PortEntry>> {
        Err(anyhow!(
            "Linux port scanning via /proc/net/tcp is planned for v0.2.0"
        ))
    }

    fn kill_process(&self, _pid: u32, _signal: KillSignal) -> Result<()> {
        Err(anyhow!("Linux process control is planned for v0.2.0"))
    }
}
