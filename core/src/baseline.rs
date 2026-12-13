//! Behavioral baseline and transparent notification rules.
//!
//! There is no machine learning here. The baseline is a set of observed
//! executables, internet destinations, listeners and process ancestry pairs.
//! Notifications state exactly which observation was new. A previously observed
//! item is not automatically trustworthy; approval is an explicit operator act.

use crate::enrich::Enrichment;
use crate::model::{now_ms, Classification, Collection, ProcessSample};
use crate::settings::Settings;
use crate::store::{BaselineMark, BaselineSnapshot, NewNotification, Store};
use serde_json::json;
use std::collections::{HashMap, HashSet};

pub struct BaselineState {
    pub snapshot: BaselineSnapshot,
    pub initialized: bool,
    pub seeded_at: Option<i64>,
    recent_rules: HashMap<String, (i64, u32)>,
}

pub struct Assessment {
    pub notifications: Vec<NewNotification>,
    pub suppressed: u32,
}

impl BaselineState {
    pub fn load(store: &Store) -> Self {
        let initialized = store.baseline_initialized();
        let seeded_at = store
            .get_meta("baseline_initialized_at")
            .ok()
            .flatten()
            .and_then(|value| value.parse::<i64>().ok());
        Self {
            snapshot: store.load_baseline().unwrap_or_default(),
            initialized,
            seeded_at,
            recent_rules: HashMap::new(),
        }
    }

    /// First trustworthy inventory. Writes every observation with origin=seed
    /// and no notifications, then marks the baseline as initialized.
    pub fn seed(&mut self, store: &mut Store, collection: &Collection) -> Result<(), String> {
        let now = now_ms();
        let mut exes = HashSet::new();
        for process in &collection.processes {
            if let Some(exe) = &process.exe {
                let key = exe.to_lowercase();
                if exes.insert(key) {
                    store.record_executable(exe, None, "seed")?;
                }
            }
        }
        for connection in &collection.connections {
            if let Some(remote) = &connection.remote {
                if !remote.is_loopback() && !remote.is_unspecified() {
                    store.record_destination(&remote.address, "seed")?;
                }
            }
            let key = listener_key(
                connection.protocol.as_str(),
                &connection.local.address,
                connection.local.port,
            );
            if store
                .record_listener(
                    connection.protocol.as_str(),
                    &connection.local.address,
                    connection.local.port,
                    "seed",
                )
                .is_ok()
            {
                let _ = key;
            }
        }
        let by_pid: HashMap<u32, &ProcessSample> = collection
            .processes
            .iter()
            .map(|value| (value.pid, value))
            .collect();
        for child in &collection.processes {
            if let (Some(child_exe), Some(parent)) = (&child.exe, by_pid.get(&child.parent_pid)) {
                if let Some(parent_exe) = &parent.exe {
                    if !parent_exe.eq_ignore_ascii_case(child_exe) {
                        store.record_ancestry(parent_exe, child_exe, "seed")?;
                    }
                }
            }
        }
        store.mark_baseline_initialized()?;
        self.snapshot = store.load_baseline()?;
        self.initialized = true;
        self.seeded_at = Some(now);
        let _ = store.insert_event(
            "baseline",
            "baseline:initial-inventory",
            &format!(
                "Initial baseline established: {} executables, {} destinations, {} listeners.",
                self.snapshot.executables.len(),
                self.snapshot.destinations.len(),
                self.snapshot.listeners.len()
            ),
            Classification::Familiar,
        );
        Ok(())
    }

