use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tokio::sync::broadcast;

/// One `usage` SSE event. Fields match `GET /api/stream` in docs/api.md.
#[derive(Debug, Clone, Serialize)]
pub struct UsageEvent {
    pub agent: &'static str,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub ts_ms: i64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceEvent {
    pub id: String,
    pub last_seen_ms: i64,
}

/// Everything one ingest call publishes to the owner's dashboards.
#[derive(Debug)]
pub struct IngestNotice {
    pub usage: Vec<UsageEvent>,
    pub device: DeviceEvent,
}

/// Per-user fan-out of ingest notices to open SSE streams.
#[derive(Default)]
pub struct Hub {
    channels: Mutex<HashMap<String, broadcast::Sender<Arc<IngestNotice>>>>,
}

const CHANNEL_DEPTH: usize = 64;

impl Hub {
    pub fn subscribe(&self, user_id: &str) -> broadcast::Receiver<Arc<IngestNotice>> {
        let mut channels = self.channels.lock().unwrap_or_else(|p| p.into_inner());
        channels.retain(|_, tx| tx.receiver_count() > 0);
        channels
            .entry(user_id.to_string())
            .or_insert_with(|| broadcast::channel(CHANNEL_DEPTH).0)
            .subscribe()
    }

    pub fn publish(&self, user_id: &str, notice: IngestNotice) {
        let mut channels = self.channels.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(tx) = channels.get(user_id) {
            if tx.send(Arc::new(notice)).is_err() {
                channels.remove(user_id);
            }
        }
    }
}
