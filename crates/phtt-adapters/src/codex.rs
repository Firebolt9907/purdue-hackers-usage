use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use phtt_core::{Adapter, Agent, Env, UsageRecord};

use crate::util::{
    existing_dirs, has_extension, is_t3, lenient_u64, parse_rfc3339_ms, push_if_nonzero,
};

pub struct CodexAdapter;

#[derive(Deserialize, Serialize, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    #[serde(default, deserialize_with = "lenient_u64")]
    input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    cached_input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    cache_write_input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    output_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    reasoning_output_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    total_tokens: Option<u64>,
}

impl Counts {
    fn tuple_key(&self) -> String {
        let f = |v: Option<u64>| v.map(|n| n.to_string()).unwrap_or_default();
        format!(
            "{},{},{},{},{},{}",
            f(self.input_tokens),
            f(self.cached_input_tokens),
            f(self.cache_write_input_tokens),
            f(self.output_tokens),
            f(self.reasoning_output_tokens),
            f(self.total_tokens)
        )
    }

    /// Per-field difference against an earlier cumulative snapshot. A smaller total means
    /// the counter restarted, so the snapshot is itself the delta.
    fn since(&self, prev: &Counts) -> Counts {
        if self.total_tokens < prev.total_tokens {
            return *self;
        }
        let d = |c: Option<u64>, p: Option<u64>| c.map(|c| c.saturating_sub(p.unwrap_or(0)));
        Counts {
            input_tokens: d(self.input_tokens, prev.input_tokens),
            cached_input_tokens: d(self.cached_input_tokens, prev.cached_input_tokens),
            cache_write_input_tokens: d(
                self.cache_write_input_tokens,
                prev.cache_write_input_tokens,
            ),
            output_tokens: d(self.output_tokens, prev.output_tokens),
            reasoning_output_tokens: d(self.reasoning_output_tokens, prev.reasoning_output_tokens),
            total_tokens: d(self.total_tokens, prev.total_tokens),
        }
    }
}

#[derive(Deserialize, Serialize, Default)]
struct State {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    host: Option<String>,
    #[serde(default)]
    last: Option<Counts>,
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    timestamp: Option<String>,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    payload: Option<Payload>,
}

#[derive(Deserialize, Default)]
struct Payload {
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    model_provider: Option<String>,
    #[serde(default)]
    originator: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    info: Option<Info>,
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    total_token_usage: Option<Counts>,
    #[serde(default)]
    last_token_usage: Option<Counts>,
    #[serde(default)]
    last_usage_includes_reasoning: Option<bool>,
}

fn is_rollout(path: &Path) -> bool {
    has_extension(path, "jsonl")
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("rollout-"))
}

impl Adapter for CodexAdapter {
    fn agent(&self) -> Agent {
        Agent::Codex
    }

    fn roots(&self, env: &Env) -> Vec<PathBuf> {
        let home = env
            .var("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| env.home.join(".codex"));
        let extras = env
            .extra_roots
            .get(&Agent::Codex)
            .cloned()
            .unwrap_or_default();
        existing_dirs(
            vec![home.join("sessions"), home.join("archived_sessions")],
            &extras,
        )
    }

    fn is_session_file(&self, path: &Path) -> bool {
        is_rollout(path)
    }

    fn initial_state(&self, _path: &Path) -> Value {
        serde_json::to_value(State::default()).unwrap_or(Value::Null)
    }

    fn parse_line(&self, _path: &Path, line: &str, state: &mut Value, out: &mut Vec<UsageRecord>) {
        if !(line.contains("\"token_count\"")
            || line.contains("\"turn_context\"")
            || line.contains("\"session_meta\""))
        {
            return;
        }
        let Ok(parsed) = serde_json::from_str::<Line>(line) else {
            return;
        };
        let Some(payload) = parsed.payload else {
            return;
        };
        let mut st: State = serde_json::from_value(std::mem::take(state)).unwrap_or_default();

        match parsed.kind.as_str() {
            "session_meta" => {
                st.provider = payload.model_provider;
                st.host = payload
                    .originator
                    .as_deref()
                    .filter(|o| is_t3(o))
                    .map(|_| "t3".to_string());
            }
            "turn_context" if payload.model.is_some() => st.model = payload.model,
            "event_msg" if payload.kind.as_deref() == Some("token_count") => {
                if let (Some(info), Some(ts)) = (payload.info, parsed.timestamp.as_deref()) {
                    if let Some(ts_ms) = parse_rfc3339_ms(ts) {
                        emit(&mut st, info, ts, ts_ms, out);
                    }
                }
            }
            _ => {}
        }
        *state = serde_json::to_value(st).unwrap_or(Value::Null);
    }
}

fn emit(st: &mut State, info: Info, ts: &str, ts_ms: i64, out: &mut Vec<UsageRecord>) {
    let cumulative = info.total_token_usage;
    if cumulative.is_some() && cumulative == st.last {
        return;
    }
    let delta = match (info.last_token_usage, cumulative, st.last) {
        (Some(last), _, _) => last,
        (None, Some(total), Some(prev)) => total.since(&prev),
        (None, Some(total), None) => total,
        (None, None, _) => return,
    };
    let key_counts = cumulative.unwrap_or(delta);
    if cumulative.is_some() {
        st.last = cumulative;
    }

    let mut rec = UsageRecord::new(
        Agent::Codex,
        &format!("{ts}|{}", key_counts.tuple_key()),
        ts_ms,
    );
    rec.host = st.host.clone();
    rec.provider = st.provider.clone();
    rec.model = st.model.clone();
    let cached = delta.cached_input_tokens;
    rec.input = delta
        .input_tokens
        .map(|i| i.saturating_sub(cached.unwrap_or(0)));
    rec.cache_read = cached;
    rec.cache_write = delta.cache_write_input_tokens;
    let reasoning = delta.reasoning_output_tokens;
    rec.output = match (delta.output_tokens, info.last_usage_includes_reasoning) {
        (Some(o), Some(false)) => Some(o + reasoning.unwrap_or(0)),
        (o, _) => o,
    };
    rec.reasoning = reasoning;
    push_if_nonzero(out, rec);
}
