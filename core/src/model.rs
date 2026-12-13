//! Shared domain types. Everything the collector produces is normalized into
//! these structures before it is stored or rendered.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Endpoint {
    pub address: String,
    pub port: u16,
}

impl Endpoint {
    pub fn new(address: impl Into<String>, port: u16) -> Self {
        Self {
            address: address.into(),
            port,
        }
    }

    pub fn display(&self) -> String {
        if self.address.contains(':') {
            format!("[{}]:{}", self.address, self.port)
        } else {
            format!("{}:{}", self.address, self.port)
        }
    }

    pub fn is_unspecified(&self) -> bool {
        self.address == "0.0.0.0" || self.address == "::" || self.address == "::0"
    }

    pub fn is_loopback(&self) -> bool {
        self.address.starts_with("127.") || self.address == "::1"
    }

    pub fn is_ipv6(&self) -> bool {
        self.address.contains(':')
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Tcp,
    Udp,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::Tcp => "tcp",
            Protocol::Udp => "udp",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Protocol::Tcp => "TCP",
            Protocol::Udp => "UDP",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Loopback,
    Lan,
    Internet,
    Unspecified,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Loopback => "loopback",
            Scope::Lan => "lan",
            Scope::Internet => "internet",
            Scope::Unspecified => "unspecified",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    /// Established / connected / in a TCP handshake.
    Active,
    /// TCP state LISTEN.
    Listening,
    /// UDP socket bound to a local port. Remote peer is not exposed by the API.
    Bound,
}

impl Activity {
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Active => "active",
            Activity::Listening => "listening",
            Activity::Bound => "bound",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Classification {
    Familiar,
    New,
    Anomalous,
    Suspicious,
    Verified,
}

impl Classification {
    pub fn as_str(self) -> &'static str {
        match self {
            Classification::Familiar => "familiar",
            Classification::New => "new",
            Classification::Anomalous => "anomalous",
            Classification::Suspicious => "suspicious",
            Classification::Verified => "verified",
        }
    }

    pub fn from_key(value: &str) -> Option<Self> {
        match value {
            "familiar" | "green" => Some(Classification::Familiar),
            "new" | "cyan" => Some(Classification::New),
            "anomalous" | "yellow" => Some(Classification::Anomalous),
            "suspicious" | "orange" => Some(Classification::Suspicious),
            "verified" | "red" => Some(Classification::Verified),
            _ => None,
        }
    }

    pub fn severity(self) -> u8 {
        match self {
            Classification::Familiar => 0,
            Classification::New => 1,
            Classification::Anomalous => 2,
            Classification::Suspicious => 3,
            Classification::Verified => 4,
        }
    }

    pub fn max(self, other: Classification) -> Classification {
        if other.severity() > self.severity() {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProcessSample {
    pub key: String,
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub exe: Option<String>,
    pub cmdline: Option<String>,
    pub user: Option<String>,
    pub created: Option<String>,
    pub elevated: Option<bool>,
    /// CPU usage percentage of one logical core, measured across collector ticks.
    pub cpu_percent: f32,
    /// Cumulative kernel+user CPU time in 100ns units. Used to compute deltas.
    pub cpu_ticks: u64,
    pub working_set: u64,
    /// "pid+creation-time" when the kernel reported a creation time, otherwise "pid-only".
    pub identity_quality: String,
}

#[derive(Clone, Debug)]
pub struct ConnectionSample {
    pub key: String,
    pub protocol: Protocol,
    pub state: String,
    pub local: Endpoint,
    pub remote: Option<Endpoint>,
    pub pid: u32,
    pub process_key: Option<String>,
    pub process_name: String,
    pub scope: Scope,
    pub activity: Activity,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceInfo {
    pub name: String,
    pub description: String,
    pub mac: String,
    pub ipv4: Vec<String>,
    pub gateways: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkConfig {
    pub hostname: String,
    pub domain: String,
    pub dns_servers: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Collection {
    pub processes: Vec<ProcessSample>,
    pub connections: Vec<ConnectionSample>,
    pub interfaces: Vec<InterfaceInfo>,
    pub network: Option<NetworkConfig>,
    pub errors: Vec<String>,
    pub duration_ms: u64,
    /// Rows that were discarded because two table entries produced the same key.
    pub duplicates: usize,
}

const ISO_SECONDS: &[time::format_description::FormatItem<'static>] =
    time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");

pub fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

fn format_utc(value: time::OffsetDateTime) -> Option<String> {
    value.format(ISO_SECONDS).ok()
}

pub fn iso_from_ms(ms: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .ok()
        .and_then(format_utc)
        .unwrap_or_else(|| "—".to_string())
}

pub fn iso_from_unix_seconds(secs: i64) -> Option<String> {
    time::OffsetDateTime::from_unix_timestamp(secs)
        .ok()
        .and_then(format_utc)
}

/// Stable, collision-resistant key for records assembled during a snapshot.
pub fn stable_key(parts: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update([0u8]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(20);
    for byte in &digest[..10] {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_display_brackets_ipv6() {
        assert_eq!(Endpoint::new("::1", 443).display(), "[::1]:443");
        assert_eq!(Endpoint::new("10.0.0.5", 80).display(), "10.0.0.5:80");
    }

    #[test]
    fn classification_severity_is_monotonic() {
        assert!(Classification::Verified.max(Classification::New).severity() == 4);
        assert!(
            Classification::Familiar
                .max(Classification::Anomalous)
                .severity()
                == 2
        );
    }

    #[test]
    fn stable_key_is_stable_and_distinct() {
        assert_eq!(stable_key(&["a", "b"]), stable_key(&["a", "b"]));
        assert_ne!(stable_key(&["a", "b"]), stable_key(&["a", "c"]));
    }

    #[test]
    fn utc_timestamps_are_iso_8601() {
        assert_eq!(iso_from_ms(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_ms(-1), "1969-12-31T23:59:59Z");
        assert_eq!(
            iso_from_unix_seconds(1_767_225_600).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        assert_eq!(iso_from_unix_seconds(i64::MAX), None);
    }
}
