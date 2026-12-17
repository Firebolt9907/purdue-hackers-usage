use anyhow::Result;
use phtt_core::wire::{SourceHealth, SourceState};
use phtt_core::{Adapter, Env};

use crate::config::Config;
use crate::store::{AgentStats, Store};

const ACTIVE_WINDOW_MS: i64 = 24 * 3600 * 1000;
/// Below these a format mismatch is indistinguishable from a quiet user.
const UNSUPPORTED_MIN_FILES: u64 = 20;
const UNSUPPORTED_MIN_LINES: u64 = 500;

/// Health of every agent that is enabled or installed. Agents that are neither are omitted.
pub fn source_health(
    cfg: &Config,
    adapters: &[&dyn Adapter],
    env: &Env,
    store: &Store,
    now_ms: i64,
) -> Result<Vec<SourceHealth>> {
    let mut out = Vec::new();
    for adapter in adapters {
        let agent = adapter.agent();
        let enabled = cfg.enabled(agent);
        let installed = !adapter.roots(env).is_empty();
        if !enabled && !installed {
            continue;
        }
        let stats = store.stats(agent)?;
        let (state, detail) = classify(enabled && !cfg.paused, installed, &stats, now_ms);
        out.push(SourceHealth {
            agent,
            state,
            last_event_ms: stats.last_event_ms,
            detail,
        });
    }
    Ok(out)
}

pub fn classify(
    collecting: bool,
    installed: bool,
    stats: &AgentStats,
    now_ms: i64,
) -> (SourceState, Option<String>) {
    if !collecting {
        return (SourceState::Paused, None);
    }
    if let Some(error) = &stats.error {
        return (SourceState::Error, Some(error.clone()));
    }
    if !installed {
        return (SourceState::Idle, Some("no session directory found".into()));
    }
    if stats.records == 0
        && stats.files_read >= UNSUPPORTED_MIN_FILES
        && stats.lines >= UNSUPPORTED_MIN_LINES
    {
        let detail = format!(
            "read {} lines in {} files but none had usage; the format may have changed",
            stats.lines, stats.files_read
        );
        return (SourceState::Unsupported, Some(detail));
    }
    match stats.last_event_ms {
        Some(ts) if ts > now_ms - ACTIVE_WINDOW_MS => (SourceState::Active, None),
        _ => (SourceState::Idle, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000 * ACTIVE_WINDOW_MS;

    fn stats(records: u64, files_read: u64, lines: u64, last: Option<i64>) -> AgentStats {
        AgentStats {
            files_read,
            lines,
            records,
            last_event_ms: last,
            error: None,
        }
    }

    #[test]
    fn states_follow_the_documented_rules() {
        let recent = stats(5, 1, 10, Some(NOW - 1000));
        assert_eq!(classify(true, true, &recent, NOW).0, SourceState::Active);
        assert_eq!(classify(false, true, &recent, NOW).0, SourceState::Paused);
        let stale = stats(5, 1, 10, Some(NOW - ACTIVE_WINDOW_MS - 1));
        assert_eq!(classify(true, true, &stale, NOW).0, SourceState::Idle);
        assert_eq!(
            classify(true, true, &stats(0, 19, 10_000, None), NOW).0,
            SourceState::Idle
        );

        let (state, detail) = classify(true, true, &stats(0, 20, 10_000, None), NOW);
        assert_eq!(state, SourceState::Unsupported);
        assert!(detail.unwrap().len() <= 120);

        let mut failing = recent.clone();
        failing.error = Some("cannot read a session file (permission denied)".into());
        assert_eq!(classify(true, true, &failing, NOW).0, SourceState::Error);
    }
}