    pub fn assess(
        &mut self,
        store: &mut Store,
        collection: &Collection,
        enrichment: &Enrichment,
        settings: &Settings,
    ) -> Result<Assessment, String> {
        let mut notifications = Vec::new();
        let mut suppressed = 0u32;
        let now = now_ms();

        let mut exes: HashSet<String> = HashSet::new();
        for process in &collection.processes {
            let Some(exe) = &process.exe else { continue };
            let key = exe.to_lowercase();
            if !exes.insert(key) {
                continue;
            }
            let fact = enrichment.lookup(exe);
            let sha = fact.and_then(|value| value.sha256.as_deref());
            let is_new = store.record_executable(exe, sha, "observed")?;
            if is_new {
                self.snapshot.executables.insert(
                    exe.clone(),
                    BaselineMark {
                        approved: false,
                        origin: "observed".to_string(),
                        first_seen: now,
                    },
                );
                if settings.rule_new_executable {
                    let notification = NewNotification {
                        rule: "new_executable".to_string(),
                        classification: Classification::New,
                        title: "New executable observed".to_string(),
                        subject: exe.clone(),
                        detail: format!(
                            "{} (PID {}) was not present in the baseline.",
                            process.name, process.pid
                        ),
                        evidence: json!({
                            "path": exe,
                            "sha256": sha,
                            "signature": fact.and_then(|value| value.signature.as_deref()),
                            "pid": process.pid,
                            "parent_pid": process.parent_pid,
                            "user": process.user,
                            "created": process.created,
                            "cmdline": truncate(process.cmdline.as_deref().unwrap_or(""), 300),
                            "observed_at": now,
                        })
                        .to_string(),
                        dedupe_key: format!("new-exec:{}", exe.to_lowercase()),
                    };
                    if self.allow("new_executable", settings) {
                        notifications.push(notification);
                    } else {
                        suppressed += 1;
                    }
                }
            }
        }

        let mut destinations: HashSet<String> = HashSet::new();
        let mut listener_keys: HashSet<String> = HashSet::new();
        for connection in &collection.connections {
            if let Some(remote) = &connection.remote {
                if !remote.is_loopback() && !remote.is_unspecified() && remote.port != 0 {
                    let key = remote.address.clone();
                    if destinations.insert(key.clone()) {
                        let is_new = store.record_destination(&key, "observed")?;
                        if is_new {
                            self.snapshot.destinations.insert(
                                key.clone(),
                                BaselineMark {
                                    approved: false,
                                    origin: "observed".to_string(),
                                    first_seen: now,
                                },
                            );
                            if settings.rule_new_destination
                                && connection.scope == crate::model::Scope::Internet
                            {
                                let notification = NewNotification {
                                    rule: "new_destination".to_string(),
                                    classification: Classification::New,
                                    title: "New external destination".to_string(),
                                    subject: key.clone(),
                                    detail: format!(
                                        "{} → {} ({}) is a destination not present in the baseline.",
                                        connection.process_name,
                                        remote.display(),
                                        connection.protocol.label()
                                    ),
                                    evidence: json!({
                                        "remote": remote.display(),
                                        "remote_address": remote.address,
                                        "remote_port": remote.port,
                                        "scope": connection.scope.as_str(),
                                        "protocol": connection.protocol.label(),
                                        "state": connection.state,
                                        "process": connection.process_name,
                                        "pid": connection.pid,
                                        "observed_at": now,
                                    })
                                    .to_string(),
                                    dedupe_key: format!("new-dest:{}", key),
                                };
                                if self.allow("new_destination", settings) {
                                    notifications.push(notification);
                                } else {
                                    suppressed += 1;
                                }
                            }
                        }
                    }
                }
            }

            let key = listener_key(
                connection.protocol.as_str(),
                &connection.local.address,
                connection.local.port,
            );
            if !listener_keys.insert(key.clone()) {
                continue;
            }
            let is_new = store.record_listener(
                connection.protocol.as_str(),
                &connection.local.address,
                connection.local.port,
                "observed",
            )?;
            if is_new {
                self.snapshot.listeners.insert(
                    key.clone(),
                    BaselineMark {
                        approved: false,
                        origin: "observed".to_string(),
                        first_seen: now,
                    },
                );
            }
            let tcp_listener = connection.protocol == crate::model::Protocol::Tcp
                && connection.activity == crate::model::Activity::Listening;
            let exposed = !connection.local.is_loopback();
            if is_new && tcp_listener && exposed && settings.rule_new_listener {
                let notification = NewNotification {
                    rule: "new_listener".to_string(),
                    classification: Classification::New,
                    title: "New TCP listener".to_string(),
                    subject: format!("{} {}", connection.local.display(), connection.process_name),
                    detail: format!(
                        "{} is listening on {} and was not in the baseline.",
                        connection.process_name,
                        connection.local.display()
                    ),
                    evidence: json!({
                        "protocol": "TCP",
                        "local": connection.local.display(),
                        "bind": connection.local.address,
                        "port": connection.local.port,
                        "process": connection.process_name,
                        "pid": connection.pid,
                        "observed_at": now,
                    })
                    .to_string(),
                    dedupe_key: format!("new-listener:{}", key),
                };
                if self.allow("new_listener", settings) {
                    notifications.push(notification);
                } else {
                    suppressed += 1;
                }
            }
        }

        if settings.rule_new_ancestry {
            let by_pid: HashMap<u32, &ProcessSample> = collection
                .processes
                .iter()
                .map(|value| (value.pid, value))
                .collect();
            let mut pairs = HashSet::new();
            for child in &collection.processes {
                let (Some(child_exe), Some(parent)) = (&child.exe, by_pid.get(&child.parent_pid))
                else {
                    continue;
                };
                let Some(parent_exe) = &parent.exe else {
                    continue;
                };
                if parent_exe.eq_ignore_ascii_case(child_exe) {
                    continue;
                }
                let key = format!("{}|{}", parent_exe, child_exe);
                if !pairs.insert(key.clone()) {
                    continue;
                }
                let is_new = store.record_ancestry(parent_exe, child_exe, "observed")?;
                if !is_new {
                    continue;
                }
                self.snapshot.ancestry.insert(
                    key.clone(),
                    BaselineMark {
                        approved: false,
                        origin: "observed".to_string(),
                        first_seen: now,
                    },
                );
                let notification = NewNotification {
                    rule: "new_ancestry".to_string(),
                    classification: Classification::New,
                    title: "New process ancestry".to_string(),
                    subject: format!("{} → {}", parent.name, child.name),
                    detail: format!(
                        "{} (PID {}) launched {} (PID {}); this parent/child pair is new.",
                        parent.name, parent.pid, child.name, child.pid
                    ),
                    evidence: json!({
                        "parent_path": parent_exe,
                        "parent_pid": parent.pid,
                        "child_path": child_exe,
                        "child_pid": child.pid,
                        "user": child.user,
                        "observed_at": now,
                    })
                    .to_string(),
                    dedupe_key: format!("ancestry:{}", key.to_lowercase()),
                };
                if self.allow("new_ancestry", settings) {
                    notifications.push(notification);
                } else {
                    suppressed += 1;
                }
            }
        }

        if settings.rule_unsigned_network {
            let mut connected_exes: HashMap<String, (String, usize, Vec<String>)> = HashMap::new();
            for connection in &collection.connections {
                if connection.activity == crate::model::Activity::Bound {
                    continue;
                }
                if connection.scope != crate::model::Scope::Internet
                    && connection.scope != crate::model::Scope::Lan
                {
                    continue;
                }
                let Some(process) = collection
                    .processes
                    .iter()
                    .find(|value| value.pid == connection.pid)
                else {
                    continue;
                };
                let Some(exe) = &process.exe else { continue };
                let entry = connected_exes
                    .entry(exe.to_lowercase())
                    .or_insert_with(|| (exe.clone(), 0, Vec::new()));
                entry.1 += 1;
                if let Some(remote) = &connection.remote {
                    if entry.2.len() < 5 {
                        entry.2.push(remote.display());
                    }
                }
            }
            for (lower, (exe, count, destinations)) in connected_exes {
                let Some(fact) = enrichment.lookup(&exe) else {
                    continue;
                };
                let Some(signature) = fact.signature.as_deref() else {
                    continue;
                };
                if !signature_problem(signature) {
                    continue;
                }
                if self
                    .snapshot
                    .executables
                    .get(&exe)
                    .map(|mark| mark.known())
                    .unwrap_or(false)
                {
                    continue;
                }
                let notification = NewNotification {
                    rule: "signature_network".to_string(),
                    classification: Classification::Anomalous,
                    title: "Unsigned process with network activity".to_string(),
                    subject: exe.clone(),
                    detail: format!(
                        "{} owns {} non-loopback connection(s) and its signature state is \"{}\".",
                        exe, count, signature
                    ),
                    evidence: json!({
                        "path": exe,
                        "signature": signature,
                        "sha256": fact.sha256,
                        "connections": count,
                        "sample_destinations": destinations,
                        "observed_at": now,
                    })
                    .to_string(),
                    dedupe_key: format!("signature-network:{}", lower),
                };
                if self.allow("signature_network", settings) {
                    notifications.push(notification);
                } else {
                    suppressed += 1;
                }
            }
        }

        Ok(Assessment {
            notifications,
            suppressed,
        })
    }

