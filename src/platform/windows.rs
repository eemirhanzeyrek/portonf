use anyhow::{anyhow, Result};

use crate::model::{KillSignal, PortEntry};
use crate::platform::PortScanner;

pub struct WindowsScanner;

impl WindowsScanner {
    pub fn new() -> Self {
        Self
    }
}

impl PortScanner for WindowsScanner {
    fn scan(&mut self, _include_udp: bool) -> Result<Vec<PortEntry>> {
        Err(anyhow!(
            "Windows port scanning via Win32 GetExtendedTcpTable is planned for v0.2.0"
        ))
    }

    fn kill_process(&self, _pid: u32, _signal: KillSignal) -> Result<()> {
        Err(anyhow!("Windows process control is planned for v0.2.0"))
    }
}
