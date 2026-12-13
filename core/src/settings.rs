//! Operator-adjustable runtime settings, persisted as JSON in the meta table.

use crate::store::Store;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub notifications_enabled: bool,
    pub rule_new_executable: bool,
    pub rule_new_destination: bool,
    pub rule_new_listener: bool,
    pub rule_new_ancestry: bool,
    pub rule_unsigned_network: bool,
    /// Burst limiter: maximum notifications of one rule inside 60 seconds.
    pub notification_max_per_minute: u32,
    pub connection_retention_hours: u32,
    pub event_retention_days: u32,
    pub max_connection_rows: u32,
    pub refresh_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            notifications_enabled: true,
            rule_new_executable: true,
            rule_new_destination: true,
            rule_new_listener: true,
            rule_new_ancestry: false,
            rule_unsigned_network: true,
            notification_max_per_minute: 40,
            connection_retention_hours: 168,
            event_retention_days: 30,
            max_connection_rows: 200_000,
            refresh_ms: 1500,
        }
    }
}

impl Settings {
    pub fn load(store: &Store) -> Self {
        let raw = store.get_meta("settings").ok().flatten();
        match raw {
            Some(value) => serde_json::from_str(&value).unwrap_or_default(),
            None => Self::default(),
        }
    }

    pub fn save(&self, store: &Store) -> Result<(), String> {
        let value = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        store.set_meta("settings", &value)
    }

    pub fn sanitized(mut self) -> Self {
        self.refresh_ms = self.refresh_ms.clamp(500, 30_000);
        self.notification_max_per_minute = self.notification_max_per_minute.clamp(0, 1000);
        self.connection_retention_hours = self.connection_retention_hours.clamp(1, 24 * 365);
        self.event_retention_days = self.event_retention_days.clamp(1, 3650);
        self.max_connection_rows = self.max_connection_rows.clamp(1_000, 5_000_000);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sanitize_bounds() {
        let settings = Settings {
            refresh_ms: 10,
            max_connection_rows: 0,
            ..Settings::default()
        };
        let settings = settings.sanitized();
        assert_eq!(settings.refresh_ms, 500);
        assert_eq!(settings.max_connection_rows, 1_000);
    }

    #[test]
    fn settings_roundtrip_through_store() {
        let store = Store::open_in_memory().unwrap();
        let settings = Settings {
            rule_new_listener: false,
            ..Settings::default()
        };
        settings.save(&store).unwrap();
        let loaded = Settings::load(&store);
        assert!(!loaded.rule_new_listener);
    }
}