    pub fn approve(&mut self, kind: &str, key: &str) {
        let target = match kind {
            "executable" => self.snapshot.executables.get_mut(key),
            "destination" => self.snapshot.destinations.get_mut(key),
            _ => None,
        };
        if let Some(mark) = target {
            mark.approved = true;
        }
    }

    fn allow(&mut self, rule: &str, settings: &Settings) -> bool {
        if !settings.notifications_enabled {
            return false;
        }
        let now = now_ms();
        let entry = self
            .recent_rules
            .entry(rule.to_string())
            .or_insert((now, 0));
        if now - entry.0 >= 60_000 {
            *entry = (now, 0);
        }
        if entry.1 >= settings.notification_max_per_minute {
            false
        } else {
            entry.1 += 1;
            true
        }
    }

    /// UI classification: approved or seeded entities are familiar, fresh
    /// observations are new. Manual classifications are applied by the engine.
    pub fn executable_class(&self, path: &str) -> Classification {
        match self.snapshot.executables.get(path) {
            Some(mark) if mark.known() => Classification::Familiar,
            Some(_) => Classification::New,
            None => Classification::New,
        }
    }

    pub fn destination_class(&self, address: &str) -> Classification {
        match self.snapshot.destinations.get(address) {
            Some(mark) if mark.known() => Classification::Familiar,
            Some(_) => Classification::New,
            None => Classification::New,
        }
    }
}

