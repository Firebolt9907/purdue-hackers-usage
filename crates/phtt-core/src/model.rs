use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Coding agents the collector can read. The serialized form is the slug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Agent {
    Codex,
    ClaudeCode,
    Omp,
    Pi,
}

impl Agent {
    pub const ALL: [Agent; 4] = [Agent::Codex, Agent::ClaudeCode, Agent::Omp, Agent::Pi];

    pub fn slug(self) -> &'static str {
        match self {
            Agent::Codex => "codex",
            Agent::ClaudeCode => "claude-code",
            Agent::Omp => "omp",
            Agent::Pi => "pi",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Agent::Codex => "Codex",
            Agent::ClaudeCode => "Claude Code",
            Agent::Omp => "OMP",
            Agent::Pi => "Pi",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Agent> {
        Agent::ALL.into_iter().find(|a| a.slug() == slug)
    }
}

/// One model call's token usage. This is the only thing that leaves the machine.
///
/// Token semantics are normalized by the adapters so the server can sum fields blindly:
///
/// * `input` counts prompt tokens that were **not** served from or written to a cache.
/// * `cache_read` counts prompt tokens served from a cache.
/// * `cache_write` counts prompt tokens written to a cache.
/// * `output` counts every generated token, reasoning included.
/// * `reasoning` is the informational reasoning subset of `output`. Never add it to a total.
///
/// `None` means the source did not report the field. It is not zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageRecord {
    /// Stable identity of the call. Re-sending the same id replaces the earlier row.
    pub event_id: String,
    /// When the call happened, milliseconds since the Unix epoch.
    pub ts_ms: i64,
    pub agent: Agent,
    /// Application hosting the agent, for example `t3`. `None` when the agent ran standalone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<u64>,
}

impl UsageRecord {
    /// Builds a record with an empty token set. `key` is the adapter's stable identity string
    /// for the call (response id, cumulative counters, and so on). It is hashed, so session ids
    /// and file names never leave the machine.
    pub fn new(agent: Agent, key: &str, ts_ms: i64) -> Self {
        UsageRecord {
            event_id: event_id(agent, key),
            ts_ms,
            agent,
            host: None,
            provider: None,
            model: None,
            input: None,
            output: None,
            cache_read: None,
            cache_write: None,
            reasoning: None,
        }
    }

    /// Sum of every token bucket the source reported.
    pub fn total(&self) -> u64 {
        self.input.unwrap_or(0)
            + self.output.unwrap_or(0)
            + self.cache_read.unwrap_or(0)
            + self.cache_write.unwrap_or(0)
    }

    /// True when the source reported no token buckets at all. Such records carry no information.
    pub fn is_empty(&self) -> bool {
        self.input.is_none()
            && self.output.is_none()
            && self.cache_read.is_none()
            && self.cache_write.is_none()
    }
}

/// 32 hex characters derived from the agent and the adapter key.
pub fn event_id(agent: Agent, key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(agent.slug().as_bytes());
    hasher.update([0]);
    hasher.update(key.as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_id_is_stable_and_scoped_by_agent() {
        let a = event_id(Agent::Codex, "k");
        assert_eq!(a, event_id(Agent::Codex, "k"));
        assert_ne!(a, event_id(Agent::Pi, "k"));
        assert_eq!(a.len(), 32);
    }

    #[test]
    fn total_treats_unknown_as_zero_without_hiding_emptiness() {
        let mut r = UsageRecord::new(Agent::Omp, "x", 1);
        assert!(r.is_empty());
        r.input = Some(3);
        r.cache_read = Some(4);
        assert_eq!(r.total(), 7);
        assert!(!r.is_empty());
    }

    #[test]
    fn agent_slugs_round_trip_through_serde() {
        for agent in Agent::ALL {
            let json = serde_json::to_string(&agent).unwrap();
            assert_eq!(json, format!("\"{}\"", agent.slug()));
            assert_eq!(Agent::from_slug(agent.slug()), Some(agent));
        }
    }
}
