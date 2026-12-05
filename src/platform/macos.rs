use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{anyhow, Context, Result};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::context::detect_context;
use crate::model::{KillSignal, PortEntry, Protocol};
use crate::platform::PortScanner;

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawSocket {
    pid: u32,
    command: String,
    user: String,
    protocol: Protocol,
    bind_address: String,
    port: u16,
}

pub struct MacOsScanner {
    sys: System,
}

impl MacOsScanner {
    pub fn new() -> Self {
        Self { sys: System::new() }
    }

    fn run_lsof(&self, args: &[&str], default_proto: Protocol) -> Result<Vec<RawSocket>> {
        let output = Command::new("lsof").args(args).output().context(
            "Failed to execute `lsof`. Ensure macOS command-line utilities are available.",
        )?;

        // `lsof` exits with status 1 when no matching sockets are found; that is not a fatal error.
        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(parse_lsof_output(&stdout, default_proto))
    }
}

impl PortScanner for MacOsScanner {
    fn scan(&mut self, include_udp: bool) -> Result<Vec<PortEntry>> {
        let mut raw_sockets = self.run_lsof(
            &["-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pcLPn"],
            Protocol::Tcp,
        )?;

        if include_udp {
            if let Ok(udp_sockets) = self.run_lsof(&["-nP", "-iUDP", "-F", "pcLPn"], Protocol::Udp)
            {
                raw_sockets.extend(udp_sockets);
            }
        }

        // Deduplicate IPv4 + IPv6 bindings for the same (port, protocol, pid)
        let mut grouped: BTreeMap<(u16, Protocol, u32), (RawSocket, Vec<String>)> = BTreeMap::new();
        for sock in raw_sockets {
            let key = (sock.port, sock.protocol, sock.pid);
            let entry = grouped
                .entry(key)
                .or_insert_with(|| (sock.clone(), Vec::new()));
            if !entry.1.contains(&sock.bind_address) {
                entry.1.push(sock.bind_address);
            }
        }

        // Refresh only the discovered PIDs via sysinfo (native libproc on macOS)
        let pids: Vec<Pid> = grouped
            .keys()
            .map(|(_, _, pid)| Pid::from_u32(*pid))
            .collect();

        let refresh_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always)
            .with_exe(UpdateKind::Always);

        self.sys
            .refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, refresh_kind);

        let known_pids: HashSet<Pid> = pids.iter().copied().collect();
        let parent_pids: Vec<Pid> = pids
            .iter()
            .filter_map(|p| self.sys.process(*p).and_then(|pr| pr.parent()))
            .filter(|pp| !known_pids.contains(pp))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if !parent_pids.is_empty() {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&parent_pids),
                true,
                ProcessRefreshKind::nothing(),
            );
        }

        let mut entries = Vec::with_capacity(grouped.len());
        for ((port, protocol, pid), (raw, bind_addresses)) in grouped {
            let sys_proc = self.sys.process(Pid::from_u32(pid));
            let parent_pid = sys_proc.and_then(|p| p.parent()).map(|pp| pp.as_u32());
            let parent_name = parent_pid.and_then(|ppid| {
                self.sys
                    .process(Pid::from_u32(ppid))
                    .map(|p| p.name().to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
            });

            let (
                process_name,
                command,
                cmd_args,
                cwd,
                exe_path,
                memory_bytes,
                cpu_percent,
                uptime_secs,
            ) = if let Some(proc_info) = sys_proc {
                let name = proc_info.name().to_string_lossy().to_string();
                let cmd_parts: Vec<String> = proc_info
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy().to_string())
                    .collect();
                let full_cmd = if cmd_parts.is_empty() {
                    raw.command.clone()
                } else {
                    cmd_parts.join(" ")
                };
                let cwd: Option<PathBuf> = proc_info.cwd().map(|p| p.to_path_buf());
                let exe: Option<PathBuf> = proc_info.exe().map(|p| p.to_path_buf());

                (
                    if name.is_empty() {
                        raw.command.clone()
                    } else {
                        name
                    },
                    full_cmd,
                    cmd_parts,
                    cwd,
                    exe,
                    proc_info.memory(),
                    proc_info.cpu_usage(),
                    proc_info.run_time(),
                )
            } else {
                (
                    raw.command.clone(),
                    raw.command.clone(),
                    Vec::new(),
                    None,
                    None,
                    0,
                    0.0,
                    0,
                )
            };

            let ctx = detect_context(
                &process_name,
                &command,
                &raw.user,
                cwd.as_deref(),
                exe_path.as_deref(),
            );

            entries.push(PortEntry {
                port,
                protocol,
                bind_addresses,
                pid,
                parent_pid,
                parent_name,
                process_name,
                user: raw.user,
                command,
                cmd_args,
                cwd,
                project_name: ctx.project_name,
                framework: ctx.framework,
                category: ctx.category,
                is_system: ctx.is_system,
                memory_bytes,
                cpu_percent,
                uptime_secs,
            });
        }

        // Sort by port ascending, then TCP before UDP, then PID
        entries.sort_by(|a, b| {
            a.port
                .cmp(&b.port)
                .then_with(|| a.protocol.cmp(&b.protocol))
                .then_with(|| a.pid.cmp(&b.pid))
        });

        Ok(entries)
    }

    fn kill_process(&self, pid: u32, signal: KillSignal) -> Result<()> {
        if pid <= 1 {
            return Err(anyhow!("Refusing to signal critical PID {pid}"));
        }

        let sig = match signal {
            KillSignal::Terminate => libc::SIGTERM,
            KillSignal::ForceKill => libc::SIGKILL,
        };

        // SAFETY: `libc::kill` is a standard POSIX syscall with no memory aliasing invariants.
        let rc = unsafe { libc::kill(pid as libc::pid_t, sig) };
        if rc == 0 {
            return Ok(());
        }

        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(libc::EPERM) => Err(anyhow!(
                "Permission denied signaling PID {pid} (try running with sudo)"
            )),
            Some(libc::ESRCH) => Err(anyhow!("Process {pid} has already exited")),
            _ => Err(anyhow!("Failed to signal PID {pid}: {err}")),
        }
    }
}

