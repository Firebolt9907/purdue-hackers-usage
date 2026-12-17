//! Session-history adapters for Codex, Claude Code, OMP, and Pi.

use std::collections::HashMap;
use std::path::Path;

use phtt_core::{Adapter, Agent, Discovery, Env, UsageRecord};

mod claude;
mod codex;
mod pi_family;
mod util;

pub use claude::ClaudeAdapter;
pub use codex::CodexAdapter;
pub use pi_family::PiFamilyAdapter;

/// Display name of the T3 Code host, which wraps the agents instead of being one.
const T3_HOST: &str = "T3 Code";

/// Every adapter in a stable order: codex, claude-code, omp, pi.
pub fn all() -> Vec<Box<dyn Adapter>> {
    Agent::ALL.into_iter().map(adapter_for).collect()
}

pub fn adapter_for(agent: Agent) -> Box<dyn Adapter> {
    match agent {
        Agent::Codex => Box::new(CodexAdapter),
        Agent::ClaudeCode => Box::new(ClaudeAdapter),
        Agent::Omp | Agent::Pi => Box::new(PiFamilyAdapter::new(agent)),
    }
}

/// Probes every agent, tagging each with host applications installed on the machine.
pub fn discover_all(env: &Env) -> Vec<Discovery> {
    let t3_installed = env.home.join(".t3").is_dir();
    all()
        .iter()
        .map(|adapter| {
            let mut d = adapter.discover(env);
            if t3_installed {
                d.hosts.push(T3_HOST.to_string());
            }
            d
        })
        .collect()
}

/// Runs an adapter over in-memory text the way the scan engine would, then collapses
/// repeated `event_id`s to their last record, keeping first-seen order.
pub fn parse_str(adapter: &dyn Adapter, path: &Path, text: &str) -> Vec<UsageRecord> {
    let mut state = adapter.initial_state(path);
    let mut raw = Vec::new();
    for line in text.lines() {
        adapter.parse_line(path, line, &mut state, &mut raw);
    }
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<UsageRecord> = Vec::new();
    for rec in raw {
        match index.get(&rec.event_id) {
            Some(&i) => out[i] = rec,
            None => {
                index.insert(rec.event_id.clone(), out.len());
                out.push(rec);
            }
        }
    }
    out
}
