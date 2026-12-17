//! JSON bodies exchanged between the collector and the server. See `docs/api.md`.

use serde::{Deserialize, Serialize};

use crate::model::{Agent, UsageRecord};

/// `POST /api/pair` request. `id_token` comes from the ID device-code flow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRequest {
    pub id_token: String,
    pub device_name: String,
    /// `linux`, `macos`, or `windows`.
    pub platform: String,
    pub cli_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    /// Stable ID subject.
    pub id: String,
    pub name: String,
    /// Public handle. `None` until the user picks one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairResponse {
    pub device_id: String,
    /// Shown once. The server stores only its SHA-256.
    pub device_token: String,
    pub user: UserInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceState {
    /// Sessions found and recent usage seen.
    Active,
    /// Installed, nothing new lately.
    Idle,
    /// Source found but its format is not recognized.
    Unsupported,
    /// Reading failed.
    Error,
    /// The user paused or deselected this source.
    Paused,
}

/// Per-agent collection health shown on the dashboard. Contains no paths or content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceHealth {
    pub agent: Agent,
    pub state: SourceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_event_ms: Option<i64>,
    /// Short human-readable reason, at most 120 characters, never a path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// `POST /api/ingest` request, authenticated with the device token.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IngestRequest {
    #[serde(default)]
    pub records: Vec<UsageRecord>,
    #[serde(default)]
    pub sources: Vec<SourceHealth>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestResponse {
    pub accepted: usize,
}

/// Error body for every non-2xx response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
}
