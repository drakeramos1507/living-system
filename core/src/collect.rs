//! Snapshot-based telemetry collection.
//!
//! The collector takes one coherent sample per tick: process table first, then
//! the TCP/UDP tables, then it associates sockets to processes by PID. Each
//! process is identified by PID + kernel creation time so PID reuse cannot merge
//! two different processes.
//!
//! Command lines and token elevation are immutable for the lifetime of a
//! process, so they are cached by process identity and queried only once.

use crate::model::{
    stable_key, Activity, Collection, ConnectionSample, Endpoint, InterfaceInfo, NetworkConfig,
    ProcessSample, Protocol, Scope,
};
use crate::net;
use crate::win;
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::time::Instant;

pub struct Collector {
    cmdlines: HashMap<String, Option<String>>,
    elevations: HashMap<String, Option<bool>>,
    identities: win::IdentityCache,
    interfaces: Vec<InterfaceInfo>,
    network: Option<NetworkConfig>,
    tick: u64,
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

impl Collector {
    pub fn new() -> Self {
        Self {
            cmdlines: HashMap::new(),
            elevations: HashMap::new(),
            identities: HashMap::new(),
            interfaces: Vec::new(),
            network: None,
            tick: 0,
        }
    }

    pub fn collect(&mut self) -> Collection {
        let started = Instant::now();
        let mut errors = Vec::new();

        let raw_processes = win::enumerate_processes_cached(&mut self.identities);
        if raw_processes.is_empty() {
            errors.push("Process table returned no rows (permission or API failure).".to_string());
        }

        let mut processes = Vec::with_capacity(raw_processes.len());
        let mut alive = HashSet::new();
        let mut by_pid: HashMap<u32, (String, String)> = HashMap::new();

        for raw in &raw_processes {
            let (key, quality) = if raw.created_ticks > 0 {
                (
                    format!("{}:{:x}", raw.pid, raw.created_ticks),
                    "pid+creation-time",
                )
            } else {
                (format!("{}:pid-only", raw.pid), "pid-only")
            };
            alive.insert(key.clone());
            let name = raw
                .exe
                .as_ref()
                .and_then(|path| path.file_name())
                .and_then(|value| value.to_str())
                .map(|value| value.to_string())
                .unwrap_or_else(|| raw.name.clone());
            let exe = raw
                .exe
                .as_ref()
                .map(|path| normalize_path(&path.to_string_lossy()));
            let cmdline = if raw.pid == 0 || raw.pid == 4 {
                None
            } else if let Some(cached) = self.cmdlines.get(&key) {
                cached.clone()
            } else {
                let value = win::command_line(raw.pid);
                self.cmdlines.insert(key.clone(), value.clone());
                value
            };
            let elevated = if raw.pid == 0 || raw.pid == 4 {
                None
            } else if let Some(cached) = self.elevations.get(&key) {
                *cached
            } else {
                let value = win::process_elevation(raw.pid);
                self.elevations.insert(key.clone(), value);
                value
            };
            by_pid.insert(raw.pid, (key.clone(), name.clone()));
            processes.push(ProcessSample {
                key,
                pid: raw.pid,
                parent_pid: raw.parent_pid,
                name,
                exe,
                cmdline,
                user: raw.user.clone(),
                created: raw.created.clone(),
                elevated,
                cpu_percent: 0.0,
                cpu_ticks: raw.kernel_100ns.saturating_add(raw.user_100ns),
                working_set: raw.working_set,
                identity_quality: quality.to_string(),
            });
        }
        self.cmdlines.retain(|key, _| alive.contains(key));
        self.elevations.retain(|key, _| alive.contains(key));
        self.identities.retain(|key, _| alive.contains(key));

        let mut connections = Vec::new();
        let mut seen_keys = HashSet::new();
        let mut duplicates = 0usize;

        let mut push = |protocol: Protocol,
                        state: &str,
                        local: Endpoint,
                        remote: Option<Endpoint>,
                        pid: u32| {
            // PID 0 rows are kernel-held sockets (typically TIME_WAIT) and have no
            // real owning process, even though the process table lists PID 0.
            let (process_key, process_name) = if pid == 0 {
                (None, "Kernel (no owning process)".to_string())
            } else {
                match by_pid.get(&pid) {
                    Some((key, name)) => (Some(key.clone()), name.clone()),
                    None => (None, format!("Unresolved process (PID {})", pid)),
                }
            };
            let activity = match protocol {
                Protocol::Tcp if state == "LISTEN" => Activity::Listening,
                Protocol::Tcp => Activity::Active,
                Protocol::Udp => Activity::Bound,
            };
            let scope = net::classify_scope(remote.as_ref(), &local, activity);
            let remote_text = remote
                .as_ref()
                .map(|value| value.display())
                .unwrap_or_else(|| "-".to_string());
            let key = stable_key(&[
                protocol.as_str(),
                state,
                &local.address,
                &local.port.to_string(),
                &remote_text,
                &pid.to_string(),
                process_key.as_deref().unwrap_or("-"),
            ]);
            if !seen_keys.insert(key.clone()) {
                duplicates += 1;
                return;
            }
            connections.push(ConnectionSample {
                key,
                protocol,
                state: state.to_string(),
                local,
                remote,
                pid,
                process_key,
                process_name,
                scope,
                activity,
            });
        };

        for row in win::tcp_connections() {
            let local_addr = format_addr(&row.local_addr, row.v6);
            let local = Endpoint::new(local_addr, row.local_port);
            let remote =
                if row.remote_port == 0 && (row.remote_addr.iter().all(|&value| value == 0)) {
                    None
                } else {
                    Some(Endpoint::new(
                        format_addr(&row.remote_addr, row.v6),
                        row.remote_port,
                    ))
                };
            push(
                Protocol::Tcp,
                tcp_state_name(row.state),
                local,
                remote,
                row.pid,
            );
        }

        for row in win::udp_endpoints() {
            let local = Endpoint::new(format_addr(&row.local_addr, row.v6), row.local_port);
            push(Protocol::Udp, "BOUND", local, None, row.pid);
        }

        if connections.is_empty() {
            errors.push("No TCP or UDP endpoints were returned.".to_string());
        }

        if self.tick.is_multiple_of(10) || self.interfaces.is_empty() {
            let adapters = win::interfaces();
            if !adapters.is_empty() {
                self.interfaces = adapters
                    .into_iter()
                    .map(|adapter| InterfaceInfo {
                        name: adapter.name,
                        description: adapter.description,
                        mac: adapter.mac,
                        ipv4: adapter.ipv4,
                        gateways: adapter.gateways,
                    })
                    .collect();
            }
            self.network = win::network_config().map(|config| NetworkConfig {
                hostname: config.hostname,
                domain: config.domain,
                dns_servers: config.dns_servers,
            });
        }

        self.tick = self.tick.wrapping_add(1);

        Collection {
            processes,
            connections,
            interfaces: self.interfaces.clone(),
            network: self.network.clone(),
            errors,
            duration_ms: started.elapsed().as_millis() as u64,
            duplicates,
        }
    }
}

fn format_addr(bytes: &[u8; 16], v6: bool) -> String {
    if v6 {
        Ipv6Addr::from(*bytes).to_string()
    } else {
        Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]).to_string()
    }
}

