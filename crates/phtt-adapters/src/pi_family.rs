use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use phtt_core::{Adapter, Agent, Env, UsageRecord};

use crate::util::{existing_dirs, has_extension, lenient_u64, parse_rfc3339_ms, push_if_nonzero};

/// OMP and Pi share one session format lineage, so one parser serves both.
pub struct PiFamilyAdapter {
    agent: Agent,
}

impl PiFamilyAdapter {
    pub fn new(agent: Agent) -> Self {
        debug_assert!(matches!(agent, Agent::Omp | Agent::Pi));
        PiFamilyAdapter { agent }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Stamp {
    Num(f64),
    Text(String),
}

impl Stamp {
    fn ms(&self) -> Option<i64> {
        match self {
            Stamp::Num(n) if n.is_finite() => Some(*n as i64),
            Stamp::Num(_) => None,
            Stamp::Text(s) => parse_rfc3339_ms(s),
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    timestamp: Option<Stamp>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<Usage>,
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    timestamp: Option<Stamp>,
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default, rename = "responseId")]
    response_id: Option<String>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default, deserialize_with = "lenient_u64")]
    input: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    output: Option<u64>,
    #[serde(default, rename = "cacheRead", deserialize_with = "lenient_u64")]
    cache_read: Option<u64>,
    #[serde(default, rename = "cacheWrite", deserialize_with = "lenient_u64")]
    cache_write: Option<u64>,
}

const USAGE_ENTRIES: [&str; 5] = [
    "message",
    "model_usage",
    "usage",
    "compaction",
    "branch_summary",
];

impl Adapter for PiFamilyAdapter {
    fn agent(&self) -> Agent {
        self.agent
    }

    fn roots(&self, env: &Env) -> Vec<PathBuf> {
        let (var, default) = match self.agent {
            Agent::Omp => ("OMP_CODING_AGENT_DIR", ".omp"),
            _ => ("PI_CODING_AGENT_DIR", ".pi"),
        };
        let agent_dir = env
            .var(var)
            .map(PathBuf::from)
            .unwrap_or_else(|| env.home.join(default).join("agent"));
        let extras = env
            .extra_roots
            .get(&self.agent)
            .cloned()
            .unwrap_or_default();
        existing_dirs(vec![agent_dir.join("sessions")], &extras)
    }

    fn is_session_file(&self, path: &Path) -> bool {
        has_extension(path, "jsonl")
    }

    fn parse_line(&self, _path: &Path, line: &str, _state: &mut Value, out: &mut Vec<UsageRecord>) {
        if !line.contains("\"usage\"") {
            return;
        }
        let Ok(entry) = serde_json::from_str::<Entry>(line) else {
            return;
        };
        if !USAGE_ENTRIES.contains(&entry.kind.as_str()) {
            return;
        }
        let msg = entry.message;
        let (response_id, msg_ts, msg_provider, msg_model, msg_usage) = match msg {
            Some(m) => (m.response_id, m.timestamp, m.provider, m.model, m.usage),
            None => (None, None, None, None, None),
        };
        let Some(usage) = msg_usage.or(entry.usage) else {
            return;
        };
        let Some(ts_ms) = msg_ts
            .as_ref()
            .and_then(Stamp::ms)
            .or_else(|| entry.timestamp.as_ref().and_then(Stamp::ms))
        else {
            return;
        };
        let provider = msg_provider.or(entry.provider);
        let model = msg_model.or(entry.model);

        let key = match response_id {
            Some(id) => id,
            None => {
                let n = |v: Option<u64>| v.map(|n| n.to_string()).unwrap_or_default();
                format!(
                    "{ts_ms}|{}|{}|{},{},{},{}",
                    provider.as_deref().unwrap_or(""),
                    model.as_deref().unwrap_or(""),
                    n(usage.input),
                    n(usage.output),
                    n(usage.cache_read),
                    n(usage.cache_write)
                )
            }
        };
        let mut rec = UsageRecord::new(self.agent, &key, ts_ms);
        rec.provider = provider;
        rec.model = model;
        rec.input = usage.input;
        rec.output = usage.output;
        rec.cache_read = usage.cache_read;
        rec.cache_write = usage.cache_write;
        push_if_nonzero(out, rec);
    }
}
