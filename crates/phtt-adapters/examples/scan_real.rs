//! Walks the real session roots on this machine and reports throughput per agent.
//! Prints counts only, never content. Usage: cargo run --release -p phtt-adapters --example scan_real

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Instant;

use phtt_adapters::all;
use phtt_core::{Adapter, Env, UsageRecord};

fn walk(adapter: &dyn Adapter, root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(adapter, &p, out),
            Ok(t) if t.is_file() && adapter.is_session_file(&p) => out.push(p),
            _ => {}
        }
    }
}

fn main() {
    let env = Env::from_process();
    let mut codex_match = (0usize, 0usize);
    for adapter in all() {
        let mut files = Vec::new();
        for root in adapter.roots(&env) {
            walk(adapter.as_ref(), &root, &mut files);
        }
        let start = Instant::now();
        let (mut lines, mut bytes, mut records, mut tokens) = (0u64, 0u64, 0u64, 0u64);
        let mut unique: HashMap<String, u64> = HashMap::new();
        for path in &files {
            let Ok(file) = std::fs::File::open(path) else {
                continue;
            };
            let mut reader = BufReader::with_capacity(1 << 20, file);
            let mut state = adapter.initial_state(path);
            let mut buf = String::new();
            let mut recs: Vec<UsageRecord> = Vec::new();
            let mut session_total: HashMap<String, u64> = HashMap::new();
            let mut final_cumulative: Option<u64> = None;
            loop {
                buf.clear();
                match reader.read_line(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => bytes += n as u64,
                }
                lines += 1;
                let before = recs.len();
                adapter.parse_line(path, buf.trim_end(), &mut state, &mut recs);
                if adapter.agent() == phtt_core::Agent::Codex && recs.len() > before {
                    final_cumulative = codex_cumulative(&buf).or(final_cumulative);
                }
            }
            for r in &recs {
                records += 1;
                tokens += r.total();
                unique.insert(r.event_id.clone(), r.total());
                *session_total.entry(path.display().to_string()).or_default() += r.total();
            }
            if let Some(cum) = final_cumulative {
                codex_match.1 += 1;
                if session_total.values().sum::<u64>() == cum {
                    codex_match.0 += 1;
                }
            }
        }
        let secs = start.elapsed().as_secs_f64();
        println!(
            "{:<12} files={} lines={} records={} unique_events={} tokens={} unique_tokens={} secs={:.2} MB/s={:.0}",
            adapter.agent().slug(),
            files.len(),
            lines,
            records,
            unique.len(),
            tokens,
            unique.values().sum::<u64>(),
            secs,
            bytes as f64 / 1e6 / secs.max(1e-9)
        );
    }
    println!(
        "codex sessions whose record total equals the last cumulative total_tokens: {}/{}",
        codex_match.0, codex_match.1
    );
}

/// Final cumulative `total_tokens` of a token_count line, read without keeping any text.
fn codex_cumulative(line: &str) -> Option<u64> {
    #[derive(serde::Deserialize)]
    struct L {
        payload: Option<P>,
    }
    #[derive(serde::Deserialize)]
    struct P {
        info: Option<I>,
    }
    #[derive(serde::Deserialize)]
    struct I {
        total_token_usage: Option<T>,
    }
    #[derive(serde::Deserialize)]
    struct T {
        total_tokens: Option<u64>,
    }
    serde_json::from_str::<L>(line)
        .ok()?
        .payload?
        .info?
        .total_token_usage?
        .total_tokens
}