/// Parse machine-readable `lsof -F pcLPn` output into `RawSocket` entries.
fn parse_lsof_output(stdout: &str, default_proto: Protocol) -> Vec<RawSocket> {
    let mut results = Vec::new();
    let mut current_pid: Option<u32> = None;
    let mut current_cmd = String::new();
    let mut current_user = String::new();
    let mut current_proto = default_proto;

    for line in stdout.lines() {
        let Some(prefix) = line.chars().next() else {
            continue;
        };
        let value = &line[prefix.len_utf8()..];

        match prefix {
            'p' => {
                current_pid = value.parse::<u32>().ok();
                current_cmd.clear();
                current_user.clear();
                current_proto = default_proto;
            }
            'c' => {
                current_cmd = value.to_string();
            }
            'L' => {
                current_user = value.to_string();
            }
            'P' => {
                current_proto = if value.eq_ignore_ascii_case("UDP") {
                    Protocol::Udp
                } else {
                    Protocol::Tcp
                };
            }
            'n' => {
                if let Some(pid) = current_pid {
                    if let Some((bind_address, port)) = parse_endpoint(value) {
                        results.push(RawSocket {
                            pid,
                            command: current_cmd.clone(),
                            user: current_user.clone(),
                            protocol: current_proto,
                            bind_address,
                            port,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    results
}

/// Extract `(bind_address, port)` from an `lsof` network endpoint like:
/// - `*:3000`
/// - `127.0.0.1:5432`
/// - `[::1]:8080`
/// - `127.0.0.1:5353->224.0.0.251:5353` (takes local side)
fn parse_endpoint(raw: &str) -> Option<(String, u16)> {
    let local = raw.split("->").next()?.trim();
    if local == "*:*" || local.is_empty() {
        return None;
    }

    let (host, port_str) = local.rsplit_once(':')?;
    let port = port_str.parse::<u16>().ok()?;
    if port == 0 {
        return None;
    }

    Some((format!("{host}:{port}"), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_endpoints() {
        assert_eq!(parse_endpoint("*:3000"), Some(("*:3000".into(), 3000)));
        assert_eq!(
            parse_endpoint("127.0.0.1:5432"),
            Some(("127.0.0.1:5432".into(), 5432))
        );
        assert_eq!(
            parse_endpoint("[::1]:8080"),
            Some(("[::1]:8080".into(), 8080))
        );
        assert_eq!(
            parse_endpoint("127.0.0.1:5353->224.0.0.251:5353"),
            Some(("127.0.0.1:5353".into(), 5353))
        );
        assert_eq!(parse_endpoint("*:*"), None);
    }

    #[test]
    fn parses_lsof_field_output() {
        let sample = "\
p18492
cnode
Ldev
f23
PTCP
n127.0.0.1:3000
f24
PTCP
n[::1]:3000
p9104
cpostgres
Ldev
f6
PTCP
n127.0.0.1:5432
";
        let sockets = parse_lsof_output(sample, Protocol::Tcp);
        assert_eq!(sockets.len(), 3);
        assert_eq!(sockets[0].pid, 18492);
        assert_eq!(sockets[0].port, 3000);
        assert_eq!(sockets[0].command, "node");
        assert_eq!(sockets[1].bind_address, "[::1]:3000");
        assert_eq!(sockets[2].pid, 9104);
        assert_eq!(sockets[2].port, 5432);
    }
}
