//! Typed log-notify configuration values.

use serde::{Deserialize, Serialize};

/// Typed log-notify `log-notify.toml` view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogNotifyValues {
    pub general: Option<General>,
    #[serde(rename = "source")]
    pub sources: Vec<Source>,
}

/// Global log-notify settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub line_cap_bytes: Option<usize>,
    pub dropped_log: Option<String>,
    pub dropped_log_max_bytes: Option<usize>,
    pub dropped_log_backups: Option<usize>,
}

/// One log source entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    pub path: Option<String>,
    pub pattern: Option<String>,
    pub summary: Option<String>,
    pub body: Option<String>,
    pub urgency: Option<Urgency>,
    pub cooldown_secs: Option<u64>,
    pub queue_capacity: Option<usize>,
    pub enabled: Option<bool>,
}

/// Notification urgency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    Critical,
}
