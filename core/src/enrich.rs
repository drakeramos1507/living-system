//! Slow per-file facts (SHA-256 and Authenticode status) computed on a single
//! background worker so collection ticks are never blocked by disk I/O or
//! signature verification.
//!
//! Facts are cached by path, size and modification time. The cache is persisted
//! by the storage layer and restored on start-up.

use crate::model::now_ms;
use crate::win;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

const MAX_ANALYSIS_BYTES: u64 = 64 * 1024 * 1024;
/// A slow, low-priority worker keeps first-run hashing from competing with the
/// collector or the UI. Facts are cached, so this cost is paid once per file.
const JOB_SPACING_MS: u64 = 250;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileFact {
    pub path: String,
    pub size: u64,
    pub mtime: i64,
    pub sha256: Option<String>,
    pub signature: Option<String>,
    pub error: Option<String>,
    pub checked_at: i64,
}

struct Job {
    path: PathBuf,
    size: u64,
    mtime: i64,
}

enum Message {
    Done(FileFact),
}

pub struct Enrichment {
    jobs: Sender<Job>,
    results: Receiver<Message>,
    cache: HashMap<String, FileFact>,
    pending: HashSet<String>,
    completed: u64,
}

impl Enrichment {
    pub fn new(cached: Vec<FileFact>) -> Self {
        let (jobs, job_rx) = channel::<Job>();
        let (result_tx, results) = channel::<Message>();
        std::thread::Builder::new()
            .name("file-enrichment".to_string())
            .spawn(move || worker(job_rx, result_tx))
            .expect("spawn enrichment worker");
        let mut map = HashMap::new();
        for fact in cached {
            map.insert(key(&fact.path), fact);
        }
        Self {
            jobs,
            results,
            cache: map,
            pending: HashSet::new(),
            completed: 0,
        }
    }

    pub fn lookup(&self, path: &str) -> Option<&FileFact> {
        self.cache.get(&key(path))
    }

    /// Ask for facts when the path is unknown or the file changed on disk.
    pub fn request(&mut self, path: &str) {
        let cache_key = key(path);
        if self.pending.contains(&cache_key) {
            return;
        }
        let metadata = std::fs::metadata(path);
        let (size, mtime) = match &metadata {
            Ok(meta) => (
                meta.len(),
                meta.modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|value| value.as_secs() as i64)
                    .unwrap_or(0),
            ),
            Err(_) => (0, 0),
        };
        if let Some(existing) = self.cache.get(&cache_key) {
            if existing.size == size && existing.mtime == mtime && existing.error.is_none() {
                return;
            }
        }
        let job = Job {
            path: PathBuf::from(path),
            size,
            mtime,
        };
        if self.jobs.send(job).is_ok() {
            self.pending.insert(cache_key);
        }
    }

    /// Drain completed facts. Returns facts that were updated so they can be
    /// written to the database.
    pub fn poll(&mut self) -> Vec<FileFact> {
        let mut updated = Vec::new();
        loop {
            match self.results.try_recv() {
                Ok(Message::Done(fact)) => {
                    self.pending.remove(&key(&fact.path));
                    self.completed = self.completed.saturating_add(1);
                    self.cache.insert(key(&fact.path), fact.clone());
                    updated.push(fact);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        updated
    }

    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    pub fn pending_for(&self, path: &str) -> bool {
        self.pending.contains(&key(path))
    }

    pub fn completed(&self) -> u64 {
        self.completed
    }
}

fn key(path: &str) -> String {
    path.to_lowercase()
}

fn worker(jobs: Receiver<Job>, results: Sender<Message>) {
    win::set_current_thread_low_priority();
    while let Ok(job) = jobs.recv() {
        let fact = inspect(&job);
        if results.send(Message::Done(fact)).is_err() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(JOB_SPACING_MS));
    }
}

fn inspect(job: &Job) -> FileFact {
    let mut fact = FileFact {
        path: job.path.to_string_lossy().to_string(),
        size: job.size,
        mtime: job.mtime,
        sha256: None,
        signature: None,
        error: None,
        checked_at: now_ms(),
    };
    if !job.path.exists() {
        fact.error = Some("Executable path is no longer present".to_string());
        return fact;
    }
    if job.size > MAX_ANALYSIS_BYTES {
        fact.error = Some(format!(
            "Skipped: file is larger than {} MB",
            MAX_ANALYSIS_BYTES / (1024 * 1024)
        ));
        return fact;
    }
    match hash_file(&job.path) {
        Ok(value) => fact.sha256 = Some(value),
        Err(error) => fact.error = Some(error),
    }
    fact.signature = Some(win::verify_signature(&job.path));
    fact
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| format!("Cannot open file: {}", error))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Cannot read metadata: {}", error))?;
    if metadata.len() > MAX_ANALYSIS_BYTES {
        return Err(format!(
            "Skipped hashing: file is larger than {} MB",
            MAX_ANALYSIS_BYTES / (1024 * 1024)
        ));
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut chunks = 0usize;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("Read failed: {}", error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        chunks += 1;
        if chunks.is_multiple_of(16) {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_a_real_file() {
        let path = std::env::current_exe().expect("current exe");
        let hash = hash_file(&path).expect("hash");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|value| value.is_ascii_hexdigit()));
    }

    #[test]
    fn enrichment_worker_reports_a_fact() {
        let mut enrichment = Enrichment::new(Vec::new());
        let path = std::env::current_exe().expect("current exe");
        enrichment.request(&path.to_string_lossy());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut facts = Vec::new();
        while std::time::Instant::now() < deadline {
            facts.extend(enrichment.poll());
            if !facts.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(facts.len(), 1);
        assert!(facts[0].sha256.is_some());
        assert!(facts[0].signature.is_some());
    }
}
