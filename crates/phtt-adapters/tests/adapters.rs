use std::fs;
use std::path::{Path, PathBuf};

use phtt_adapters::{adapter_for, all, discover_all, parse_str};
use phtt_core::adapter::Env;
use phtt_core::model::{event_id, Agent, UsageRecord};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn env() -> Env {
    Env {
        home: fixtures().join("home"),
        ..Env::default()
    }
}

fn parse_file(agent: Agent, rel: &str) -> Vec<UsageRecord> {
    let path = fixtures().join("home").join(rel);
    let text = fs::read_to_string(&path).unwrap();
    parse_str(adapter_for(agent).as_ref(), &path, &text)
}

const CODEX_A: &str = ".codex/sessions/2026/01/01/rollout-a.jsonl";
const CODEX_FORK: &str = ".codex/sessions/2026/01/01/rollout-fork.jsonl";
const CLAUDE: &str = ".claude/projects/proj/sess1.jsonl";
const CLAUDE_SUB: &str = ".claude/projects/proj/sess1/subagents/agent-x.jsonl";
const OMP: &str = ".omp/agent/sessions/proj/2026-01-01_s.jsonl";
const PI: &str = ".pi/agent/sessions/proj/2026-01-01_p.jsonl";
const PI_CLONE: &str = ".pi/agent/sessions/proj/2026-01-02_clone.jsonl";

#[test]
fn registry_order_and_agents() {
    let agents: Vec<_> = all().iter().map(|a| a.agent()).collect();
    assert_eq!(agents, Agent::ALL);
    for a in Agent::ALL {
        assert_eq!(adapter_for(a).agent(), a);
    }
}

#[test]
fn codex_subtracts_cache_skips_null_info_and_repeats() {
    let recs = parse_file(Agent::Codex, CODEX_A);
    assert_eq!(recs.len(), 2);
    let first = &recs[0];
    assert_eq!(first.input, Some(200));
    assert_eq!(first.cache_read, Some(800));
    assert_eq!(first.cache_write, Some(0));
    assert_eq!(first.output, Some(50));
    assert_eq!(first.reasoning, Some(20));
    assert_eq!(first.provider.as_deref(), Some("openai"));
    assert_eq!(first.model.as_deref(), Some("gpt-5"));
    assert_eq!(first.host, None);
}

#[test]
fn codex_reasoning_flag_false_adds_reasoning_to_output() {
    let second = &parse_file(Agent::Codex, CODEX_A)[1];
    assert_eq!(second.input, Some(200));
    assert_eq!(second.cache_read, Some(700));
    assert_eq!(second.output, Some(50));
    assert_eq!(second.reasoning, Some(10));
}

#[test]
fn codex_fork_dedupes_copied_history_and_derives_delta_from_totals() {
    let original = parse_file(Agent::Codex, CODEX_A);
    let fork = parse_file(Agent::Codex, CODEX_FORK);
    assert_eq!(fork.len(), 3);
    assert_eq!(fork[0].event_id, original[0].event_id);
    assert_eq!(fork[1].event_id, original[1].event_id);
    let derived = &fork[2];
    assert_eq!(derived.input, Some(100));
    assert_eq!(derived.cache_read, Some(400));
    assert_eq!(derived.output, Some(30));
    assert_eq!(derived.reasoning, Some(0));
    assert!(fork.iter().all(|r| r.host.as_deref() == Some("t3")));
}

#[test]
fn codex_totals_sum_to_final_cumulative() {
    let total: u64 = parse_file(Agent::Codex, CODEX_A)
        .iter()
        .map(|r| r.total())
        .sum();
    assert_eq!(total, 2000);
}

