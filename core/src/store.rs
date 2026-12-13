//! SQLite persistence.
//!
//! One connection, owned by the collector thread. UI commands reach it through
//! the engine mutex, so there is no cross-thread SQLite access and no busy
//! waiting. WAL mode keeps writes cheap; all per-tick writes are batched into
//! explicit transactions.

use crate::enrich::FileFact;
use crate::model::{
    now_ms, Activity, Classification, ConnectionSample, Endpoint, ProcessSample, Protocol, Scope,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS processes (
  key TEXT PRIMARY KEY,
  pid INTEGER NOT NULL,
  parent_pid INTEGER NOT NULL,
  name TEXT NOT NULL,
  exe TEXT,
  cmdline TEXT,
  user TEXT,
  created TEXT,
  elevated INTEGER,
  identity_quality TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_processes_pid ON processes(pid);
CREATE INDEX IF NOT EXISTS idx_processes_exe ON processes(exe);
CREATE INDEX IF NOT EXISTS idx_processes_last_seen ON processes(last_seen);

CREATE TABLE IF NOT EXISTS connections (
  key TEXT PRIMARY KEY,
  protocol TEXT NOT NULL,
  state TEXT NOT NULL,
  local_addr TEXT NOT NULL,
  local_port INTEGER NOT NULL,
  remote_addr TEXT,
  remote_port INTEGER,
  scope TEXT NOT NULL,
  activity TEXT NOT NULL,
  pid INTEGER NOT NULL,
  process_key TEXT,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  seen_count INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS idx_connections_process ON connections(process_key);
CREATE INDEX IF NOT EXISTS idx_connections_remote ON connections(remote_addr);
CREATE INDEX IF NOT EXISTS idx_connections_last ON connections(last_seen);

CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  ts INTEGER NOT NULL,
  kind TEXT NOT NULL,
  subject TEXT NOT NULL,
  detail TEXT NOT NULL,
  classification TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_ts ON events(ts);

CREATE TABLE IF NOT EXISTS notifications (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  ts INTEGER NOT NULL,
  rule TEXT NOT NULL,
  classification TEXT NOT NULL,
  title TEXT NOT NULL,
  subject TEXT NOT NULL,
  detail TEXT NOT NULL,
  evidence TEXT NOT NULL,
  acknowledged INTEGER NOT NULL DEFAULT 0,
  dedupe_key TEXT NOT NULL UNIQUE
);
CREATE INDEX IF NOT EXISTS idx_notifications_ts ON notifications(ts);

CREATE TABLE IF NOT EXISTS classifications (
  entity_kind TEXT NOT NULL,
  entity_key TEXT NOT NULL,
  class TEXT NOT NULL,
  note TEXT,
  updated INTEGER NOT NULL,
  PRIMARY KEY (entity_kind, entity_key)
);

CREATE TABLE IF NOT EXISTS baseline_executables (
  path TEXT PRIMARY KEY,
  sha256 TEXT,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  origin TEXT NOT NULL,
  approved INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS baseline_destinations (
  addr TEXT PRIMARY KEY,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  origin TEXT NOT NULL,
  approved INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS baseline_listeners (
  protocol TEXT NOT NULL,
  local_addr TEXT NOT NULL,
  port INTEGER NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  origin TEXT NOT NULL,
  approved INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (protocol, local_addr, port)
);

CREATE TABLE IF NOT EXISTS baseline_ancestry (
  parent TEXT NOT NULL,
  child TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  origin TEXT NOT NULL,
  approved INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (parent, child)
);

CREATE TABLE IF NOT EXISTS file_facts (
  path TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  sha256 TEXT,
  signature TEXT,
  error TEXT,
  checked_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS snapshots (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  ts INTEGER NOT NULL,
  note TEXT
);

CREATE TABLE IF NOT EXISTS snapshot_items (
  snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE,
  entity_kind TEXT NOT NULL,
  entity_key TEXT NOT NULL,
  label TEXT NOT NULL,
  detail TEXT NOT NULL,
  PRIMARY KEY (snapshot_id, entity_kind, entity_key)
);

CREATE TABLE IF NOT EXISTS known_interfaces (
  mac TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  first_seen INTEGER NOT NULL,
  last_seen INTEGER NOT NULL
);
"#;

pub struct StoredConnection {
    pub key: String,
    pub protocol: Protocol,
    pub state: String,
    pub local: Endpoint,
    pub remote: Option<Endpoint>,
    pub scope: Scope,
    pub activity: Activity,
    pub pid: u32,
    pub process_key: Option<String>,
    pub first_seen: i64,
    pub last_seen: i64,
}

/// A process row from the local history table. Rows are never deleted by the
/// collector, so a terminated process remains inspectable after it disappears
/// from the live process table.
#[derive(Clone, Debug)]
pub struct StoredProcess {
    pub key: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub exe: Option<String>,
    pub cmdline: Option<String>,
    pub user: Option<String>,
    pub created: Option<String>,
    pub elevated: Option<bool>,
    pub identity_quality: String,
    pub first_seen: i64,
    pub last_seen: i64,
}

#[derive(Clone, Debug)]
pub struct NewNotification {
    pub rule: String,
    pub classification: Classification,
    pub title: String,
    pub subject: String,
    pub detail: String,
    pub evidence: String,
    pub dedupe_key: String,
}

#[derive(Clone, Debug)]
pub struct StoredNotification {
    pub id: i64,
    pub ts: i64,
    pub rule: String,
    pub classification: String,
    pub title: String,
    pub subject: String,
    pub detail: String,
    pub evidence: String,
    pub acknowledged: bool,
}

#[derive(Clone, Debug)]
pub struct EventRecord {
    pub id: i64,
    pub ts: i64,
    pub kind: String,
    pub subject: String,
    pub detail: String,
    pub classification: String,
}

#[derive(Clone, Debug)]
pub struct ClassificationRow {
    pub class: String,
    pub note: Option<String>,
    pub updated: i64,
}

#[derive(Clone, Debug)]
pub struct BaselineEntry {
    pub approved: bool,
    pub origin: String,
    pub first_seen: i64,
    pub last_seen: i64,
}

#[derive(Clone, Debug)]
pub struct BaselineMark {
    pub approved: bool,
    pub origin: String,
    pub first_seen: i64,
}

impl BaselineMark {
    pub fn known(&self) -> bool {
        self.origin == "seed" || self.approved
    }
}

#[derive(Clone, Debug, Default)]
pub struct BaselineSnapshot {
    /// executable path -> mark
    pub executables: HashMap<String, BaselineMark>,
    /// remote address -> mark
    pub destinations: HashMap<String, BaselineMark>,
    /// protocol|local|port -> mark
    pub listeners: HashMap<String, BaselineMark>,
    /// parent|child -> mark
    pub ancestry: HashMap<String, BaselineMark>,
}

#[derive(Clone, Debug)]
pub struct SnapshotSummary {
    pub id: i64,
    pub name: String,
    pub ts: i64,
    pub item_count: i64,
}

#[derive(Clone, Debug)]
pub struct SnapshotItem {
    pub kind: String,
    pub key: String,
    pub label: String,
    pub detail: String,
}

pub struct Store {
    conn: Connection,
    path: PathBuf,
    first_seen: HashMap<String, i64>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Cannot create data directory: {}", error))?;
        }
        let conn =
            Connection::open(path).map_err(|error| format!("Cannot open database: {}", error))?;
        Self::finish(conn, path.to_path_buf())
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|error| error.to_string())?;
        Self::finish(conn, PathBuf::from(":memory:"))
    }

    fn finish(conn: Connection, path: PathBuf) -> Result<Self, String> {
        conn.busy_timeout(std::time::Duration::from_millis(2000))
            .map_err(|error| error.to_string())?;
        conn.execute_batch(SCHEMA)
            .map_err(|error| format!("Cannot initialize database schema: {}", error))?;
        let mut store = Self {
            conn,
            path,
            first_seen: HashMap::new(),
        };
        store.first_seen = store.load_first_seen()?;
        Ok(store)
    }

    fn load_first_seen(&self) -> Result<HashMap<String, i64>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT key, first_seen FROM connections")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|error| error.to_string())?;
        let mut out = HashMap::new();
        for row in rows {
            let (key, first) = row.map_err(|error| error.to_string())?;
            out.insert(key, first);
        }
        Ok(out)
    }

    pub fn path_display(&self) -> String {
        self.path.to_string_lossy().to_string()
    }

    pub fn file_size(&self) -> u64 {
        std::fs::metadata(&self.path)
            .map(|meta| meta.len())
            .unwrap_or(0)
    }

    /// Database bytes including the write-ahead log and shared-memory file.
    pub fn disk_size(&self) -> u64 {
        let mut total = self.file_size();
        for suffix in ["-wal", "-shm"] {
            let mut path = self.path.clone().into_os_string();
            path.push(suffix);
            total += std::fs::metadata(PathBuf::from(path))
                .map(|meta| meta.len())
                .unwrap_or(0);
        }
        total
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn baseline_initialized(&self) -> bool {
        self.get_meta("baseline_initialized")
            .ok()
            .flatten()
            .map(|value| value == "1")
            .unwrap_or(false)
    }

    pub fn mark_baseline_initialized(&self) -> Result<(), String> {
        self.set_meta("baseline_initialized", "1")?;
        self.set_meta("baseline_initialized_at", &now_ms().to_string())
    }

    pub fn load_baseline(&self) -> Result<BaselineSnapshot, String> {
        let mut snapshot = BaselineSnapshot::default();
        let mut statement = self
            .conn
            .prepare("SELECT path, approved, origin, first_seen FROM baseline_executables")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    BaselineMark {
                        approved: row.get::<_, i64>(1)? != 0,
                        origin: row.get(2)?,
                        first_seen: row.get(3)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (key, mark) = row.map_err(|error| error.to_string())?;
            snapshot.executables.insert(key, mark);
        }
        let mut statement = self
            .conn
            .prepare("SELECT addr, approved, origin, first_seen FROM baseline_destinations")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    BaselineMark {
                        approved: row.get::<_, i64>(1)? != 0,
                        origin: row.get(2)?,
                        first_seen: row.get(3)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (key, mark) = row.map_err(|error| error.to_string())?;
            snapshot.destinations.insert(key, mark);
        }
        let mut statement = self
            .conn
            .prepare(
                "SELECT protocol, local_addr, port, approved, origin, first_seen FROM baseline_listeners",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    format!(
                        "{}|{}|{}",
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?
                    ),
                    BaselineMark {
                        approved: row.get::<_, i64>(3)? != 0,
                        origin: row.get(4)?,
                        first_seen: row.get(5)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (key, mark) = row.map_err(|error| error.to_string())?;
            snapshot.listeners.insert(key, mark);
        }
        let mut statement = self
            .conn
            .prepare("SELECT parent, child, approved, origin, first_seen FROM baseline_ancestry")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    format!("{}|{}", row.get::<_, String>(0)?, row.get::<_, String>(1)?),
                    BaselineMark {
                        approved: row.get::<_, i64>(2)? != 0,
                        origin: row.get(3)?,
                        first_seen: row.get(4)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?;
        for row in rows {
            let (key, mark) = row.map_err(|error| error.to_string())?;
            snapshot.ancestry.insert(key, mark);
        }
        Ok(snapshot)
    }

    pub fn baseline_entry(&self, kind: &str, key: &str) -> Result<Option<BaselineEntry>, String> {
        let (table, column) = match kind {
            "executable" => ("baseline_executables", "path"),
            "destination" => ("baseline_destinations", "addr"),
            _ => return Ok(None),
        };
        let sql = format!(
            "SELECT approved, origin, first_seen, last_seen FROM {} WHERE {} = ?1",
            table, column
        );
        self.conn
            .query_row(&sql, [key], |row| {
                Ok(BaselineEntry {
                    approved: row.get::<_, i64>(0)? != 0,
                    origin: row.get::<_, String>(1)?,
                    first_seen: row.get(2)?,
                    last_seen: row.get(3)?,
                })
            })
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn approve_baseline(&self, kind: &str, key: &str) -> Result<(), String> {
        match kind {
            "executable" => {
                self.conn
                    .execute(
                        "UPDATE baseline_executables SET approved = 1 WHERE path = ?1",
                        [key],
                    )
                    .map_err(|error| error.to_string())?;
            }
            "destination" => {
                self.conn
                    .execute(
                        "UPDATE baseline_destinations SET approved = 1 WHERE addr = ?1",
                        [key],
                    )
                    .map_err(|error| error.to_string())?;
            }
            "listener" => {
                let parts: Vec<&str> = key.split('|').collect();
                if parts.len() == 3 {
                    self.conn
                        .execute(
                            "UPDATE baseline_listeners SET approved = 1
                             WHERE protocol = ?1 AND local_addr = ?2 AND port = ?3",
                            params![parts[0], parts[1], parts[2].parse::<i64>().unwrap_or(0)],
                        )
                        .map_err(|error| error.to_string())?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Inserts a baseline row or refreshes last_seen. Returns true if the row is new.
    pub fn record_executable(
        &self,
        path: &str,
        sha256: Option<&str>,
        origin: &str,
    ) -> Result<bool, String> {
        let ts = now_ms();
        let inserted = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO baseline_executables(path, sha256, first_seen, last_seen, origin, approved)
                 VALUES(?1, ?2, ?3, ?3, ?4, 0)",
                params![path, sha256, ts, origin],
            )
            .map_err(|error| error.to_string())?;
        if inserted == 0 {
            self.conn
                .execute(
                    "UPDATE baseline_executables SET last_seen = ?1,
                     sha256 = COALESCE(?2, sha256) WHERE path = ?3",
                    params![ts, sha256, path],
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(inserted == 1)
    }

    pub fn record_destination(&self, addr: &str, origin: &str) -> Result<bool, String> {
        let ts = now_ms();
        let inserted = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO baseline_destinations(addr, first_seen, last_seen, origin, approved)
                 VALUES(?1, ?2, ?2, ?3, 0)",
                params![addr, ts, origin],
            )
            .map_err(|error| error.to_string())?;
        if inserted == 0 {
            self.conn
                .execute(
                    "UPDATE baseline_destinations SET last_seen = ?1 WHERE addr = ?2",
                    params![ts, addr],
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(inserted == 1)
    }

    pub fn record_listener(
        &self,
        protocol: &str,
        local_addr: &str,
        port: u16,
        origin: &str,
    ) -> Result<bool, String> {
        let ts = now_ms();
        let inserted = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO baseline_listeners(protocol, local_addr, port, first_seen, last_seen, origin, approved)
                 VALUES(?1, ?2, ?3, ?4, ?4, ?5, 0)",
                params![protocol, local_addr, port as i64, ts, origin],
            )
            .map_err(|error| error.to_string())?;
        if inserted == 0 {
            self.conn
                .execute(
                    "UPDATE baseline_listeners SET last_seen = ?1
                     WHERE protocol = ?2 AND local_addr = ?3 AND port = ?4",
                    params![ts, protocol, local_addr, port as i64],
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(inserted == 1)
    }

    pub fn record_ancestry(&self, parent: &str, child: &str, origin: &str) -> Result<bool, String> {
        let ts = now_ms();
        let inserted = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO baseline_ancestry(parent, child, first_seen, last_seen, origin, approved)
                 VALUES(?1, ?2, ?3, ?3, ?4, 0)",
                params![parent, child, ts, origin],
            )
            .map_err(|error| error.to_string())?;
        if inserted == 0 {
            self.conn
                .execute(
                    "UPDATE baseline_ancestry SET last_seen = ?1 WHERE parent = ?2 AND child = ?3",
                    params![ts, parent, child],
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(inserted == 1)
    }

    pub fn upsert_processes(&mut self, processes: &[ProcessSample]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(|error| error.to_string())?;
        {
            let mut statement = tx
                .prepare(
                    "INSERT INTO processes(key, pid, parent_pid, name, exe, cmdline, user, created, elevated, identity_quality, first_seen, last_seen)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)
                     ON CONFLICT(key) DO UPDATE SET
                       last_seen = excluded.last_seen,
                       name = excluded.name,
                       exe = COALESCE(excluded.exe, processes.exe),
                       cmdline = COALESCE(excluded.cmdline, processes.cmdline),
                       user = COALESCE(excluded.user, processes.user),
                       elevated = COALESCE(excluded.elevated, processes.elevated)",
                )
                .map_err(|error| error.to_string())?;
            let ts = now_ms();
            for process in processes {
                statement
                    .execute(params![
                        process.key,
                        process.pid as i64,
                        process.parent_pid as i64,
                        process.name,
                        process.exe,
                        process.cmdline,
                        process.user,
                        process.created,
                        process.elevated.map(|value| value as i64),
                        process.identity_quality,
                        ts
                    ])
                    .map_err(|error| error.to_string())?;
            }
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn process_by_key(&self, key: &str) -> Result<Option<StoredProcess>, String> {
        self.conn
            .query_row(
                "SELECT key, pid, parent_pid, name, exe, cmdline, user, created, elevated,
                        identity_quality, first_seen, last_seen
                 FROM processes WHERE key = ?1",
                [key],
                stored_process_from_row,
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    /// Recently observed process rows that are not part of the current snapshot.
    /// This is how a terminated process stays reachable from the UI without
    /// pretending it is still running.
    pub fn recent_processes(
        &self,
        current: &HashSet<String>,
        since: i64,
        limit: usize,
    ) -> Result<Vec<StoredProcess>, String> {
        let fetch = (limit.saturating_mul(2)).saturating_add(current.len());
        let mut statement = self
            .conn
            .prepare(
                "SELECT key, pid, parent_pid, name, exe, cmdline, user, created, elevated,
                        identity_quality, first_seen, last_seen
                 FROM processes WHERE last_seen >= ?1 ORDER BY last_seen DESC LIMIT ?2",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params![since, fetch as i64], stored_process_from_row)
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let process = row.map_err(|error| error.to_string())?;
            if current.contains(&process.key) {
                continue;
            }
            out.push(process);
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    pub fn upsert_connections(&mut self, connections: &[StoredConnection]) -> Result<(), String> {
        let tx = self.conn.transaction().map_err(|error| error.to_string())?;
        {
            let mut statement = tx
                .prepare(
                    "INSERT INTO connections(key, protocol, state, local_addr, local_port, remote_addr, remote_port, scope, activity, pid, process_key, first_seen, last_seen, seen_count)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 1)
                     ON CONFLICT(key) DO UPDATE SET
                       last_seen = excluded.last_seen,
                       state = excluded.state,
                       seen_count = connections.seen_count + 1",
                )
                .map_err(|error| error.to_string())?;
            for row in connections {
                statement
                    .execute(params![
                        row.key,
                        row.protocol.as_str(),
                        row.state,
                        row.local.address,
                        row.local.port as i64,
                        row.remote.as_ref().map(|endpoint| endpoint.address.clone()),
                        row.remote.as_ref().map(|endpoint| endpoint.port as i64),
                        row.scope.as_str(),
                        row.activity.as_str(),
                        row.pid as i64,
                        row.process_key,
                        row.first_seen,
                        row.last_seen
                    ])
                    .map_err(|error| error.to_string())?;
                self.first_seen
                    .entry(row.key.clone())
                    .or_insert(row.first_seen);
            }
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn first_seen_map(&self) -> &HashMap<String, i64> {
        &self.first_seen
    }

    pub fn save_file_facts(&mut self, facts: &[FileFact]) -> Result<(), String> {
        if facts.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction().map_err(|error| error.to_string())?;
        {
            let mut statement = tx
                .prepare(
                    "INSERT INTO file_facts(path, size, mtime, sha256, signature, error, checked_at)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(path) DO UPDATE SET
                       size = excluded.size, mtime = excluded.mtime, sha256 = excluded.sha256,
                       signature = excluded.signature, error = excluded.error, checked_at = excluded.checked_at",
                )
                .map_err(|error| error.to_string())?;
            for fact in facts {
                statement
                    .execute(params![
                        fact.path,
                        fact.size as i64,
                        fact.mtime,
                        fact.sha256,
                        fact.signature,
                        fact.error,
                        fact.checked_at
                    ])
                    .map_err(|error| error.to_string())?;
            }
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn load_file_facts(&self) -> Result<Vec<FileFact>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT path, size, mtime, sha256, signature, error, checked_at FROM file_facts",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(FileFact {
                    path: row.get(0)?,
                    size: row.get::<_, i64>(1)? as u64,
                    mtime: row.get(2)?,
                    sha256: row.get(3)?,
                    signature: row.get(4)?,
                    error: row.get(5)?,
                    checked_at: row.get(6)?,
                })
            })
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|error| error.to_string())?);
        }
        Ok(out)
    }

    pub fn insert_notification(&mut self, notification: &NewNotification) -> Result<bool, String> {
        let ts = now_ms();
        let inserted = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO notifications(ts, rule, classification, title, subject, detail, evidence, acknowledged, dedupe_key)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
                params![
                    ts,
                    notification.rule,
                    notification.classification.as_str(),
                    notification.title,
                    notification.subject,
                    notification.detail,
                    notification.evidence,
                    notification.dedupe_key
                ],
            )
            .map_err(|error| error.to_string())?;
        if inserted == 1 {
            self.insert_event_now(
                ts,
                "notification",
                &notification.subject,
                &notification.title,
                notification.classification.as_str(),
            )?;
        }
        Ok(inserted == 1)
    }

    pub fn insert_event(
        &mut self,
        kind: &str,
        subject: &str,
        detail: &str,
        classification: Classification,
    ) -> Result<(), String> {
        self.insert_event_now(now_ms(), kind, subject, detail, classification.as_str())
    }

    fn insert_event_now(
        &mut self,
        ts: i64,
        kind: &str,
        subject: &str,
        detail: &str,
        classification: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO events(ts, kind, subject, detail, classification) VALUES(?1, ?2, ?3, ?4, ?5)",
                params![ts, kind, subject, detail, classification],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn notifications(&self, limit: usize) -> Result<Vec<StoredNotification>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT id, ts, rule, classification, title, subject, detail, evidence, acknowledged
                 FROM notifications ORDER BY ts DESC, id DESC LIMIT ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([limit as i64], |row| {
                Ok(StoredNotification {
                    id: row.get(0)?,
                    ts: row.get(1)?,
                    rule: row.get(2)?,
                    classification: row.get(3)?,
                    title: row.get(4)?,
                    subject: row.get(5)?,
                    detail: row.get(6)?,
                    evidence: row.get(7)?,
                    acknowledged: row.get::<_, i64>(8)? != 0,
                })
            })
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|error| error.to_string())?);
        }
        Ok(out)
    }

    pub fn acknowledge_all(&mut self) -> Result<usize, String> {
        self.conn
            .execute(
                "UPDATE notifications SET acknowledged = 1 WHERE acknowledged = 0",
                [],
            )
            .map_err(|error| error.to_string())
    }

    pub fn events(&self, limit: usize) -> Result<Vec<EventRecord>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT id, ts, kind, subject, detail, classification
                 FROM events ORDER BY ts DESC, id DESC LIMIT ?1",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([limit as i64], |row| {
                Ok(EventRecord {
                    id: row.get(0)?,
                    ts: row.get(1)?,
                    kind: row.get(2)?,
                    subject: row.get(3)?,
                    detail: row.get(4)?,
                    classification: row.get(5)?,
                })
            })
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|error| error.to_string())?);
        }
        Ok(out)
    }

    pub fn set_classification(
        &mut self,
        kind: &str,
        key: &str,
        class: Classification,
        note: Option<&str>,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO classifications(entity_kind, entity_key, class, note, updated)
                 VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(entity_kind, entity_key) DO UPDATE SET
                   class = excluded.class, note = excluded.note, updated = excluded.updated",
                params![kind, key, class.as_str(), note, now_ms()],
            )
            .map_err(|error| error.to_string())?;
        self.insert_event_now(
            now_ms(),
            "classification",
            key,
            &format!("Operator classified {} as {}", kind, class.as_str()),
            class.as_str(),
        )
    }

    pub fn clear_classification(&mut self, kind: &str, key: &str) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM classifications WHERE entity_kind = ?1 AND entity_key = ?2",
                params![kind, key],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn classifications(&self) -> Result<HashMap<(String, String), ClassificationRow>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT entity_kind, entity_key, class, note, updated FROM classifications")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    (row.get::<_, String>(0)?, row.get::<_, String>(1)?),
                    ClassificationRow {
                        class: row.get(2)?,
                        note: row.get(3)?,
                        updated: row.get(4)?,
                    },
                ))
            })
            .map_err(|error| error.to_string())?;
        let mut out = HashMap::new();
        for row in rows {
            let (key, value) = row.map_err(|error| error.to_string())?;
            out.insert(key, value);
        }
        Ok(out)
    }

    pub fn create_snapshot(
        &mut self,
        name: &str,
        note: Option<&str>,
        items: &[SnapshotItem],
    ) -> Result<i64, String> {
        let tx = self.conn.transaction().map_err(|error| error.to_string())?;
        tx.execute(
            "INSERT INTO snapshots(name, ts, note) VALUES(?1, ?2, ?3)",
            params![name, now_ms(), note],
        )
        .map_err(|error| error.to_string())?;
        let id = tx.last_insert_rowid();
        {
            let mut statement = tx
                .prepare(
                    "INSERT OR IGNORE INTO snapshot_items(snapshot_id, entity_kind, entity_key, label, detail)
                     VALUES(?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(|error| error.to_string())?;
            for item in items {
                statement
                    .execute(params![id, item.kind, item.key, item.label, item.detail])
                    .map_err(|error| error.to_string())?;
            }
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(id)
    }

    pub fn snapshots(&self) -> Result<Vec<SnapshotSummary>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT s.id, s.name, s.ts, COUNT(i.entity_key)
                 FROM snapshots s LEFT JOIN snapshot_items i ON i.snapshot_id = s.id
                 GROUP BY s.id ORDER BY s.ts DESC",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(SnapshotSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    ts: row.get(2)?,
                    item_count: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|error| error.to_string())?);
        }
        Ok(out)
    }

    pub fn snapshot_items(&self, id: i64) -> Result<Vec<SnapshotItem>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT entity_kind, entity_key, label, detail FROM snapshot_items
                 WHERE snapshot_id = ?1 ORDER BY entity_kind, label",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([id], |row| {
                Ok(SnapshotItem {
                    kind: row.get(0)?,
                    key: row.get(1)?,
                    label: row.get(2)?,
                    detail: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|error| error.to_string())?);
        }
        Ok(out)
    }

    pub fn record_interface(&mut self, mac: &str, name: &str) -> Result<(), String> {
        if mac.is_empty() {
            return Ok(());
        }
        let ts = now_ms();
        self.conn
            .execute(
                "INSERT INTO known_interfaces(mac, name, first_seen, last_seen) VALUES(?1, ?2, ?3, ?3)
                 ON CONFLICT(mac) DO UPDATE SET name = excluded.name, last_seen = excluded.last_seen",
                params![mac, name, ts],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn prune(
        &mut self,
        connection_cutoff: i64,
        event_cutoff: i64,
        max_connections: usize,
    ) -> Result<usize, String> {
        let mut removed = self
            .conn
            .execute(
                "DELETE FROM connections WHERE last_seen < ?1",
                [connection_cutoff],
            )
            .map_err(|error| error.to_string())?;
        removed += self
            .conn
            .execute("DELETE FROM events WHERE ts < ?1", [event_cutoff])
            .map_err(|error| error.to_string())?;
        removed += self
            .conn
            .execute(
                "DELETE FROM notifications WHERE acknowledged = 1 AND ts < ?1",
                [event_cutoff],
            )
            .map_err(|error| error.to_string())?;
        removed += self
            .conn
            .execute(
                "DELETE FROM connections WHERE key NOT IN (
                   SELECT key FROM connections ORDER BY last_seen DESC LIMIT ?1
                 )",
                [max_connections as i64],
            )
            .map_err(|error| error.to_string())?;
        Ok(removed)
    }

    pub fn counts(&self) -> Result<(i64, i64, i64), String> {
        let processes = self
            .conn
            .query_row("SELECT COUNT(*) FROM processes", [], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        let connections = self
            .conn
            .query_row("SELECT COUNT(*) FROM connections", [], |row| row.get(0))
            .map_err(|error| error.to_string())?;
        let notifications = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM notifications WHERE acknowledged = 0",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        Ok((processes, connections, notifications))
    }
}

fn stored_process_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredProcess> {
    Ok(StoredProcess {
        key: row.get(0)?,
        pid: row.get::<_, i64>(1)? as u32,
        parent_pid: row.get::<_, i64>(2)? as u32,
        name: row.get(3)?,
        exe: row.get(4)?,
        cmdline: row.get(5)?,
        user: row.get(6)?,
        created: row.get(7)?,
        elevated: row.get::<_, Option<i64>>(8)?.map(|value| value != 0),
        identity_quality: row.get(9)?,
        first_seen: row.get(10)?,
        last_seen: row.get(11)?,
    })
}

impl From<&ConnectionSample> for StoredConnection {
    fn from(sample: &ConnectionSample) -> Self {
        Self {
            key: sample.key.clone(),
            protocol: sample.protocol,
            state: sample.state.clone(),
            local: sample.local.clone(),
            remote: sample.remote.clone(),
            scope: sample.scope,
            activity: sample.activity,
            pid: sample.pid,
            process_key: sample.process_key.clone(),
            first_seen: now_ms(),
            last_seen: now_ms(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_process() -> ProcessSample {
        ProcessSample {
            key: "100:abc".to_string(),
            pid: 100,
            parent_pid: 4,
            name: "demo.exe".to_string(),
            exe: Some(r"C:\demo.exe".to_string()),
            cmdline: None,
            user: Some("DEMO\\user".to_string()),
            created: Some("2026-01-01T00:00:00Z".to_string()),
            elevated: Some(false),
            cpu_percent: 0.0,
            cpu_ticks: 0,
            working_set: 1024,
            identity_quality: "pid+creation-time".to_string(),
        }
    }

    fn sample_connection() -> StoredConnection {
        let local = Endpoint::new("10.0.0.5", 50000);
        let remote = Endpoint::new("8.8.8.8", 443);
        StoredConnection {
            key: "conn-1".to_string(),
            protocol: Protocol::Tcp,
            state: "ESTABLISHED".to_string(),
            local,
            remote: Some(remote),
            scope: crate::net::classify_scope(
                None,
                &Endpoint::new("10.0.0.5", 50000),
                Activity::Active,
            ),
            activity: Activity::Active,
            pid: 100,
            process_key: Some("100:abc".to_string()),
            first_seen: now_ms(),
            last_seen: now_ms(),
        }
    }

    #[test]
    fn roundtrip_process_and_connection() {
        let mut store = Store::open_in_memory().unwrap();
        store.upsert_processes(&[sample_process()]).unwrap();
        store.upsert_connections(&[sample_connection()]).unwrap();
        let (processes, connections, _) = store.counts().unwrap();
        assert_eq!(processes, 1);
        assert_eq!(connections, 1);
        assert!(store.first_seen_map().contains_key("conn-1"));
    }

    #[test]
    fn terminated_processes_remain_queryable() {
        let mut store = Store::open_in_memory().unwrap();
        store.upsert_processes(&[sample_process()]).unwrap();
        let stored = store
            .process_by_key("100:abc")
            .unwrap()
            .expect("stored process");
        assert_eq!(stored.exe.as_deref(), Some(r"C:\demo.exe"));
        assert_eq!(stored.elevated, Some(false));
        let current = HashSet::new();
        let recent = store.recent_processes(&current, 0, 10).unwrap();
        assert_eq!(recent.len(), 1);
        let mut current = HashSet::new();
        current.insert("100:abc".to_string());
        assert!(store.recent_processes(&current, 0, 10).unwrap().is_empty());
    }

    #[test]
    fn baseline_notification_is_deduplicated() {
        let mut store = Store::open_in_memory().unwrap();
        let notification = NewNotification {
            rule: "new_executable".to_string(),
            classification: Classification::New,
            title: "New executable".to_string(),
            subject: r"C:\demo.exe".to_string(),
            detail: "observed".to_string(),
            evidence: "{}".to_string(),
            dedupe_key: "new-exec:c:\\demo.exe".to_string(),
        };
        assert!(store.insert_notification(&notification).unwrap());
        assert!(!store.insert_notification(&notification).unwrap());
        assert_eq!(store.notifications(10).unwrap().len(), 1);
    }

    #[test]
    fn snapshot_roundtrip() {
        let mut store = Store::open_in_memory().unwrap();
        let items = vec![SnapshotItem {
            kind: "executable".to_string(),
            key: r"C:\demo.exe".to_string(),
            label: "demo.exe".to_string(),
            detail: "unsigned".to_string(),
        }];
        let id = store.create_snapshot("before", None, &items).unwrap();
        let snapshots = store.snapshots().unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].item_count, 1);
        assert_eq!(store.snapshot_items(id).unwrap().len(), 1);
    }

    #[test]
    fn classification_roundtrip() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .set_classification(
                "executable",
                r"C:\demo.exe",
                Classification::Suspicious,
                Some("test"),
            )
            .unwrap();
        let rows = store.classifications().unwrap();
        assert!(rows.contains_key(&("executable".to_string(), r"C:\demo.exe".to_string())));
        store
            .clear_classification("executable", r"C:\demo.exe")
            .unwrap();
        assert!(store.classifications().unwrap().is_empty());
    }
}
