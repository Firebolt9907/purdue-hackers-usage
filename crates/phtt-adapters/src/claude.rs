use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use phtt_core::{Adapter, Agent, Env, UsageRecord};

use crate::util::{
    existing_dirs, has_extension, is_t3, lenient_u64, parse_rfc3339_ms, push_if_nonzero,
};

pub struct ClaudeAdapter;

#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    timestamp: Option<String>,
    #[serde(default, rename = "requestId")]
    request_id: Option<String>,
    #[serde(default)]
    entrypoint: Option<String>,
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default, deserialize_with = "lenient_u64")]
    input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    cache_creation_input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    cache_read_input_tokens: Option<u64>,
    #[serde(default, deserialize_with = "lenient_u64")]
    output_tokens: Option<u64>,
    #[serde(default)]
    output_tokens_details: Option<OutputDetails>,
}

#[derive(Deserialize)]
struct OutputDetails {
    #[serde(default, deserialize_with = "lenient_u64")]
    thinking_tokens: Option<u64>,
}

impl Adapter for ClaudeAdapter {
    fn agent(&self) -> Agent {
        Agent::ClaudeCode
    }

    fn roots(&self, env: &Env) -> Vec<PathBuf> {
        let configs: Vec<PathBuf> = match env.var("CLAUDE_CONFIG_DIR") {
            Some(dirs) => dirs
                .split(',')
                .map(str::trim)
                .filter(|d| !d.is_empty())
                .map(PathBuf::from)
                .collect(),
            None => {
                let xdg = env
                    .var("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| env.home.join(".config"));
                vec![env.home.join(".claude"), xdg.join("claude")]
            }
        };
        let extras = env
            .extra_roots
            .get(&Agent::ClaudeCode)
            .cloned()
            .unwrap_or_default();
        existing_dirs(
            configs.into_iter().map(|c| c.join("projects")).collect(),
            &extras,
        )
    }

    fn is_session_file(&self, path: &Path) -> bool {
        has_extension(path, "jsonl")
    }

    fn parse_line(&self, _path: &Path, line: &str, _state: &mut Value, out: &mut Vec<UsageRecord>) {
        if !line.contains("\"usage\"") || !line.contains("\"assistant\"") {
            return;
        }
        let Ok(parsed) = serde_json::from_str::<Line>(line) else {
            return;
        };
        if parsed.kind != "assistant" {
            return;
        }
        let Some(msg) = parsed.message else { return };
        let Some(usage) = msg.usage else { return };
        if msg.model.as_deref() == Some("<synthetic>") {
            return;
        }
        let Some(key) = msg.id.or(parsed.request_id) else {
            return;
        };
        let Some(ts_ms) = parsed.timestamp.as_deref().and_then(parse_rfc3339_ms) else {
            return;
        };

        let mut rec = UsageRecord::new(Agent::ClaudeCode, &key, ts_ms);
        rec.host = parsed
            .entrypoint
            .as_deref()
            .filter(|e| is_t3(e))
            .map(|_| "t3".to_string());
        rec.provider = Some("anthropic".to_string());
        rec.model = msg.model;
        rec.input = usage.input_tokens;
        rec.cache_read = usage.cache_read_input_tokens;
        rec.cache_write = usage.cache_creation_input_tokens;
        rec.output = usage.output_tokens;
        rec.reasoning = usage.output_tokens_details.and_then(|d| d.thinking_tokens);
        push_if_nonzero(out, rec);
    }
}