#[test]
fn claude_last_duplicate_wins_and_synthetic_and_zero_are_skipped() {
    let recs = parse_file(Agent::ClaudeCode, CLAUDE);
    assert_eq!(recs.len(), 2);
    let r = &recs[0];
    assert_eq!(r.event_id, event_id(Agent::ClaudeCode, "msg_1"));
    assert_eq!(r.input, Some(10));
    assert_eq!(r.cache_write, Some(100));
    assert_eq!(r.cache_read, Some(200));
    assert_eq!(r.output, Some(42));
    assert_eq!(r.reasoning, Some(7));
    assert_eq!(r.provider.as_deref(), Some("anthropic"));
    assert_eq!(r.host, None);
    assert_eq!(recs[1].host.as_deref(), Some("t3"));
    assert_eq!(recs[1].model.as_deref(), Some("claude-opus-4"));
}

#[test]
fn claude_sidechain_file_is_counted() {
    let recs = parse_file(Agent::ClaudeCode, CLAUDE_SUB);
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].total(), 10);
    assert_eq!(recs[0].reasoning, None);
}

#[test]
fn omp_assistant_model_usage_compaction_and_zero() {
    let recs = parse_file(Agent::Omp, OMP);
    assert_eq!(recs.len(), 3);
    let a = &recs[0];
    assert_eq!(a.event_id, event_id(Agent::Omp, "resp_1"));
    assert_eq!(a.ts_ms, 1_767_261_601_500);
    assert_eq!(
        (a.input, a.output, a.cache_read, a.cache_write),
        (Some(10), Some(20), Some(30), Some(40))
    );
    assert_eq!(a.model.as_deref(), Some("claude-sonnet-4"));
    let aux = &recs[1];
    assert_eq!(aux.provider.as_deref(), Some("openai"));
    assert_eq!(aux.ts_ms, 1_767_261_602_000);
    assert_eq!(recs[2].total(), 10);
}

#[test]
fn pi_usage_entry_and_branch_summary_and_clone_dedupe() {
    let recs = parse_file(Agent::Pi, PI);
    assert_eq!(recs.len(), 3);
    assert_eq!(recs[1].cache_read, Some(500));
    assert_eq!(recs[1].model.as_deref(), Some("claude-sonnet-4"));
    assert_eq!(recs[2].total(), 34);
    let clone = parse_file(Agent::Pi, PI_CLONE);
    assert_eq!(clone.len(), 1);
    assert_eq!(clone[0].event_id, recs[0].event_id);
}

#[test]
fn garbage_and_truncated_lines_are_ignored() {
    let path = fixtures().join("garbage.jsonl");
    let text = fs::read_to_string(&path).unwrap();
    for adapter in all() {
        assert!(
            parse_str(adapter.as_ref(), &path, &text).is_empty(),
            "{}",
            adapter.agent().slug()
        );
    }
}

#[test]
fn discovery_finds_roots_files_and_t3_host() {
    let found = discover_all(&env());
    let agents: Vec<_> = found.iter().map(|d| d.agent).collect();
    assert_eq!(agents, Agent::ALL);
    let files: Vec<_> = found.iter().map(|d| d.session_files).collect();
    // The codex index file and non-rollout names are not sessions.
    assert_eq!(files, vec![2, 2, 1, 2]);
    assert!(found.iter().all(|d| d.found() && d.hosts == ["T3 Code"]));
}

#[test]
fn discovery_without_t3_or_sessions_is_empty() {
    let env = Env {
        home: fixtures().join("missing"),
        ..Env::default()
    };
    for d in discover_all(&env) {
        assert!(!d.found() && d.hosts.is_empty() && d.session_files == 0);
    }
}

#[test]
fn env_overrides_redirect_roots() {
    let mut env = env();
    env.vars.insert("CODEX_HOME".into(), "/nonexistent".into());
    assert!(adapter_for(Agent::Codex).roots(&env).is_empty());
    env.vars.insert(
        "PI_CODING_AGENT_DIR".into(),
        fixtures().join("home/.pi/agent").display().to_string(),
    );
    assert_eq!(adapter_for(Agent::Pi).roots(&env).len(), 1);
}
