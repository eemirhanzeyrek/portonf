use std::collections::{BTreeMap, HashSet};
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::ptr;

use anyhow::{anyhow, Result};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

use crate::context::detect_context;
use crate::model::{KillSignal, PortEntry, Protocol};
use crate::platform::PortScanner;

#[derive(Debug, Clone)]
struct WinSocket {
    pid: u32,
    protocol: Protocol,
    bind_address: String,
    port: u16,
}

pub struct WindowsScanner {
    sys: System,
    users: Users,
}

impl WindowsScanner {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            users: Users::new_with_refreshed_list(),
        }
    }
}

impl PortScanner for WindowsScanner {
    fn scan(&mut self, include_udp: bool) -> Result<Vec<PortEntry>> {
        let mut raw_sockets = Vec::new();
        raw_sockets.extend(get_tcp_v4_listeners());
        raw_sockets.extend(get_tcp_v6_listeners());

        if include_udp {
            raw_sockets.extend(get_udp_v4_sockets());
            raw_sockets.extend(get_udp_v6_sockets());
        }

        // Deduplicate IPv4 + IPv6 bindings for the same (port, protocol, pid)
        let mut grouped: BTreeMap<(u16, Protocol, u32), Vec<String>> = BTreeMap::new();
        for sock in raw_sockets {
            if sock.port == 0 {
                continue;
            }
            let key = (sock.port, sock.protocol, sock.pid);
            let addrs = grouped.entry(key).or_default();
            if !addrs.contains(&sock.bind_address) {
                addrs.push(sock.bind_address);
            }
        }

        let pids: Vec<Pid> = grouped
            .keys()
            .map(|(_, _, pid)| Pid::from_u32(*pid))
            .collect();

        let refresh_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_user(UpdateKind::Always)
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
        for ((port, protocol, pid), bind_addresses) in grouped {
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
                user,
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
                let user = proc_info
                    .user_id()
                    .and_then(|uid| self.users.get_user_by_id(uid))
                    .map(|u| u.name().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                let cwd: Option<PathBuf> = proc_info.cwd().map(|p| p.to_path_buf());
                let exe: Option<PathBuf> = proc_info.exe().map(|p| p.to_path_buf());

                (
                    name,
                    full_cmd,
                    cmd_parts,
                    user,
                    cwd,
                    exe,
                    proc_info.memory(),
                    proc_info.cpu_usage(),
                    proc_info.run_time(),
                )
            } else {
                let fallback = if pid == 4 {
                    "System".to_string()
                } else {
                    format!("pid-{pid}")
                };
                (
                    fallback.clone(),
                    fallback,
                    Vec::new(),
                    if pid <= 4 {
                        "SYSTEM".to_string()
                    } else {
                        "unknown".to_string()
                    },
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

    fn kill_process(&self, pid: u32, _signal: KillSignal) -> Result<()> {
        if pid <= 4 {
            return Err(anyhow!("Refusing to terminate critical Windows PID {pid}"));
        }

        // SAFETY: Standard Win32 process termination APIs with checked handle lifecycle.
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if handle.is_null() {
                let err = io::Error::last_os_error();
                return Err(anyhow!(
                    "Failed to open PID {pid} (try running as Administrator): {err}"
                ));
            }

            let ok = TerminateProcess(handle, 1);
            let err = io::Error::last_os_error();
            CloseHandle(handle);

            if ok == 0 {
                return Err(anyhow!("Failed to terminate PID {pid}: {err}"));
            }
        }

        Ok(())
    }
}

fn get_tcp_v4_listeners() -> Vec<WinSocket> {
    let mut size: u32 = 0;
    // SAFETY: Query required buffer size first with null pointer.
    let rc = unsafe {
        GetExtendedTcpTable(
            ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if rc != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u8; size as usize];
    // SAFETY: Buffer is allocated with the exact size returned by Win32.
    let rc = unsafe {
        GetExtendedTcpTable(
            buffer.as_mut_ptr().cast(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if rc != NO_ERROR {
        return Vec::new();
    }

    // SAFETY: `buffer` holds a valid `MIB_TCPTABLE_OWNER_PID` header followed by `dwNumEntries` rows.
    unsafe {
        let table = buffer.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
        let count = (*table).dwNumEntries as usize;
        let rows_ptr = ptr::addr_of!((*table).table).cast::<MIB_TCPROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(rows_ptr, count);

        rows.iter()
            .map(|row| {
                let port = u16::from_be(row.dwLocalPort as u16);
                let addr = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
                let bind_address = if addr.is_unspecified() {
                    format!("*:{port}")
                } else {
                    format!("{addr}:{port}")
                };
                WinSocket {
                    pid: row.dwOwningPid,
                    protocol: Protocol::Tcp,
                    bind_address,
                    port,
                }
            })
            .collect()
    }
}

fn get_tcp_v6_listeners() -> Vec<WinSocket> {
    let mut size: u32 = 0;
    let rc = unsafe {
        GetExtendedTcpTable(
            ptr::null_mut(),
            &mut size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if rc != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u8; size as usize];
    let rc = unsafe {
        GetExtendedTcpTable(
            buffer.as_mut_ptr().cast(),
            &mut size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if rc != NO_ERROR {
        return Vec::new();
    }

    unsafe {
        let table = buffer.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
        let count = (*table).dwNumEntries as usize;
        let rows_ptr = ptr::addr_of!((*table).table).cast::<MIB_TCP6ROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(rows_ptr, count);

        rows.iter()
            .map(|row| {
                let port = u16::from_be(row.dwLocalPort as u16);
                let addr = Ipv6Addr::from(row.ucLocalAddr);
                let bind_address = if addr.is_unspecified() {
                    format!("*:{port}")
                } else {
                    format!("[{addr}]:{port}")
                };
                WinSocket {
                    pid: row.dwOwningPid,
                    protocol: Protocol::Tcp,
                    bind_address,
                    port,
                }
            })
            .collect()
    }
}

fn get_udp_v4_sockets() -> Vec<WinSocket> {
    let mut size: u32 = 0;
    let rc = unsafe {
        GetExtendedUdpTable(
            ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if rc != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u8; size as usize];
    let rc = unsafe {
        GetExtendedUdpTable(
            buffer.as_mut_ptr().cast(),
            &mut size,
            0,
            AF_INET as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if rc != NO_ERROR {
        return Vec::new();
    }

    unsafe {
        let table = buffer.as_ptr().cast::<MIB_UDPTABLE_OWNER_PID>();
        let count = (*table).dwNumEntries as usize;
        let rows_ptr = ptr::addr_of!((*table).table).cast::<MIB_UDPROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(rows_ptr, count);

        rows.iter()
            .map(|row| {
                let port = u16::from_be(row.dwLocalPort as u16);
                let addr = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
                let bind_address = if addr.is_unspecified() {
                    format!("*:{port}")
                } else {
                    format!("{addr}:{port}")
                };
                WinSocket {
                    pid: row.dwOwningPid,
                    protocol: Protocol::Udp,
                    bind_address,
                    port,
                }
            })
            .collect()
    }
}

fn get_udp_v6_sockets() -> Vec<WinSocket> {
    let mut size: u32 = 0;
    let rc = unsafe {
        GetExtendedUdpTable(
            ptr::null_mut(),
            &mut size,
            0,
            AF_INET6 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if rc != ERROR_INSUFFICIENT_BUFFER || size == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u8; size as usize];
    let rc = unsafe {
        GetExtendedUdpTable(
            buffer.as_mut_ptr().cast(),
            &mut size,
            0,
            AF_INET6 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if rc != NO_ERROR {
        return Vec::new();
    }

    unsafe {
        let table = buffer.as_ptr().cast::<MIB_UDP6TABLE_OWNER_PID>();
        let count = (*table).dwNumEntries as usize;
        let rows_ptr = ptr::addr_of!((*table).table).cast::<MIB_UDP6ROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(rows_ptr, count);

        rows.iter()
            .map(|row| {
                let port = u16::from_be(row.dwLocalPort as u16);
                let addr = Ipv6Addr::from(row.ucLocalAddr);
                let bind_address = if addr.is_unspecified() {
                    format!("*:{port}")
                } else {
                    format!("[{addr}]:{port}")
                };
                WinSocket {
                    pid: row.dwOwningPid,
                    protocol: Protocol::Udp,
                    bind_address,
                    port,
                }
            })
            .collect()
    }
}
