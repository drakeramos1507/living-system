//! Engine: collection tick, persistence, baseline assessment and the bounded
//! view model consumed by the desktop UI.

use crate::baseline::BaselineState;
use crate::collect::Collector;
use crate::enrich::{Enrichment, FileFact};
use crate::model::{
    iso_from_ms, now_ms, Activity, Classification, ConnectionSample, InterfaceInfo, NetworkConfig,
    ProcessSample, Scope,
};
use crate::settings::Settings;
use crate::store::{
    ClassificationRow, EventRecord, SnapshotItem, SnapshotSummary, Store, StoredConnection,
    StoredNotification, StoredProcess,
};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Instant;

const UNATTRIBUTED: &str = "__unattributed__";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    pub generated_at: i64,
    pub generated_at_text: String,
    pub paused: bool,
    pub baseline_initialized: bool,
    pub baseline_seeded_at: Option<i64>,
    pub baseline_seeded_at_text: Option<String>,
    pub status: StatusView,
    pub metrics: MetricsView,
    pub host: HostView,
    pub totals: TotalsView,
    pub regions: Vec<RegionView>,
    pub groups: Vec<GroupView>,
    pub processes: Vec<ProcessCardView>,
    pub notifications: Vec<NotificationView>,
    pub events: Vec<EventView>,
    pub snapshots: Vec<SnapshotSummaryView>,
    pub settings: Settings,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    pub collector: String,
    pub elevated: bool,
    pub errors: Vec<String>,
    pub duplicates: usize,
    pub last_tick_at: i64,
    pub last_tick_text: String,
    pub started_at: i64,
    pub started_at_text: String,
    pub refresh_ms: u64,
    pub source: String,
    pub database_path: String,
    pub limitations: Vec<String>,
    pub pid_only_identities: usize,
    pub enrichment_pending: usize,
    pub enrichment_completed: u64,
    pub suppressed_notifications: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsView {
    pub collection_duration_ms: u64,
    pub tick_duration_ms: u64,
    pub self_cpu_percent: f32,
    pub sample_window_ms: u64,
    pub self_memory_bytes: u64,
    pub self_process_count: usize,
    pub db_bytes: u64,
    pub process_rows: i64,
    pub connection_rows: i64,
    pub unacknowledged_notifications: i64,
    pub group_count: usize,
    pub connection_count: usize,
    pub active_connections: usize,
    pub listening_connections: usize,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostView {
    pub hostname: String,
    pub domain: String,
    pub platform: String,
    pub dns_servers: Vec<String>,
    pub interfaces: Vec<InterfaceInfo>,
    pub network_available: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalsView {
    pub processes: usize,
    pub applications: usize,
    pub connections: usize,
    pub internet: usize,
    pub lan: usize,
    pub loopback: usize,
    pub listening: usize,
    pub unacknowledged: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionView {
    pub key: String,
    pub name: String,
    pub status: String,
    pub count: usize,
    pub headline: String,
    pub detail: String,
    pub accent: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    pub key: String,
    pub name: String,
    pub exe: Option<String>,
    pub process_count: usize,
    pub connection_count: usize,
    pub internet: usize,
    pub lan: usize,
    pub loopback: usize,
    pub listening: usize,
    pub new_destinations: usize,
    pub classification: Classification,
    pub auto_classification: Classification,
    pub manual: bool,
    pub approved: bool,
    pub signature: Option<String>,
    pub sha256: Option<String>,
    pub signature_error: Option<String>,
    pub enrichment_pending: bool,
    pub pids: Vec<u32>,
    pub users: Vec<String>,
    pub first_seen: i64,
    pub first_seen_text: String,
    pub cpu_percent: f32,
    pub working_set: u64,
    pub elevated: Option<bool>,
    pub cmdline: Option<String>,
    pub top_remotes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionView {
    pub key: String,
    pub protocol: String,
    pub state: String,
    pub local: String,
    pub remote: Option<String>,
    pub local_address: String,
    pub local_port: u16,
    pub remote_address: Option<String>,
    pub remote_port: Option<u16>,
    pub scope: String,
    pub activity: String,
    pub pid: u32,
    pub owner: String,
    pub process_key: Option<String>,
    pub group_key: String,
    pub classification: Classification,
    pub destination_new: bool,
    pub destination_first_seen: Option<i64>,
    pub destination_first_seen_text: Option<String>,
    pub first_seen: i64,
    pub first_seen_text: String,
    pub attribution: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessView {
    pub key: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub parent_name: Option<String>,
    pub parent_exe: Option<String>,
    pub parent_alive: bool,
    pub name: String,
    pub exe: Option<String>,
    pub cmdline: Option<String>,
    pub user: Option<String>,
    pub created: Option<String>,
    pub elevated: Option<bool>,
    pub cpu_percent: f32,
    pub working_set: u64,
    pub connection_count: usize,
    pub signature: Option<String>,
    pub sha256: Option<String>,
    pub signature_error: Option<String>,
    pub enrichment_pending: bool,
    pub identity_quality: String,
    pub group_key: String,
    pub group_name: Option<String>,
    /// Classification belonging to this single process instance. Operator
    /// process classifications are stored separately from executable groups.
    pub classification: Classification,
    pub auto_classification: Classification,
    pub manual: bool,
    /// False for a process row read from local history after it exited.
    pub alive: bool,
    pub last_seen_text: Option<String>,
}

/// Lightweight card model for the process grid. It carries enough evidence to
/// search and inspect without shipping every command line on each poll.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessCardView {
    pub key: String,
    pub pid: u32,
    pub name: String,
    pub group_key: String,
    pub group_name: Option<String>,
    pub exe: Option<String>,
    pub user: Option<String>,
    pub elevated: Option<bool>,
    pub connection_count: usize,
    pub cpu_percent: f32,
    pub working_set: u64,
    pub classification: Classification,
    pub auto_classification: Classification,
    pub manual: bool,
    pub signature: Option<String>,
    pub signature_error: Option<String>,
    pub enrichment_pending: bool,
    pub identity_quality: String,
    pub alive: bool,
    pub last_seen_text: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessDetail {
    pub process: ProcessView,
    pub group: Option<GroupView>,
    pub connections: Vec<ConnectionView>,
    pub alive: bool,
    pub last_seen_text: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationView {
    pub id: i64,
    pub ts: i64,
    pub time_text: String,
    pub rule: String,
    pub classification: Classification,
    pub title: String,
    pub subject: String,
    pub detail: String,
    pub evidence: String,
    pub acknowledged: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventView {
    pub id: i64,
    pub ts: i64,
    pub time_text: String,
    pub kind: String,
    pub subject: String,
    pub detail: String,
    pub classification: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummaryView {
    pub id: i64,
    pub name: String,
    pub ts: i64,
    pub time_text: String,
    pub item_count: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupDetail {
    pub group: GroupView,
    pub processes: Vec<ProcessView>,
    pub connections: Vec<ConnectionView>,
    pub note: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DestinationDetail {
    pub address: String,
    pub classification: Classification,
    pub auto_classification: Classification,
    pub manual: bool,
    pub approved: bool,
    pub origin: String,
    pub first_seen: Option<i64>,
    pub first_seen_text: Option<String>,
    pub connections: Vec<ConnectionView>,
    pub processes: Vec<ProcessView>,
    pub notifications: Vec<NotificationView>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotItemView {
    pub kind: String,
    pub key: String,
    pub label: String,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotCompare {
    pub snapshot: SnapshotSummaryView,
    pub added: Vec<SnapshotItemView>,
    pub removed: Vec<SnapshotItemView>,
    pub changed: Vec<SnapshotChange>,
    pub unchanged: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotChange {
    pub kind: String,
    pub label: String,
    pub before: String,
    pub after: String,
}

pub struct Engine {
    store: Store,
    collector: Collector,
    enrichment: Enrichment,
    baseline: BaselineState,
    settings: Settings,
    classifications: HashMap<(String, String), ClassificationRow>,
    processes: Vec<ProcessSample>,
    connections: Vec<ConnectionSample>,
    interfaces: Vec<InterfaceInfo>,
    network: Option<NetworkConfig>,
    notifications: Vec<StoredNotification>,
    events: Vec<EventRecord>,
    view: ViewState,
    previous_cpu: HashMap<String, (u64, i64)>,
    last_tick_ts: i64,
    last_tick_ms: u64,
    last_window_ms: u64,
    last_errors: Vec<String>,
    last_duplicates: usize,
    last_collection_ms: u64,
    suppressed_total: u64,
    started_at: i64,
    paused: bool,
    ticks: u64,
    db_path: String,
}

impl Engine {
    pub fn new(store: Store) -> Result<Self, String> {
        let path = store.path_display();
        let settings = Settings::load(&store).sanitized();
        let cached: Vec<FileFact> = store.load_file_facts().unwrap_or_default();
        let enrichment = Enrichment::new(cached);
        let baseline = BaselineState::load(&store);
        let classifications = store.classifications()?;
        let started_at = now_ms();
        let mut engine = Self {
            store,
            collector: Collector::new(),
            enrichment,
            baseline,
            settings,
            classifications,
            processes: Vec::new(),
            connections: Vec::new(),
            interfaces: Vec::new(),
            network: None,
            notifications: Vec::new(),
            events: Vec::new(),
            view: ViewState {
                generated_at: started_at,
                generated_at_text: iso_from_ms(started_at),
                paused: false,
                baseline_initialized: false,
                baseline_seeded_at: None,
                baseline_seeded_at_text: None,
                status: StatusView::default(),
                metrics: MetricsView::default(),
                host: HostView::default(),
                totals: TotalsView::default(),
                regions: Vec::new(),
                groups: Vec::new(),
                processes: Vec::new(),
                notifications: Vec::new(),
                events: Vec::new(),
                snapshots: Vec::new(),
                settings: Settings::default(),
            },
            previous_cpu: HashMap::new(),
            last_tick_ts: 0,
            last_tick_ms: 0,
            last_window_ms: 0,
            last_errors: Vec::new(),
            last_duplicates: 0,
            last_collection_ms: 0,
            suppressed_total: 0,
            started_at,
            paused: false,
            ticks: 0,
            db_path: path,
        };
        engine.tick()?;
        Ok(engine)
    }

    pub fn view(&self) -> ViewState {
        self.view.clone()
    }

    pub fn refresh_ms(&self) -> u64 {
        self.settings.refresh_ms
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.view.paused = paused;
        self.view.status.collector = if paused {
            "paused".to_string()
        } else {
            "live".to_string()
        };
    }

    pub fn tick(&mut self) -> Result<(), String> {
        let tick_started = Instant::now();
        let mut errors = Vec::new();
        let mut collection = self.collector.collect();
        let now = now_ms();
        let elapsed_ms = if self.last_tick_ts > 0 {
            (now - self.last_tick_ts).max(1)
        } else {
            1
        };
        self.last_window_ms = elapsed_ms as u64;

        for process in &mut collection.processes {
            let mut percent = 0.0f32;
            if let Some((previous_ticks, _)) = self.previous_cpu.get(&process.key) {
                if process.cpu_ticks >= *previous_ticks {
                    let delta = process.cpu_ticks - *previous_ticks;
                    percent = (delta as f64 / (100.0 * elapsed_ms as f64)) as f32;
                }
            }
            process.cpu_percent = percent;
        }
        let mut current_cpu = HashMap::new();
        for process in &collection.processes {
            current_cpu.insert(process.key.clone(), (process.cpu_ticks, now));
        }
        self.previous_cpu = current_cpu;
        self.last_tick_ts = now;

        let active_owners: HashSet<&str> = collection
            .connections
            .iter()
            .filter_map(|connection| connection.process_key.as_deref())
            .collect();
        let mut requested: HashSet<String> = HashSet::new();
        for process in &collection.processes {
            // Only network-relevant executables are worth hashing and signature
            // checking. This keeps first-run CPU bounded; other file facts stay
            // explicitly unavailable instead of being guessed.
            if !active_owners.contains(process.key.as_str()) {
                continue;
            }
            if let Some(exe) = &process.exe {
                if requested.insert(exe.to_lowercase()) {
                    self.enrichment.request(exe);
                }
            }
        }
        let facts = self.enrichment.poll();
        if !facts.is_empty() {
            if let Err(error) = self.store.save_file_facts(&facts) {
                errors.push(error);
            }
        }

        if self.baseline.initialized {
            match self.baseline.assess(
                &mut self.store,
                &collection,
                &self.enrichment,
                &self.settings,
            ) {
                Ok(assessment) => {
                    for notification in &assessment.notifications {
                        if let Err(error) = self.store.insert_notification(notification) {
                            errors.push(error);
                        }
                    }
                    self.suppressed_total = self
                        .suppressed_total
                        .saturating_add(assessment.suppressed as u64);
                }
                Err(error) => errors.push(error),
            }
        } else if !collection.processes.is_empty() {
            if let Err(error) = self.baseline.seed(&mut self.store, &collection) {
                errors.push(error);
            }
        }

        if let Err(error) = self.store.upsert_processes(&collection.processes) {
            errors.push(error);
        }
        let stored: Vec<StoredConnection> = {
            let first_seen = self.store.first_seen_map();
            collection
                .connections
                .iter()
                .map(|connection| {
                    let first = first_seen.get(&connection.key).copied().unwrap_or(now);
                    StoredConnection {
                        key: connection.key.clone(),
                        protocol: connection.protocol,
                        state: connection.state.clone(),
                        local: connection.local.clone(),
                        remote: connection.remote.clone(),
                        scope: connection.scope,
                        activity: connection.activity,
                        pid: connection.pid,
                        process_key: connection.process_key.clone(),
                        first_seen: first,
                        last_seen: now,
                    }
                })
                .collect()
        };
        if let Err(error) = self.store.upsert_connections(&stored) {
            errors.push(error);
        }

        for interface in &collection.interfaces {
            if let Err(error) = self.store.record_interface(&interface.mac, &interface.name) {
                errors.push(error);
            }
        }

        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(60) {
            let connection_cutoff =
                now - (self.settings.connection_retention_hours as i64) * 3_600_000;
            let event_cutoff = now - (self.settings.event_retention_days as i64) * 86_400_000;
            if let Err(error) = self.store.prune(
                connection_cutoff,
                event_cutoff,
                self.settings.max_connection_rows as usize,
            ) {
                errors.push(error);
            }
        }

        self.processes = collection.processes;
        self.connections = collection.connections;
        self.interfaces = collection.interfaces;
        self.network = collection.network;
        self.last_errors = errors;
        self.last_duplicates = collection.duplicates;
        self.last_collection_ms = collection.duration_ms;
        self.last_tick_ms = tick_started.elapsed().as_millis() as u64;

        self.refresh_derived();
        Ok(())
    }

    pub fn acknowledge_all(&mut self) -> Result<(), String> {
        self.store.acknowledge_all()?;
        self.refresh_derived();
        Ok(())
    }

    pub fn classify(&mut self, kind: &str, key: &str, class: &str) -> Result<(), String> {
        let Some(value) = Classification::from_key(class) else {
            return Err(format!("Unknown classification: {}", class));
        };
        let normalized = normalize_key(kind, key);
        self.store
            .set_classification(kind, &normalized, value, None)?;
        self.classifications = self.store.classifications()?;
        self.refresh_derived();
        Ok(())
    }

    pub fn clear_classification(&mut self, kind: &str, key: &str) -> Result<(), String> {
        let normalized = normalize_key(kind, key);
        self.store.clear_classification(kind, &normalized)?;
        self.classifications = self.store.classifications()?;
        self.refresh_derived();
        Ok(())
    }

    pub fn approve(&mut self, kind: &str, key: &str) -> Result<(), String> {
        let normalized = normalize_key(kind, key);
        self.store.approve_baseline(kind, &normalized)?;
        self.baseline.approve(kind, key);
        self.baseline.approve(kind, &normalized);
        self.store
            .set_classification(kind, &normalized, Classification::Familiar, None)?;
        self.store.insert_event(
            "baseline",
            &normalized,
            &format!(
                "Operator approved {} as expected; classification set to familiar.",
                kind
            ),
            Classification::Familiar,
        )?;
        self.classifications = self.store.classifications()?;
        self.refresh_derived();
        Ok(())
    }

    pub fn set_settings(&mut self, settings: Settings) -> Result<(), String> {
        let settings = settings.sanitized();
        settings.save(&self.store)?;
        self.settings = settings;
        self.refresh_derived();
        Ok(())
    }

    pub fn create_snapshot(&mut self, name: &str) -> Result<i64, String> {
        let items = self.snapshot_items();
        let label = if name.trim().is_empty() {
            format!("Snapshot {}", iso_from_ms(now_ms()))
        } else {
            name.trim().to_string()
        };
        let id = self.store.create_snapshot(&label, None, &items)?;
        self.store.insert_event(
            "snapshot",
            &label,
            &format!("Snapshot created with {} inventory items.", items.len()),
            Classification::Familiar,
        )?;
        self.refresh_derived();
        Ok(id)
    }

    pub fn compare_snapshot(&mut self, id: i64) -> Result<SnapshotCompare, String> {
        let summaries = self.store.snapshots()?;
        let summary = summaries
            .iter()
            .find(|value| value.id == id)
            .ok_or_else(|| "Snapshot not found".to_string())?;
        let old = self.store.snapshot_items(id)?;
        let current = self.snapshot_items();
        let old_map: HashMap<(String, String), SnapshotItem> = old
            .into_iter()
            .map(|item| ((item.kind.clone(), item.key.clone()), item))
            .collect();
        let new_map: HashMap<(String, String), SnapshotItem> = current
            .into_iter()
            .map(|item| ((item.kind.clone(), item.key.clone()), item))
            .collect();
        let mut added = Vec::new();
        let mut removed = Vec::new();
        let mut changed = Vec::new();
        let mut unchanged = 0usize;
        for (key, item) in &new_map {
            match old_map.get(key) {
                None => added.push(item_view(item)),
                Some(previous) => {
                    if previous.detail != item.detail {
                        changed.push(SnapshotChange {
                            kind: item.kind.clone(),
                            label: item.label.clone(),
                            before: previous.detail.clone(),
                            after: item.detail.clone(),
                        });
                    } else {
                        unchanged += 1;
                    }
                }
            }
        }
        for (key, item) in &old_map {
            if !new_map.contains_key(key) {
                removed.push(item_view(item));
            }
        }
        added.sort_by(|a, b| a.label.cmp(&b.label));
        removed.sort_by(|a, b| a.label.cmp(&b.label));
        changed.sort_by(|a, b| a.label.cmp(&b.label));
        Ok(SnapshotCompare {
            snapshot: summary_view(summary.clone()),
            added,
            removed,
            changed,
            unchanged,
        })
    }

    pub fn group_detail(&self, group_key: &str) -> Option<GroupDetail> {
        let groups = self.build_groups();
        let group = groups.into_iter().find(|value| value.key == group_key)?;
        let by_key: HashMap<String, &ProcessSample> = self
            .processes
            .iter()
            .map(|process| (process.key.clone(), process))
            .collect();
        let processes = self
            .processes
            .iter()
            .filter(|process| process_group_key(process) == group_key)
            .map(|process| self.process_view(process, &by_key))
            .collect();
        let connections = self.connections_in_group(group_key, &by_key, group.classification);
        Some(GroupDetail {
            group,
            processes,
            connections,
            note: "Connections are grouped by normalized executable path. Every row is a current \
                   operating-system socket table entry; no traffic is synthesized. Time-wait and \
                   other kernel-held rows without an owning process appear under \
                   \"Unattributed endpoints\"."
                .to_string(),
        })
    }

    /// Focused investigation for one process instance. Current processes are
    /// read from the live snapshot; after exit the same key is resolved from
    /// local history so a terminated process stays inspectable.
    pub fn process_detail(&self, process_key: &str) -> Option<ProcessDetail> {
        let by_key: HashMap<String, &ProcessSample> = self
            .processes
            .iter()
            .map(|process| (process.key.clone(), process))
            .collect();
        if let Some(process) = self
            .processes
            .iter()
            .find(|process| process.key == process_key)
        {
            let group_key = process_group_key(process);
            let group = self
                .build_groups()
                .into_iter()
                .find(|value| value.key == group_key);
            let group_class = group
                .as_ref()
                .map(|value| value.classification)
                .unwrap_or(Classification::Familiar);
            let connections = self
                .connections
                .iter()
                .filter(|connection| {
                    connection.process_key.as_deref() == Some(process.key.as_str())
                })
                .map(|connection| {
                    self.connection_view(connection, &group_key, group_class, &by_key)
                })
                .collect();
            return Some(ProcessDetail {
                process: self.process_view(process, &by_key),
                group,
                connections,
                alive: true,
                last_seen_text: None,
                note: "This process instance is present in the current snapshot. Its classification is \
                       stored separately from the executable group, so a one-off instance can be marked \
                       without changing every instance of the same image."
                    .to_string(),
            });
        }

        let stored = self.store.process_by_key(process_key).ok().flatten()?;
        let process = self.process_view_from_stored(&stored);
        let group_key = stored_group_key(&stored);
        let group = self
            .build_groups()
            .into_iter()
            .find(|value| value.key == group_key);
        Some(ProcessDetail {
            alive: false,
            last_seen_text: Some(iso_from_ms(stored.last_seen)),
            process,
            group,
            connections: Vec::new(),
            note: "This process is no longer in the live process table. The row is historical \
                   evidence: its recorded identity and last observation are real, but current CPU, \
                   memory and sockets are unavailable rather than zero. Socket rows are not re-created \
                   from history because they would not represent the present host state."
                .to_string(),
        })
    }

    pub fn destination_detail(&self, address: &str) -> Option<DestinationDetail> {
        let by_key: HashMap<String, &ProcessSample> = self
            .processes
            .iter()
            .map(|process| (process.key.clone(), process))
            .collect();
        let mut connections = Vec::new();
        let mut process_keys = HashSet::new();
        for connection in &self.connections {
            let Some(remote) = &connection.remote else {
                continue;
            };
            if remote.address != address {
                continue;
            }
            if let Some(key) = &connection.process_key {
                process_keys.insert(key.clone());
            }
            let group_key = self.group_key_for_connection(connection, &by_key);
            let group_class = self.group_class_for_key(&group_key);
            connections.push(self.connection_view(connection, &group_key, group_class, &by_key));
        }
        if connections.is_empty() {
            return None;
        }
        let processes = self
            .processes
            .iter()
            .filter(|process| process_keys.contains(&process.key))
            .map(|process| self.process_view(process, &by_key))
            .collect();
        let mark = self.baseline.snapshot.destinations.get(address);
        let auto = self.baseline.destination_class(address);
        let manual = self.manual_class("destination", address);
        let notifications = self
            .view
            .notifications
            .iter()
            .filter(|value| value.subject == address)
            .cloned()
            .collect();
        Some(DestinationDetail {
            address: address.to_string(),
            classification: manual.unwrap_or(auto),
            auto_classification: auto,
            manual: manual.is_some(),
            approved: mark.map(|value| value.approved).unwrap_or(false),
            origin: mark
                .map(|value| value.origin.clone())
                .unwrap_or_else(|| "unobserved".to_string()),
            first_seen: mark.map(|value| value.first_seen),
            first_seen_text: mark.map(|value| iso_from_ms(value.first_seen)),
            connections,
            processes,
            notifications,
        })
    }

    pub fn refresh_derived(&mut self) {
        self.notifications = self.store.notifications(120).unwrap_or_default();
        self.events = self.store.events(200).unwrap_or_default();
        self.build_view();
    }

    fn build_view(&mut self) {
        let groups = self.build_groups();
        let now = now_ms();
        let (process_rows, connection_rows, unacknowledged) =
            self.store.counts().unwrap_or((0, 0, 0));
        let self_metrics = self.self_metrics();
        let mut limitations = vec![
            "Connected UDP peers are not exposed by GetExtendedUdpTable; UDP rows are shown as bound endpoints.".to_string(),
            "LAN/internet labels come from address ranges (loopback, RFC1918, link-local, CGNAT, IPv6 ULA). A public range used on the local subnet is reported as internet.".to_string(),
            "Signatures are verified offline against the local certificate cache; online revocation is not checked.".to_string(),
            "SHA-256 and signature checks run only for executables that currently own sockets and only for files at or below 64 MB; other files report as unavailable.".to_string(),
            "Socket tables are sampled at the configured interval. Connections that open and close between ticks are not observed.".to_string(),
            "No packet capture, registry, file-system, identity, service or firewall telemetry exists in milestone 1; those regions are marked as planned.".to_string(),
            "Unavailable command lines or signatures are reported as unavailable, never as proof of malicious or unsigned activity.".to_string(),
        ];
        if !self.view.status.elevated {
            limitations.push(
                "Running without an elevated token: command lines and metadata of protected processes may be unavailable."
                    .to_string(),
            );
        }
        limitations.push(
            "Aggregated animation shows only the existence of observed connections; it is not per-packet traffic."
                .to_string(),
        );
        limitations.push(
            "Per-process operator classifications are stored separately from executable-group \
             classifications; classifying one instance does not classify the image or its siblings."
                .to_string(),
        );
        limitations.push(
            "A process that exits stays inspectable from local history, but its live CPU, memory and \
             socket state is shown as unavailable rather than reconstructed."
                .to_string(),
        );
        let pid_only = self
            .processes
            .iter()
            .filter(|process| process.identity_quality == "pid-only")
            .count();
        let elevated = crate::win::is_elevated();
        let status = StatusView {
            collector: if self.paused {
                "paused".to_string()
            } else if self.processes.is_empty() {
                "degraded".to_string()
            } else {
                "live".to_string()
            },
            elevated,
            errors: self.last_errors.clone(),
            duplicates: self.last_duplicates,
            last_tick_at: self.last_tick_ts,
            last_tick_text: iso_from_ms(self.last_tick_ts),
            started_at: self.started_at,
            started_at_text: iso_from_ms(self.started_at),
            refresh_ms: self.settings.refresh_ms,
            source: "Toolhelp32 + GetExtendedTcpTable/GetExtendedUdpTable + GetAdaptersInfo"
                .to_string(),
            database_path: self.db_path.clone(),
            limitations,
            pid_only_identities: pid_only,
            enrichment_pending: self.enrichment.pending(),
            enrichment_completed: self.enrichment.completed(),
            suppressed_notifications: self.suppressed_total,
        };
        let internet = groups.iter().map(|group| group.internet).sum();
        let lan = groups.iter().map(|group| group.lan).sum();
        let loopback = groups.iter().map(|group| group.loopback).sum();
        let listening = groups.iter().map(|group| group.listening).sum();
        let totals = TotalsView {
            processes: self.processes.len(),
            applications: groups.len(),
            connections: self.connections.len(),
            internet,
            lan,
            loopback,
            listening,
            unacknowledged: unacknowledged.max(0) as usize,
        };
        let interface_count = self.interfaces.len();
        let regions = vec![
            RegionView {
                key: "network".to_string(),
                name: "NETWORK".to_string(),
                status: "active".to_string(),
                count: self.connections.len(),
                headline: format!("{} sockets / {} executable groups with sockets", self.connections.len(), groups.iter().filter(|group| group.connection_count > 0).count()),
                detail: format!(
                    "{} internet · {} LAN · {} loopback · {} listening/bound",
                    totals.internet, totals.lan, totals.loopback, totals.listening
                ),
                accent: "cyan".to_string(),
            },
            RegionView {
                key: "processes".to_string(),
                name: "PROCESSES".to_string(),
                status: "active".to_string(),
                count: self.processes.len(),
                headline: format!("{} processes / {} image groups", self.processes.len(), groups.len()),
                detail: format!(
                    "{} with sockets · {} pid+creation identities",
                    groups.iter().filter(|group| group.connection_count > 0).count(),
                    self.processes.len().saturating_sub(pid_only)
                ),
                accent: "green".to_string(),
            },
            RegionView {
                key: "registry".to_string(),
                name: "REGISTRY".to_string(),
                status: "planned".to_string(),
                count: 0,
                headline: "Not collected".to_string(),
                detail: "Startup entries, persistence keys and modifications are planned for a later milestone.".to_string(),
                accent: "magenta".to_string(),
            },
            RegionView {
                key: "files".to_string(),
                name: "FILE SYSTEM".to_string(),
                status: "planned".to_string(),
                count: 0,
                headline: "Not collected".to_string(),
                detail: "Watched-location file events, hashes and signatures are planned for a later milestone.".to_string(),
                accent: "yellow".to_string(),
            },
            RegionView {
                key: "identity".to_string(),
                name: "IDENTITY".to_string(),
                status: "planned".to_string(),
                count: 0,
                headline: "Not collected".to_string(),
                detail: "Local accounts, administrators and authentication events are planned.".to_string(),
                accent: "orange".to_string(),
            },
            RegionView {
                key: "services".to_string(),
                name: "SERVICES".to_string(),
                status: "planned".to_string(),
                count: 0,
                headline: "Not collected".to_string(),
                detail: "Services, scheduled tasks and their executables are planned.".to_string(),
                accent: "red".to_string(),
            },
            RegionView {
                key: "perimeter".to_string(),
                name: "PERIMETER".to_string(),
                status: "planned".to_string(),
                count: interface_count,
                headline: format!("{} interfaces inventoried", interface_count),
                detail: "Firewall rules and security-control changes are planned; only adapter inventory is present.".to_string(),
                accent: "cyan".to_string(),
            },
            RegionView {
                key: "history".to_string(),
                name: "HISTORY".to_string(),
                status: "partial".to_string(),
                count: self.events.len(),
                headline: format!("{} timeline events · {} snapshots", self.events.len(), self.view.snapshots.len()),
                detail: "Observations, baseline events, notifications and inventory snapshots are stored locally in SQLite.".to_string(),
                accent: "magenta".to_string(),
            },
        ];

        let metrics = MetricsView {
            collection_duration_ms: self.last_collection_ms,
            tick_duration_ms: self.last_tick_ms,
            self_cpu_percent: self_metrics.0,
            sample_window_ms: self.last_window_ms,
            self_memory_bytes: self_metrics.1,
            self_process_count: self_metrics.2,
            db_bytes: self.store.disk_size(),
            process_rows,
            connection_rows,
            unacknowledged_notifications: unacknowledged,
            group_count: groups.len(),
            connection_count: self.connections.len(),
            active_connections: self
                .connections
                .iter()
                .filter(|value| value.activity == Activity::Active)
                .count(),
            listening_connections: self
                .connections
                .iter()
                .filter(|value| value.activity != Activity::Active)
                .count(),
        };
        let host = HostView {
            hostname: self
                .network
                .as_ref()
                .map(|value| value.hostname.clone())
                .unwrap_or_else(|| "—".to_string()),
            domain: self
                .network
                .as_ref()
                .map(|value| value.domain.clone())
                .unwrap_or_default(),
            platform: format!("{} / {} bit", std::env::consts::OS, usize::BITS),
            dns_servers: self
                .network
                .as_ref()
                .map(|value| value.dns_servers.clone())
                .unwrap_or_default(),
            interfaces: self.interfaces.clone(),
            network_available: !self.interfaces.is_empty(),
        };
        let snapshots: Vec<SnapshotSummaryView> = self
            .store
            .snapshots()
            .unwrap_or_default()
            .into_iter()
            .map(summary_view)
            .collect();
        let notifications: Vec<NotificationView> =
            self.notifications.iter().map(notification_view).collect();
        let events: Vec<EventView> = self
            .events
            .iter()
            .map(|event| EventView {
                id: event.id,
                ts: event.ts,
                time_text: iso_from_ms(event.ts),
                kind: event.kind.clone(),
                subject: event.subject.clone(),
                detail: event.detail.clone(),
                classification: event.classification.clone(),
            })
            .collect();
        self.view = ViewState {
            generated_at: now,
            generated_at_text: iso_from_ms(now),
            paused: self.paused,
            baseline_initialized: self.baseline.initialized,
            baseline_seeded_at: self.baseline.seeded_at,
            baseline_seeded_at_text: self.baseline.seeded_at.map(iso_from_ms),
            status,
            metrics,
            host,
            totals,
            regions,
            groups,
            processes: self.build_process_cards(),
            notifications,
            events,
            snapshots,
            settings: self.settings.clone(),
        };
    }

    fn build_groups(&self) -> Vec<GroupView> {
        struct Accum<'a> {
            name: String,
            exe: Option<String>,
            processes: Vec<&'a ProcessSample>,
            connection_count: usize,
            internet: usize,
            lan: usize,
            loopback: usize,
            listening: usize,
            new_destinations: usize,
            top_remotes: HashMap<String, usize>,
        }
        let mut accum: HashMap<String, Accum<'_>> = HashMap::new();
        for process in &self.processes {
            let key = process_group_key(process);
            let entry = accum.entry(key).or_insert_with(|| Accum {
                name: if process.exe.is_none() {
                    format!("{} (PID {})", process.name, process.pid)
                } else {
                    process.name.clone()
                },
                exe: process.exe.clone(),
                processes: Vec::new(),
                connection_count: 0,
                internet: 0,
                lan: 0,
                loopback: 0,
                listening: 0,
                new_destinations: 0,
                top_remotes: HashMap::new(),
            });
            entry.processes.push(process);
        }
        let by_key: HashMap<String, &ProcessSample> = self
            .processes
            .iter()
            .map(|process| (process.key.clone(), process))
            .collect();
        for connection in &self.connections {
            let key = self.group_key_for_connection(connection, &by_key);
            let entry = accum.entry(key).or_insert_with(|| Accum {
                name: if connection.pid == 0 {
                    "Unattributed endpoints".to_string()
                } else {
                    connection.process_name.clone()
                },
                exe: None,
                processes: Vec::new(),
                connection_count: 0,
                internet: 0,
                lan: 0,
                loopback: 0,
                listening: 0,
                new_destinations: 0,
                top_remotes: HashMap::new(),
            });
            entry.connection_count += 1;
            match connection.scope {
                Scope::Internet => entry.internet += 1,
                Scope::Lan => entry.lan += 1,
                Scope::Loopback => entry.loopback += 1,
                Scope::Unspecified => {}
            }
            if connection.activity != Activity::Active {
                entry.listening += 1;
            }
            if let Some(remote) = &connection.remote {
                *entry.top_remotes.entry(remote.address.clone()).or_insert(0) += 1;
                if matches!(connection.scope, Scope::Internet | Scope::Lan)
                    && self.baseline.destination_class(&remote.address) == Classification::New
                {
                    entry.new_destinations += 1;
                }
            }
        }

        let mut groups = Vec::with_capacity(accum.len());
        for (key, entry) in accum {
            let exe = entry.exe.clone();
            let auto = match &exe {
                Some(path) => self.baseline.executable_class(&path.to_lowercase()),
                None if key == UNATTRIBUTED => Classification::Familiar,
                // A process whose image path could not be read cannot be matched
                // to the executable baseline. Treat it as new instead of quietly
                // calling it familiar; kernel and idle pseudo-processes stay calm.
                None => {
                    let pid = key
                        .strip_prefix("pid:")
                        .and_then(|value| value.parse::<u32>().ok());
                    if matches!(pid, Some(0) | Some(4)) {
                        Classification::Familiar
                    } else {
                        Classification::New
                    }
                }
            };
            let manual = self.manual_class("executable", &key);
            let classification = manual.unwrap_or(auto);
            let fact = exe.as_ref().and_then(|path| self.enrichment.lookup(path));
            let mut top: Vec<(String, usize)> = entry.top_remotes.into_iter().collect();
            top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let top_remotes = top
                .into_iter()
                .take(3)
                .map(|(address, count)| format!("{} ×{}", address, count))
                .collect();
            let baseline_mark = exe
                .as_ref()
                .and_then(|path| self.baseline.snapshot.executables.get(path));
            let first_seen = baseline_mark
                .map(|mark| mark.first_seen)
                .unwrap_or(self.started_at);
            let users: Vec<String> = {
                let mut set = HashSet::new();
                for process in &entry.processes {
                    if let Some(user) = &process.user {
                        set.insert(user.clone());
                    }
                }
                set.into_iter().collect()
            };
            let mut pids: Vec<u32> = entry.processes.iter().map(|process| process.pid).collect();
            pids.sort_unstable();
            pids.dedup();
            let elevated = {
                let values: Vec<bool> = entry
                    .processes
                    .iter()
                    .filter_map(|process| process.elevated)
                    .collect();
                if values.iter().any(|value| *value) {
                    Some(true)
                } else if !values.is_empty() {
                    Some(false)
                } else {
                    None
                }
            };
            let first_process = entry.processes.first();
            groups.push(GroupView {
                key,
                name: entry.name,
                exe: exe.clone(),
                process_count: entry.processes.len(),
                connection_count: entry.connection_count,
                internet: entry.internet,
                lan: entry.lan,
                loopback: entry.loopback,
                listening: entry.listening,
                new_destinations: entry.new_destinations,
                classification,
                auto_classification: auto,
                manual: manual.is_some(),
                approved: baseline_mark.map(|mark| mark.approved).unwrap_or(false),
                signature: fact.and_then(|value| value.signature.clone()),
                sha256: fact.and_then(|value| value.sha256.clone()),
                signature_error: fact.and_then(|value| value.error.clone()),
                enrichment_pending: exe
                    .as_ref()
                    .map(|path| self.enrichment.pending_for(path))
                    .unwrap_or(false),
                pids,
                users,
                first_seen,
                first_seen_text: iso_from_ms(first_seen),
                cpu_percent: entry
                    .processes
                    .iter()
                    .map(|process| process.cpu_percent)
                    .sum(),
                working_set: entry
                    .processes
                    .iter()
                    .map(|process| process.working_set)
                    .sum(),
                elevated,
                cmdline: if entry.processes.len() == 1 {
                    first_process.and_then(|process| process.cmdline.clone())
                } else {
                    None
                },
                top_remotes,
            });
        }
        groups.sort_by(|a, b| {
            b.connection_count
                .cmp(&a.connection_count)
                .then(b.process_count.cmp(&a.process_count))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        groups
    }

    fn connections_in_group(
        &self,
        group_key: &str,
        by_key: &HashMap<String, &ProcessSample>,
        group_class: Classification,
    ) -> Vec<ConnectionView> {
        let mut out = Vec::new();
        for connection in &self.connections {
            if self.group_key_for_connection(connection, by_key) == group_key {
                out.push(self.connection_view(connection, group_key, group_class, by_key));
            }
        }
        out.sort_by(|a, b| {
            b.first_seen
                .cmp(&a.first_seen)
                .then(a.local.cmp(&b.local))
                .then(a.remote.cmp(&b.remote))
        });
        out
    }

    fn connection_view(
        &self,
        connection: &ConnectionSample,
        group_key: &str,
        group_class: Classification,
        by_key: &HashMap<String, &ProcessSample>,
    ) -> ConnectionView {
        let destination_class = connection
            .remote
            .as_ref()
            .map(|remote| self.baseline.destination_class(&remote.address))
            .unwrap_or(Classification::Familiar);
        let classification = group_class.max(destination_class);
        let first_seen = self
            .store
            .first_seen_map()
            .get(&connection.key)
            .copied()
            .unwrap_or_else(now_ms);
        let destination_first_seen = connection
            .remote
            .as_ref()
            .and_then(|remote| self.baseline.snapshot.destinations.get(&remote.address))
            .map(|mark| mark.first_seen);
        let attribution = match (&connection.process_key, connection.pid) {
            (Some(key), _) => by_key
                .get(key)
                .map(|process| process.identity_quality.clone())
                .unwrap_or_else(|| "unresolved process key".to_string()),
            (None, 0) => "kernel / no owning process".to_string(),
            (None, _) => "pid only (process not in snapshot)".to_string(),
        };
        ConnectionView {
            key: connection.key.clone(),
            protocol: connection.protocol.label().to_string(),
            state: connection.state.clone(),
            local: connection.local.display(),
            remote: connection.remote.as_ref().map(|value| value.display()),
            local_address: connection.local.address.clone(),
            local_port: connection.local.port,
            remote_address: connection
                .remote
                .as_ref()
                .map(|value| value.address.clone()),
            remote_port: connection.remote.as_ref().map(|value| value.port),
            scope: connection.scope.as_str().to_string(),
            activity: connection.activity.as_str().to_string(),
            pid: connection.pid,
            owner: connection.process_name.clone(),
            process_key: connection.process_key.clone(),
            group_key: group_key.to_string(),
            classification,
            destination_new: destination_class == Classification::New,
            destination_first_seen,
            destination_first_seen_text: destination_first_seen.map(iso_from_ms),
            first_seen,
            first_seen_text: iso_from_ms(first_seen),
            attribution,
        }
    }

    fn build_process_cards(&self) -> Vec<ProcessCardView> {
        let mut cards: Vec<ProcessCardView> = self
            .processes
            .iter()
            .map(|process| self.process_card(process))
            .collect();
        let current: HashSet<String> = self
            .processes
            .iter()
            .map(|process| process.key.clone())
            .collect();
        // Keep exited instances reachable for a bounded window. The row itself
        // stays in SQLite beyond this; the window only limits how many cards the
        // current view ships to the renderer.
        let since = now_ms() - 86_400_000;
        if let Ok(recent) = self.store.recent_processes(&current, since, 60) {
            for stored in recent {
                cards.push(self.process_card_from_stored(&stored));
            }
        }
        cards.sort_by(|a, b| {
            b.alive
                .cmp(&a.alive)
                .then(b.connection_count.cmp(&a.connection_count))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then(a.pid.cmp(&b.pid))
        });
        cards
    }

    fn process_card(&self, process: &ProcessSample) -> ProcessCardView {
        let fact = process
            .exe
            .as_ref()
            .and_then(|path| self.enrichment.lookup(path));
        let (auto, manual) = self.process_class(process.exe.as_deref(), process.pid, &process.key);
        ProcessCardView {
            key: process.key.clone(),
            pid: process.pid,
            name: process.name.clone(),
            group_key: process_group_key(process),
            group_name: Some(process.name.clone()),
            exe: process.exe.clone(),
            user: process.user.clone(),
            elevated: process.elevated,
            connection_count: self
                .connections
                .iter()
                .filter(|connection| {
                    connection.process_key.as_deref() == Some(process.key.as_str())
                })
                .count(),
            cpu_percent: process.cpu_percent,
            working_set: process.working_set,
            classification: manual.unwrap_or(auto),
            auto_classification: auto,
            manual: manual.is_some(),
            signature: fact.and_then(|value| value.signature.clone()),
            signature_error: fact.and_then(|value| value.error.clone()),
            enrichment_pending: process
                .exe
                .as_ref()
                .map(|path| self.enrichment.pending_for(path))
                .unwrap_or(false),
            identity_quality: process.identity_quality.clone(),
            alive: true,
            last_seen_text: None,
        }
    }

    fn process_card_from_stored(&self, stored: &StoredProcess) -> ProcessCardView {
        let fact = stored
            .exe
            .as_ref()
            .and_then(|path| self.enrichment.lookup(path));
        let (auto, manual) = self.process_class(stored.exe.as_deref(), stored.pid, &stored.key);
        ProcessCardView {
            key: stored.key.clone(),
            pid: stored.pid,
            name: stored.name.clone(),
            group_key: stored_group_key(stored),
            group_name: Some(stored.name.clone()),
            exe: stored.exe.clone(),
            user: stored.user.clone(),
            elevated: stored.elevated,
            connection_count: 0,
            cpu_percent: 0.0,
            working_set: 0,
            classification: manual.unwrap_or(auto),
            auto_classification: auto,
            manual: manual.is_some(),
            signature: fact.and_then(|value| value.signature.clone()),
            signature_error: fact.and_then(|value| value.error.clone()),
            enrichment_pending: false,
            identity_quality: stored.identity_quality.clone(),
            alive: false,
            last_seen_text: Some(iso_from_ms(stored.last_seen)),
        }
    }

    fn process_class(
        &self,
        exe: Option<&str>,
        pid: u32,
        key: &str,
    ) -> (Classification, Option<Classification>) {
        let auto = match exe {
            Some(path) => self.baseline.executable_class(&path.to_lowercase()),
            None if pid == 0 || pid == 4 => Classification::Familiar,
            None => Classification::New,
        };
        (auto, self.manual_class("process", key))
    }

    fn process_view_from_stored(&self, stored: &StoredProcess) -> ProcessView {
        let fact = stored
            .exe
            .as_ref()
            .and_then(|path| self.enrichment.lookup(path));
        let (auto, manual) = self.process_class(stored.exe.as_deref(), stored.pid, &stored.key);
        ProcessView {
            key: stored.key.clone(),
            pid: stored.pid,
            parent_pid: stored.parent_pid,
            parent_name: None,
            parent_exe: None,
            parent_alive: false,
            name: stored.name.clone(),
            exe: stored.exe.clone(),
            cmdline: stored.cmdline.clone(),
            user: stored.user.clone(),
            created: stored.created.clone(),
            elevated: stored.elevated,
            cpu_percent: 0.0,
            working_set: 0,
            connection_count: 0,
            signature: fact.and_then(|value| value.signature.clone()),
            sha256: fact.and_then(|value| value.sha256.clone()),
            signature_error: fact.and_then(|value| value.error.clone()),
            enrichment_pending: false,
            identity_quality: stored.identity_quality.clone(),
            group_key: stored_group_key(stored),
            group_name: Some(stored.name.clone()),
            classification: manual.unwrap_or(auto),
            auto_classification: auto,
            manual: manual.is_some(),
            alive: false,
            last_seen_text: Some(iso_from_ms(stored.last_seen)),
        }
    }

    fn process_view(
        &self,
        process: &ProcessSample,
        by_key: &HashMap<String, &ProcessSample>,
    ) -> ProcessView {
        let parent = self
            .processes
            .iter()
            .find(|candidate| candidate.pid == process.parent_pid && candidate.pid != process.pid);
        let fact = process
            .exe
            .as_ref()
            .and_then(|path| self.enrichment.lookup(path));
        let connection_count = self
            .connections
            .iter()
            .filter(|connection| connection.process_key.as_deref() == Some(process.key.as_str()))
            .count();
        let (auto, manual) = self.process_class(process.exe.as_deref(), process.pid, &process.key);
        let _ = by_key;
        ProcessView {
            key: process.key.clone(),
            pid: process.pid,
            parent_pid: process.parent_pid,
            parent_name: parent.map(|value| value.name.clone()),
            parent_exe: parent.and_then(|value| value.exe.clone()),
            parent_alive: parent.is_some(),
            name: process.name.clone(),
            exe: process.exe.clone(),
            cmdline: process.cmdline.clone(),
            user: process.user.clone(),
            created: process.created.clone(),
            elevated: process.elevated,
            cpu_percent: process.cpu_percent,
            working_set: process.working_set,
            connection_count,
            signature: fact.and_then(|value| value.signature.clone()),
            sha256: fact.and_then(|value| value.sha256.clone()),
            signature_error: fact.and_then(|value| value.error.clone()),
            enrichment_pending: process
                .exe
                .as_ref()
                .map(|path| self.enrichment.pending_for(path))
                .unwrap_or(false),
            identity_quality: process.identity_quality.clone(),
            group_key: process_group_key(process),
            group_name: Some(process.name.clone()),
            classification: manual.unwrap_or(auto),
            auto_classification: auto,
            manual: manual.is_some(),
            alive: true,
            last_seen_text: None,
        }
    }

    fn group_class_for_key(&self, group_key: &str) -> Classification {
        if let Some(value) = self.manual_class("executable", group_key) {
            return value;
        }
        if group_key == UNATTRIBUTED {
            return Classification::Familiar;
        }
        if let Some(pid) = group_key.strip_prefix("pid:") {
            return if pid == "0" || pid == "4" {
                Classification::Familiar
            } else {
                Classification::New
            };
        }
        self.baseline.executable_class(group_key)
    }

    fn manual_class(&self, kind: &str, key: &str) -> Option<Classification> {
        self.classifications
            .get(&(kind.to_string(), normalize_key(kind, key)))
            .and_then(|row| Classification::from_key(&row.class))
    }

    fn group_key_for_connection(
        &self,
        connection: &ConnectionSample,
        by_key: &HashMap<String, &ProcessSample>,
    ) -> String {
        if let Some(key) = &connection.process_key {
            if let Some(process) = by_key.get(key) {
                return process_group_key(process);
            }
        }
        if connection.pid == 0 || connection.process_key.is_none() {
            UNATTRIBUTED.to_string()
        } else {
            format!("pid:{}", connection.pid)
        }
    }

    fn self_metrics(&self) -> (f32, u64, usize) {
        let root = std::process::id();
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut memory: HashMap<u32, u64> = HashMap::new();
        let mut cpu: HashMap<u32, f32> = HashMap::new();
        for process in &self.processes {
            children
                .entry(process.parent_pid)
                .or_default()
                .push(process.pid);
            memory.insert(process.pid, process.working_set);
            cpu.insert(process.pid, process.cpu_percent);
        }
        let mut queue = VecDeque::new();
        queue.push_back(root);
        let mut seen = HashSet::new();
        let mut total_memory = 0u64;
        let mut total_cpu = 0f32;
        let mut count = 0usize;
        while let Some(pid) = queue.pop_front() {
            if !seen.insert(pid) {
                continue;
            }
            count += 1;
            total_memory += memory.get(&pid).copied().unwrap_or(0);
            total_cpu += cpu.get(&pid).copied().unwrap_or(0.0);
            if let Some(list) = children.get(&pid) {
                for child in list {
                    queue.push_back(*child);
                }
            }
        }
        (total_cpu, total_memory, count)
    }

    fn snapshot_items(&self) -> Vec<SnapshotItem> {
        let mut items = Vec::new();
        let mut exes: HashSet<String> = HashSet::new();
        for process in &self.processes {
            let Some(exe) = &process.exe else { continue };
            if !exes.insert(exe.to_lowercase()) {
                continue;
            }
            let fact = self.enrichment.lookup(exe);
            let detail = format!(
                "signature={}; sha256={}",
                fact.and_then(|value| value.signature.clone())
                    .unwrap_or_else(|| "unavailable".to_string()),
                fact.and_then(|value| value.sha256.clone())
                    .map(|value| value.chars().take(16).collect::<String>())
                    .unwrap_or_else(|| "unavailable".to_string())
            );
            items.push(SnapshotItem {
                kind: "executable".to_string(),
                key: exe.to_lowercase(),
                label: exe.clone(),
                detail,
            });
        }
        let mut destinations: HashMap<String, usize> = HashMap::new();
        let mut listeners: HashMap<String, (String, usize)> = HashMap::new();
        for connection in &self.connections {
            if let Some(remote) = &connection.remote {
                *destinations.entry(remote.address.clone()).or_insert(0) += 1;
            }
            if connection.activity != Activity::Active {
                let key = format!(
                    "{}|{}|{}",
                    connection.protocol.as_str(),
                    connection.local.address,
                    connection.local.port
                );
                let entry = listeners
                    .entry(key)
                    .or_insert_with(|| (connection.local.display(), 0));
                entry.1 += 1;
            }
        }
        for (address, count) in destinations {
            items.push(SnapshotItem {
                kind: "destination".to_string(),
                key: address.clone(),
                label: address,
                detail: format!("{} current connection(s)", count),
            });
        }
        for (key, (label, count)) in listeners {
            items.push(SnapshotItem {
                kind: "listener".to_string(),
                key,
                label,
                detail: format!("{} socket row(s)", count),
            });
        }
        items.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.label.cmp(&b.label)));
        items
    }
}

fn process_group_key(process: &ProcessSample) -> String {
    match &process.exe {
        Some(exe) => exe.to_lowercase(),
        None => format!("pid:{}", process.pid),
    }
}

fn stored_group_key(process: &StoredProcess) -> String {
    match &process.exe {
        Some(exe) => exe.to_lowercase(),
        None => format!("pid:{}", process.pid),
    }
}

fn normalize_key(kind: &str, key: &str) -> String {
    match kind {
        "executable" => key.to_lowercase(),
        "listener" => key.to_string(),
        "process" => key.to_string(),
        _ => key.to_string(),
    }
}

fn item_view(item: &SnapshotItem) -> SnapshotItemView {
    SnapshotItemView {
        kind: item.kind.clone(),
        key: item.key.clone(),
        label: item.label.clone(),
        detail: item.detail.clone(),
    }
}

fn summary_view(summary: SnapshotSummary) -> SnapshotSummaryView {
    SnapshotSummaryView {
        id: summary.id,
        name: summary.name,
        ts: summary.ts,
        time_text: iso_from_ms(summary.ts),
        item_count: summary.item_count,
    }
}

fn notification_view(value: &StoredNotification) -> NotificationView {
    NotificationView {
        id: value.id,
        ts: value.ts,
        time_text: iso_from_ms(value.ts),
        rule: value.rule.clone(),
        classification: Classification::from_key(&value.classification)
            .unwrap_or(Classification::New),
        title: value.title.clone(),
        subject: value.subject.clone(),
        detail: value.detail.clone(),
        evidence: value.evidence.clone(),
        acknowledged: value.acknowledged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    #[test]
    fn engine_builds_a_view_from_the_live_system() {
        let store = Store::open_in_memory().expect("store");
        let mut engine = Engine::new(store).expect("engine");
        let view = engine.view();
        assert!(!view.status.last_tick_text.is_empty());
        assert!(view.totals.processes > 0);
        assert!(view.groups.iter().any(|group| group.process_count > 0));
        assert!(engine.refresh_ms() >= 500);
        engine.set_paused(true);
        assert!(engine.view().paused);
        engine.set_paused(false);
    }

    #[test]
    fn snapshot_and_compare_are_consistent() {
        let store = Store::open_in_memory().expect("store");
        let mut engine = Engine::new(store).expect("engine");
        let id = engine.create_snapshot("test").expect("snapshot");
        let compare = engine.compare_snapshot(id).expect("compare");
        assert!(compare.added.is_empty());
        assert!(compare.removed.is_empty());
        assert!(compare.unchanged > 0);
    }

    #[test]
    fn classification_is_persisted_in_engine_view() {
        let store = Store::open_in_memory().expect("store");
        let mut engine = Engine::new(store).expect("engine");
        let group = engine
            .view()
            .groups
            .iter()
            .find(|group| group.process_count > 0)
            .cloned();
        if let Some(group) = group {
            engine
                .classify("executable", &group.key, "suspicious")
                .expect("classify");
            let updated = engine
                .view()
                .groups
                .iter()
                .find(|value| value.key == group.key)
                .cloned()
                .expect("group");
            assert_eq!(updated.classification, Classification::Suspicious);
        }
    }

    #[test]
    fn every_current_process_has_a_card_including_zero_socket_instances() {
        let store = Store::open_in_memory().expect("store");
        let engine = Engine::new(store).expect("engine");
        let view = engine.view();
        let alive = view.processes.iter().filter(|card| card.alive).count();
        assert_eq!(alive, view.totals.processes);
        assert!(
            view.processes
                .iter()
                .any(|card| card.alive && card.connection_count == 0),
            "zero-socket processes must still be reachable as cards"
        );
        assert!(view.processes.iter().all(|card| !card.key.is_empty()));
    }

    #[test]
    fn process_classification_is_isolated_from_the_executable_group() {
        let store = Store::open_in_memory().expect("store");
        let mut engine = Engine::new(store).expect("engine");
        let card = engine
            .view()
            .processes
            .iter()
            .find(|card| card.alive)
            .cloned()
            .expect("a live process");
        engine
            .classify("process", &card.key, "suspicious")
            .expect("classify process");
        let view = engine.view();
        let updated = view
            .processes
            .iter()
            .find(|value| value.key == card.key)
            .cloned()
            .expect("process card");
        assert!(updated.manual);
        assert_eq!(updated.classification, Classification::Suspicious);
        let group = view
            .groups
            .iter()
            .find(|value| value.key == card.group_key)
            .cloned();
        if let Some(group) = group {
            assert!(
                !group.manual,
                "a process classification must not mark the group manual"
            );
            assert_ne!(group.classification, Classification::Suspicious);
        }
        engine
            .clear_classification("process", &card.key)
            .expect("clear");
        let cleared = engine
            .view()
            .processes
            .iter()
            .find(|value| value.key == card.key)
            .cloned()
            .expect("process card");
        assert!(!cleared.manual);
        assert_eq!(cleared.classification, cleared.auto_classification);
    }

    #[test]
    fn current_process_detail_matches_its_card_and_group() {
        let store = Store::open_in_memory().expect("store");
        let engine = Engine::new(store).expect("engine");
        let view = engine.view();
        let card = view
            .processes
            .iter()
            .find(|card| card.alive && card.connection_count > 0)
            .cloned()
            .expect("a live process with sockets");
        let detail = engine.process_detail(&card.key).expect("process detail");
        assert!(detail.alive);
        assert_eq!(detail.process.pid, card.pid);
        assert_eq!(detail.process.group_key, card.group_key);
        assert_eq!(detail.process.classification, card.classification);
        assert_eq!(detail.connections.len(), card.connection_count);
        assert!(detail
            .connections
            .iter()
            .all(|connection| { connection.process_key.as_deref() == Some(card.key.as_str()) }));
    }

    #[test]
    fn pid_only_groups_are_new_unless_they_are_kernel_pseudo_processes() {
        let store = Store::open_in_memory().expect("store");
        let engine = Engine::new(store).expect("engine");
        assert_eq!(engine.group_class_for_key("pid:4321"), Classification::New);
        assert_eq!(
            engine.group_class_for_key("pid:0"),
            Classification::Familiar
        );
        assert_eq!(
            engine.group_class_for_key("pid:4"),
            Classification::Familiar
        );
        assert_eq!(
            engine.group_class_for_key("__unattributed__"),
            Classification::Familiar
        );
    }

    #[test]
    fn process_auto_classification_follows_the_image_baseline() {
        let store = Store::open_in_memory().expect("store");
        let engine = Engine::new(store).expect("engine");
        let view = engine.view();
        for card in view.processes.iter().filter(|card| card.alive) {
            assert!(!card.manual);
            assert_eq!(card.classification, card.auto_classification);
            if card.exe.is_some() {
                let expected = view
                    .groups
                    .iter()
                    .find(|group| group.key == card.group_key)
                    .map(|group| group.auto_classification);
                if let Some(expected) = expected {
                    assert_eq!(card.auto_classification, expected);
                }
            } else if card.pid != 0 && card.pid != 4 {
                assert_eq!(card.auto_classification, Classification::New);
            }
        }
    }

    #[test]
    fn exited_process_is_still_inspectable_from_history() {
        let store = Store::open_in_memory().expect("store");
        let mut engine = Engine::new(store).expect("engine");
        engine
            .store
            .upsert_processes(&[ProcessSample {
                key: "999:deadbeef".to_string(),
                pid: 999,
                parent_pid: 4,
                name: "exited.exe".to_string(),
                exe: Some(r"C:\exited.exe".to_string()),
                cmdline: Some("exited.exe --once".to_string()),
                user: Some("DEMO\\user".to_string()),
                created: Some("2026-01-01T00:00:00Z".to_string()),
                elevated: Some(false),
                cpu_percent: 0.0,
                cpu_ticks: 0,
                working_set: 0,
                identity_quality: "pid+creation-time".to_string(),
            }])
            .expect("insert history");
        let detail = engine
            .process_detail("999:deadbeef")
            .expect("historical process detail");
        assert!(!detail.alive);
        assert!(detail.last_seen_text.is_some());
        assert_eq!(detail.process.name, "exited.exe");
        assert_eq!(detail.process.group_key, r"c:\exited.exe");
    }
}
