use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;

use anyhow::{anyhow, Result};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};

use crate::context::detect_context;
use crate::model::{KillSignal, PortEntry, Protocol};
use crate::platform::PortScanner;

const TCP_LISTEN_STATE: &str = "0A";

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProcSocket {
    protocol: Protocol,
    bind_address: String,
    port: u16,
    uid: u32,
    inode: u64,
}

pub struct LinuxScanner {
    sys: System,
    users: Users,
}

impl LinuxScanner {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            users: Users::new_with_refreshed_list(),
        }
    }

    fn resolve_user(&self, uid: u32) -> String {
        self.users
            .iter()
            .find(|u| **u.id() == uid)
            .map(|u| u.name().to_string())
            .unwrap_or_else(|| uid.to_string())
    }
}

impl PortScanner for LinuxScanner {
    fn scan(&mut self, include_udp: bool) -> Result<Vec<PortEntry>> {
        let mut sockets = Vec::new();

        if let Ok(raw) = fs::read_to_string("/proc/net/tcp") {
            sockets.extend(parse_proc_net(&raw, Protocol::Tcp, false));
        }
        if let Ok(raw) = fs::read_to_string("/proc/net/tcp6") {
            sockets.extend(parse_proc_net(&raw, Protocol::Tcp, true));
        }
        if include_udp {
            if let Ok(raw) = fs::read_to_string("/proc/net/udp") {
                sockets.extend(parse_proc_net(&raw, Protocol::Udp, false));
            }
            if let Ok(raw) = fs::read_to_string("/proc/net/udp6") {
                sockets.extend(parse_proc_net(&raw, Protocol::Udp, true));
            }
        }

        let target_inodes: HashSet<u64> = sockets.iter().map(|s| s.inode).collect();
        let inode_to_pid = map_inodes_to_pids(&target_inodes);

        // Deduplicate IPv4 + IPv6 bindings for the same (port, protocol, pid)
        let mut grouped: BTreeMap<(u16, Protocol, u32), (u32, Vec<String>)> = BTreeMap::new();
        for sock in sockets {
            let Some(&pid) = inode_to_pid.get(&sock.inode) else {
                continue;
            };
            let key = (sock.port, sock.protocol, pid);
            let entry = grouped.entry(key).or_insert_with(|| (sock.uid, Vec::new()));
            if !entry.1.contains(&sock.bind_address) {
                entry.1.push(sock.bind_address);
            }
        }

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
        for ((port, protocol, pid), (uid, bind_addresses)) in grouped {
            let user = self.resolve_user(uid);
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
                    name.clone()
                } else {
                    cmd_parts.join(" ")
                };
                let cwd: Option<PathBuf> = proc_info.cwd().map(|p| p.to_path_buf());
                let exe: Option<PathBuf> = proc_info.exe().map(|p| p.to_path_buf());

                (
                    name,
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
                    format!("pid-{pid}"),
                    format!("pid-{pid}"),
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
                &user,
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
                user,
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

/// Scan `/proc/<pid>/fd` symlinks to map socket inodes to owning PIDs.
fn map_inodes_to_pids(target_inodes: &HashSet<u64>) -> HashMap<u64, u32> {
    let mut map = HashMap::new();
    if target_inodes.is_empty() {
        return map;
    }

    let Ok(proc_entries) = fs::read_dir("/proc") else {
        return map;
    };

    for entry in proc_entries.flatten() {
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(pid) = file_name.parse::<u32>() else {
            continue;
        };

        let fd_dir = entry.path().join("fd");
        let Ok(fds) = fs::read_dir(fd_dir) else {
            continue;
        };

        for fd in fds.flatten() {
            let Ok(link) = fs::read_link(fd.path()) else {
                continue;
            };
            let Some(link_str) = link.to_str() else {
                continue;
            };
            if let Some(rest) = link_str
                .strip_prefix("socket:[")
                .and_then(|s| s.strip_suffix(']'))
            {
                if let Ok(inode) = rest.parse::<u64>() {
                    if target_inodes.contains(&inode) {
                        map.entry(inode).or_insert(pid);
                    }
                }
            }
        }
    }

    map
}

/// Parse `/proc/net/{tcp,tcp6,udp,udp6}` table contents.
fn parse_proc_net(content: &str, protocol: Protocol, is_ipv6: bool) -> Vec<ProcSocket> {
    let mut out = Vec::new();

    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }

        let state = fields[3];
        if protocol == Protocol::Tcp && state != TCP_LISTEN_STATE {
            continue;
        }

        let Some((bind_address, port)) = parse_hex_endpoint(fields[1], is_ipv6) else {
            continue;
        };
        let Ok(uid) = fields[7].parse::<u32>() else {
            continue;
        };
        let Ok(inode) = fields[9].parse::<u64>() else {
            continue;
        };
        if inode == 0 {
            continue;
        }

        out.push(ProcSocket {
            protocol,
            bind_address,
            port,
            uid,
            inode,
        });
    }

    out
}

fn parse_hex_endpoint(hex: &str, is_ipv6: bool) -> Option<(String, u16)> {
    let (ip_hex, port_hex) = hex.split_once(':')?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    if port == 0 {
        return None;
    }

    if is_ipv6 {
        if ip_hex.len() != 32 {
            return None;
        }
        let mut bytes = [0u8; 16];
        for chunk_idx in 0..4 {
            let word = u32::from_str_radix(&ip_hex[chunk_idx * 8..(chunk_idx + 1) * 8], 16).ok()?;
            let word_bytes = word.to_ne_bytes();
            bytes[chunk_idx * 4..(chunk_idx + 1) * 4].copy_from_slice(&word_bytes);
        }
        let addr = Ipv6Addr::from(bytes);
        let display = if addr.is_unspecified() {
            format!("*:{port}")
        } else {
            format!("[{addr}]:{port}")
        };
        Some((display, port))
    } else {
        let raw_ip = u32::from_str_radix(ip_hex, 16).ok()?;
        let addr = Ipv4Addr::from(raw_ip.to_ne_bytes());
        let display = if addr.is_unspecified() {
            format!("*:{port}")
        } else {
            format!("{addr}:{port}")
        };
        Some((display, port))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_net_tcp_listen() {
        let sample = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 42100 1 0000000000000000 100 0 0 10 0
   1: 00000000:1538 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 42101 1 0000000000000000 100 0 0 10 0
   2: 0100007F:0BB8 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 42102 1 0000000000000000 100 0 0 10 0
";
        let sockets = parse_proc_net(sample, Protocol::Tcp, false);
        assert_eq!(sockets.len(), 2);
        assert_eq!(sockets[0].port, 3000);
        assert_eq!(sockets[0].bind_address, "127.0.0.1:3000");
        assert_eq!(sockets[0].inode, 42100);
        assert_eq!(sockets[1].port, 5432);
        assert_eq!(sockets[1].bind_address, "*:5432");
    }

    #[test]
    fn parses_proc_net_tcp6_listen() {
        let sample = "\
  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000000000000000000000000000:1F90 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 99001 1 0 100 0 0 10 0
";
        let sockets = parse_proc_net(sample, Protocol::Tcp, true);
        assert_eq!(sockets.len(), 1);
        assert_eq!(sockets[0].port, 8080);
        assert_eq!(sockets[0].bind_address, "*:8080");
        assert_eq!(sockets[0].inode, 99001);
    }
}