fn tcp_state_name(state: u32) -> &'static str {
    match state {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RECV",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

pub fn normalize_path(raw: &str) -> String {
    let value = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix(r"\??\"))
        .unwrap_or(raw);
    value.to_string()
}

/// Scope for a raw address, exposed for the storage layer and tests.
pub fn scope_for_address(address: &str) -> Scope {
    net::scope_of_ip(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_prefix_is_removed() {
        assert_eq!(
            normalize_path(r"\\?\C:\Windows\System32\notepad.exe"),
            r"C:\Windows\System32\notepad.exe"
        );
        assert_eq!(
            normalize_path(r"C:\Windows\notepad.exe"),
            r"C:\Windows\notepad.exe"
        );
    }

    #[test]
    fn tcp_states_are_named() {
        assert_eq!(tcp_state_name(2), "LISTEN");
        assert_eq!(tcp_state_name(5), "ESTABLISHED");
        assert_eq!(tcp_state_name(99), "UNKNOWN");
    }

    #[test]
    fn collection_uses_real_apis() {
        let mut collector = Collector::new();
        let sample = collector.collect();
        assert!(
            !sample.processes.is_empty(),
            "expected a non-empty process table"
        );
        assert!(sample.duration_ms < 10_000);
        for connection in &sample.connections {
            assert!(!connection.local.address.is_empty());
            if connection.state == "LISTEN" {
                assert_eq!(connection.activity, Activity::Listening);
            }
        }
        for process in &sample.processes {
            if let Some(created) = &process.created {
                assert!(
                    created.contains('T'),
                    "creation time should be ISO formatted"
                );
            }
        }
    }
}