fn listener_key(protocol: &str, local_addr: &str, port: u16) -> String {
    format!("{}|{}|{}", protocol, local_addr, port)
}

fn signature_problem(signature: &str) -> bool {
    matches!(
        signature,
        "Unsigned" | "Expired" | "Revoked" | "Untrusted root" | "Wrong usage" | "Invalid signature"
    ) || signature.starts_with("Invalid")
}

fn truncate(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        value.to_string()
    } else {
        let mut out: String = value.chars().take(limit).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_that_should_not_alert() {
        assert!(!signature_problem("Valid"));
        assert!(!signature_problem("Unverified (0x800B0100)"));
    }

    #[test]
    fn signatures_that_should_alert() {
        assert!(signature_problem("Unsigned"));
        assert!(signature_problem("Invalid signature"));
        assert!(signature_problem("Expired"));
    }

    #[test]
    fn listener_key_is_stable() {
        assert_eq!(listener_key("tcp", "0.0.0.0", 80), "tcp|0.0.0.0|80");
    }

    fn collection_with(exe: &str, remote: &str) -> Collection {
        use crate::model::{Activity, ConnectionSample, Endpoint, Protocol, Scope};
        let process = ProcessSample {
            key: "100:abc".to_string(),
            pid: 100,
            parent_pid: 4,
            name: exe.rsplit('\\').next().unwrap_or(exe).to_string(),
            exe: Some(exe.to_string()),
            cmdline: Some(format!("\"{}\" --demo", exe)),
            user: Some("DEMO\\operator".to_string()),
            created: Some("2026-01-01T00:00:00Z".to_string()),
            elevated: Some(false),
            cpu_percent: 0.0,
            cpu_ticks: 0,
            working_set: 4096,
            identity_quality: "pid+creation-time".to_string(),
        };
        let endpoint = Endpoint::new(remote, 443);
        let connection = ConnectionSample {
            key: format!("{}|{}", exe, remote),
            protocol: Protocol::Tcp,
            state: "ESTABLISHED".to_string(),
            local: Endpoint::new("10.0.0.5", 50000),
            remote: Some(endpoint),
            pid: 100,
            process_key: Some("100:abc".to_string()),
            process_name: process.name.clone(),
            scope: Scope::Internet,
            activity: Activity::Active,
        };
        Collection {
            processes: vec![process],
            connections: vec![connection],
            interfaces: Vec::new(),
            network: None,
            errors: Vec::new(),
            duration_ms: 1,
            duplicates: 0,
        }
    }

    #[test]
    fn novelty_is_reported_once_and_then_acknowledged_by_state() {
        let mut store = Store::open_in_memory().unwrap();
        let mut baseline = BaselineState::load(&store);
        let enrichment = Enrichment::new(Vec::new());
        let settings = Settings::default();
        let seeded = collection_with(r"C:\demo\known.exe", "203.0.113.10");
        baseline.seed(&mut store, &seeded).unwrap();
        assert!(baseline.initialized);

        let fresh = collection_with(r"C:\demo\brand-new.exe", "203.0.113.99");
        let assessment = baseline
            .assess(&mut store, &fresh, &enrichment, &settings)
            .unwrap();
        assert!(
            assessment
                .notifications
                .iter()
                .any(|value| value.rule == "new_executable"),
            "expected a new executable notification"
        );
        assert!(
            assessment
                .notifications
                .iter()
                .any(|value| value.rule == "new_destination"),
            "expected a new destination notification"
        );

        let repeated = baseline
            .assess(&mut store, &fresh, &enrichment, &settings)
            .unwrap();
        assert!(
            repeated.notifications.is_empty(),
            "a baseline observation must not notify twice"
        );
    }
}
