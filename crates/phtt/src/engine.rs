//! Incremental, crash-safe reading of session files into the outbox.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use anyhow::Result;
use phtt_core::{Adapter, Agent, Env, UsageRecord};

use crate::store::{AgentStats, Commit, FileRow, Store};

/// Lines parsed between commits. Bounds memory and the work redone after a crash.
const COMMIT_EVERY_LINES: usize = 4000;
/// Longer lines (inline images, huge tool output) are skipped without being buffered.
const MAX_LINE_BYTES: usize = 32 << 20;
const READ_BUFFER: usize = 256 << 10;

#[derive(Debug, Clone, Copy, Default)]
pub struct ScanOptions {
    /// Records older than this are dropped, and files last modified before it are skipped
    /// to their end the first time they are seen.
    pub cutoff_ms: Option<i64>,
}

/// What one scan pass did for one agent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentScan {
    pub files: u64,
    pub new_files_read: u64,
    pub lines: u64,
    pub records: u64,
    pub changed_rows: u64,
    pub bytes: u64,
    pub last_event_ms: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ScanReport {
    pub agents: BTreeMap<Agent, AgentScan>,
}

impl ScanReport {
    pub fn changed_rows(&self) -> u64 {
        self.agents.values().map(|a| a.changed_rows).sum()
    }

    pub fn records(&self) -> u64 {
        self.agents.values().map(|a| a.records).sum()
    }

    pub fn bytes(&self) -> u64 {
        self.agents.values().map(|a| a.bytes).sum()
    }
}

/// Called after every commit with the records and bytes read so far in this pass.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

/// Scans every session file under each adapter's roots.
pub fn scan_all(
    store: &mut Store,
    adapters: &[&dyn Adapter],
    env: &Env,
    opts: ScanOptions,
    progress: Progress,
) -> Result<ScanReport> {
    let mut report = ScanReport::default();
    let (mut records, mut bytes) = (0, 0);
    for adapter in adapters {
        let files = session_files(*adapter, env);
        let scan = scan_files(store, *adapter, &files, opts, &mut |r, b| {
            progress(records + r, bytes + b)
        })?;
        records += scan.records;
        bytes += scan.bytes;
        report.agents.insert(adapter.agent(), scan);
    }
    Ok(report)
}

/// Scans only the given changed paths, each with the adapter whose roots contain it.
pub fn scan_paths(
    store: &mut Store,
    adapters: &[&dyn Adapter],
    env: &Env,
    paths: &BTreeSet<PathBuf>,
    opts: ScanOptions,
) -> Result<ScanReport> {
    let mut report = ScanReport::default();
    for adapter in adapters {
        let roots = adapter.roots(env);
        let files: Vec<PathBuf> = paths
            .iter()
            .filter(|p| {
                roots.iter().any(|r| p.starts_with(r)) && adapter.is_session_file(p) && p.is_file()
            })
            .cloned()
            .collect();
        if files.is_empty() {
            continue;
        }
        let scan = scan_files(store, *adapter, &files, opts, &mut |_, _| {})?;
        report.agents.insert(adapter.agent(), scan);
    }
    Ok(report)
}

/// Every session file under the adapter's roots, sorted and without duplicates.
pub fn session_files(adapter: &dyn Adapter, env: &Env) -> Vec<PathBuf> {
    let mut found = BTreeSet::new();
    let mut stack = adapter.roots(env);
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_file() && adapter.is_session_file(&path) => {
                    found.insert(path);
                }
                _ => {}
            }
        }
    }
    found.into_iter().collect()
}

fn scan_files(
    store: &mut Store,
    adapter: &dyn Adapter,
    files: &[PathBuf],
    opts: ScanOptions,
    progress: Progress,
) -> Result<AgentScan> {
    let mut scan = AgentScan::default();
    for path in files {
        scan.files += 1;
        match scan_file(store, adapter, path, opts, &mut scan, progress) {
            Ok(()) => {}
            Err(FileError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => {}
            // The kind only: an io error text may carry the path.
            Err(FileError::Io(e)) => {
                scan.error = Some(format!("cannot read a session file ({})", e.kind()))
            }
            Err(FileError::Store(e)) => return Err(e),
        }
    }
    let mut stats = store.stats(adapter.agent())?;
    merge_stats(&mut stats, &scan);
    store.set_stats(adapter.agent(), &stats)?;
    Ok(scan)
}

fn merge_stats(stats: &mut AgentStats, scan: &AgentScan) {
    stats.files_read += scan.new_files_read;
    stats.lines += scan.lines;
    stats.records += scan.records;
    stats.last_event_ms = stats.last_event_ms.max(scan.last_event_ms);
    stats.error = scan.error.clone();
}

enum FileError {
    Io(std::io::Error),
    Store(anyhow::Error),
}

impl From<std::io::Error> for FileError {
    fn from(e: std::io::Error) -> Self {
        FileError::Io(e)
    }
}

impl From<anyhow::Error> for FileError {
    fn from(e: anyhow::Error) -> Self {
        FileError::Store(e)
    }
}

/// Identity of the file behind a path, to notice a replacement with the same name.
#[cfg(unix)]
fn inode(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(meta)
}

#[cfg(not(unix))]
fn inode(_meta: &std::fs::Metadata) -> u64 {
    0
}

fn mtime_ns(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as i64)
}

fn scan_file(
    store: &mut Store,
    adapter: &dyn Adapter,
    path: &Path,
    opts: ScanOptions,
    scan: &mut AgentScan,
    progress: Progress,
) -> Result<(), FileError> {
    let meta = std::fs::metadata(path)?;
    let size = meta.len();
    let key = path.to_string_lossy();
    let mut row = FileRow {
        agent: adapter.agent(),
        size,
        mtime_ns: mtime_ns(&meta),
        inode: inode(&meta),
        offset: 0,
        state: serde_json::Value::Null,
    };
    let previous = store.file(&key)?;
    let expected = previous.as_ref().map(|p| p.offset);
    match previous {
        Some(prev) if size < prev.offset || prev.inode != row.inode => {
            row.state = adapter.initial_state(path);
        }
        Some(prev) if size == prev.offset => return Ok(()),
        Some(prev) => {
            row.offset = prev.offset;
            row.state = prev.state;
        }
        None => {
            row.state = adapter.initial_state(path);
            if opts
                .cutoff_ms
                .is_some_and(|cutoff| row.mtime_ns / 1_000_000 < cutoff)
            {
                let mut file = File::open(path)?;
                row.offset = end_of_last_line(&mut file, size)?;
                store.commit_file(&key, None, &row, &[])?;
                return Ok(());
            }
        }
    }
    if row.offset == 0 {
        scan.new_files_read += 1;
    }

    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(row.offset))?;
    let mut reader = BufReader::with_capacity(READ_BUFFER, file.take(size - row.offset));
    let mut line = Vec::new();
    let mut parsed = Vec::new();
    let mut batch: Vec<UsageRecord> = Vec::new();
    let mut expected = expected;
    let mut lines_in_batch = 0;
    while let Some(read) = read_line_capped(&mut reader, &mut line)? {
        row.offset += read.bytes;
        scan.bytes += read.bytes;
        if !read.overflowed {
            if let Ok(text) = std::str::from_utf8(&line) {
                let text = text.trim_end_matches(['\n', '\r']);
                if !text.is_empty() {
                    scan.lines += 1;
                    adapter.parse_line(path, text, &mut row.state, &mut parsed);
                }
            }
        }
        for record in parsed.drain(..) {
            if record.is_empty() || opts.cutoff_ms.is_some_and(|c| record.ts_ms < c) {
                continue;
            }
            scan.records += 1;
            scan.last_event_ms = scan.last_event_ms.max(Some(record.ts_ms));
            batch.push(record);
        }
        lines_in_batch += 1;
        if lines_in_batch >= COMMIT_EVERY_LINES {
            if !commit(store, &key, &mut expected, &row, &mut batch, scan)? {
                return Ok(());
            }
            lines_in_batch = 0;
            progress(scan.records, scan.bytes);
        }
    }
    if expected != Some(row.offset) || !batch.is_empty() {
        commit(store, &key, &mut expected, &row, &mut batch, scan)?;
        progress(scan.records, scan.bytes);
    }
    Ok(())
}

/// Returns false when another process advanced the file first; its progress wins.
fn commit(
    store: &mut Store,
    key: &str,
    expected: &mut Option<u64>,
    row: &FileRow,
    batch: &mut Vec<UsageRecord>,
    scan: &mut AgentScan,
) -> Result<bool> {
    let outcome = store.commit_file(key, *expected, row, batch)?;
    batch.clear();
    match outcome {
        Commit::Stored(changed) => {
            scan.changed_rows += changed as u64;
            *expected = Some(row.offset);
            Ok(true)
        }
        Commit::Conflict => Ok(false),
    }
}

struct LineRead {
    bytes: u64,
    overflowed: bool,
}

/// Reads one `\n`-terminated line into `buf`. Returns `None` at the end of the data or when
/// the remaining bytes do not end in a newline yet (a line still being written).
fn read_line_capped(
    reader: &mut impl BufRead,
    buf: &mut Vec<u8>,
) -> std::io::Result<Option<LineRead>> {
    buf.clear();
    let mut bytes = 0u64;
    let mut overflowed = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return Ok(None);
        }
        let (take, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !overflowed && buf.len() + take <= MAX_LINE_BYTES {
            buf.extend_from_slice(&chunk[..take]);
        } else {
            overflowed = true;
            buf.clear();
        }
        reader.consume(take);
        bytes += take as u64;
        if done {
            return Ok(Some(LineRead { bytes, overflowed }));
        }
    }
}

/// Offset just past the last newline before `size`, found by reading backwards.
fn end_of_last_line(file: &mut File, size: u64) -> std::io::Result<u64> {
    const BLOCK: u64 = 64 << 10;
    let mut end = size;
    let mut buf = vec![0u8; BLOCK as usize];
    while end > 0 {
        let start = end.saturating_sub(BLOCK);
        let len = (end - start) as usize;
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(&mut buf[..len])?;
        if let Some(i) = buf[..len].iter().rposition(|&b| b == b'\n') {
            return Ok(start + i as u64 + 1);
        }
        end = start;
    }
    Ok(0)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use super::*;
    use serde_json::Value;

    /// Parses `{"id":..,"ts":..,"in":..}` lines and counts lines in its state, so tests can
    /// see that state survives between scans.
    pub struct FakeAdapter {
        pub agent: Agent,
        pub root: PathBuf,
    }

    impl Adapter for FakeAdapter {
        fn agent(&self) -> Agent {
            self.agent
        }

        fn roots(&self, env: &Env) -> Vec<PathBuf> {
            let mut roots = vec![self.root.clone()];
            roots.extend(
                env.extra_roots
                    .get(&self.agent)
                    .cloned()
                    .unwrap_or_default(),
            );
            roots.retain(|r| r.is_dir());
            roots
        }

        fn is_session_file(&self, path: &Path) -> bool {
            path.extension().is_some_and(|e| e == "jsonl")
        }

        fn initial_state(&self, _path: &Path) -> Value {
            serde_json::json!({ "seen": 0 })
        }

        fn parse_line(
            &self,
            _path: &Path,
            line: &str,
            state: &mut Value,
            out: &mut Vec<UsageRecord>,
        ) {
            state["seen"] = (state["seen"].as_u64().unwrap_or(0) + 1).into();
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                return;
            };
            let (Some(id), Some(ts)) = (v["id"].as_str(), v["ts"].as_i64()) else {
                return;
            };
            let mut r = UsageRecord::new(self.agent, id, ts);
            r.model = v["model"].as_str().map(String::from);
            r.input = v["in"].as_u64();
            r.output = v["out"].as_u64();
            out.push(r);
        }
    }

    pub fn line(id: &str, ts: i64, input: u64) -> String {
        format!("{{\"id\":\"{id}\",\"ts\":{ts},\"in\":{input},\"out\":1,\"model\":\"m\"}}\n")
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        root: PathBuf,
        store: Store,
        adapter: FakeAdapter,
    }

    impl Fixture {
        fn new() -> Fixture {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("sessions");
            std::fs::create_dir_all(&root).unwrap();
            let store = Store::open(&dir.path().join("state.db")).unwrap();
            let adapter = FakeAdapter {
                agent: Agent::Codex,
                root: root.clone(),
            };
            Fixture {
                _dir: dir,
                root,
                store,
                adapter,
            }
        }

        fn scan(&mut self, cutoff_ms: Option<i64>) -> AgentScan {
            let report = scan_all(
                &mut self.store,
                &[&self.adapter],
                &Env::default(),
                ScanOptions { cutoff_ms },
                &mut |_, _| {},
            )
            .unwrap();
            report.agents[&Agent::Codex].clone()
        }

        fn append(&self, name: &str, text: &str) {
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.root.join(name))
                .unwrap();
            f.write_all(text.as_bytes()).unwrap();
        }

        fn offset(&self, name: &str) -> u64 {
            self.store
                .file(&self.root.join(name).to_string_lossy())
                .unwrap()
                .unwrap()
                .offset
        }
    }

    #[test]
    fn partial_trailing_line_waits_for_its_newline() {
        let mut fx = Fixture::new();
        let first = line("a", 10, 1);
        let second = line("b", 11, 2);
        fx.append("s.jsonl", &first);
        fx.append("s.jsonl", &second[..8]);
        assert_eq!(fx.scan(None).records, 1);
        assert_eq!(fx.offset("s.jsonl"), first.len() as u64);

        fx.append("s.jsonl", &second[8..]);
        let scan = fx.scan(None);
        assert_eq!(scan.records, 1, "only the completed line is new");
        assert_eq!(fx.offset("s.jsonl"), (first.len() + second.len()) as u64);
        assert_eq!(fx.store.pending().unwrap(), 2);
        assert_eq!(
            fx.scan(None).lines,
            0,
            "an unchanged file is not read again"
        );
    }

    #[test]
    fn parser_state_persists_between_scans() {
        let mut fx = Fixture::new();
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.scan(None);
        fx.append("s.jsonl", &line("b", 2, 1));
        fx.scan(None);
        let row = fx
            .store
            .file(&fx.root.join("s.jsonl").to_string_lossy())
            .unwrap()
            .unwrap();
        assert_eq!(row.state["seen"], 2);
    }

    #[test]
    fn truncation_restarts_from_zero_with_fresh_state() {
        let mut fx = Fixture::new();
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.append("s.jsonl", &line("b", 2, 1));
        fx.scan(None);
        std::fs::write(fx.root.join("s.jsonl"), line("c", 3, 1)).unwrap();
        let scan = fx.scan(None);
        assert_eq!(scan.records, 1);
        let row = fx
            .store
            .file(&fx.root.join("s.jsonl").to_string_lossy())
            .unwrap()
            .unwrap();
        assert_eq!(row.state["seen"], 1);
        assert_eq!(fx.store.pending().unwrap(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn replaced_file_is_read_from_the_start() {
        let mut fx = Fixture::new();
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.scan(None);
        let tmp = fx.root.join("new.tmp");
        std::fs::write(&tmp, format!("{}{}", line("x", 5, 1), line("y", 6, 1))).unwrap();
        std::fs::rename(&tmp, fx.root.join("s.jsonl")).unwrap();
        assert_eq!(
            fx.scan(None).records,
            2,
            "a new inode is a new file even when larger"
        );
    }

    #[test]
    fn rereading_the_same_lines_does_not_duplicate() {
        let mut fx = Fixture::new();
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.scan(None);
        let batch = fx.store.dirty_batch(10).unwrap();
        fx.store.mark_clean(&batch).unwrap();
        // Simulates a crash before the offset was committed: the same bytes are read again.
        std::fs::write(fx.root.join("s.jsonl"), "").unwrap();
        fx.scan(None);
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.scan(None);
        assert_eq!(
            fx.store.pending().unwrap(),
            0,
            "unchanged records stay clean"
        );
    }

    #[test]
    fn concurrent_writer_progress_wins_over_a_stale_scan() {
        let mut fx = Fixture::new();
        fx.append("s.jsonl", &line("a", 1, 1));
        fx.scan(None);
        let key = fx.root.join("s.jsonl").to_string_lossy().into_owned();
        let mut row = fx.store.file(&key).unwrap().unwrap();
        let other_offset = row.offset;
        row.offset = 0;
        let stale = fx.store.commit_file(&key, Some(0), &row, &[]).unwrap();
        assert_eq!(stale, Commit::Conflict);
        assert_eq!(fx.offset("s.jsonl"), other_offset);
    }

    #[test]
    fn many_lines_are_committed_in_chunks() {
        let mut fx = Fixture::new();
        let text: String = (0..(COMMIT_EVERY_LINES * 2 + 7))
            .map(|i| line(&i.to_string(), i as i64, 1))
            .collect();
        fx.append("s.jsonl", &text);
        let mut commits = 0;
        scan_all(
            &mut fx.store,
            &[&fx.adapter],
            &Env::default(),
            ScanOptions::default(),
            &mut |_, _| commits += 1,
        )
        .unwrap();
        assert_eq!(commits, 3);
        assert_eq!(
            fx.store.pending().unwrap(),
            (COMMIT_EVERY_LINES * 2 + 7) as u64
        );
        assert_eq!(fx.offset("s.jsonl"), text.len() as u64);
    }

    #[test]
    fn oversized_line_is_skipped_but_consumed() {
        let mut reader = std::io::Cursor::new(
            format!("{}\nnext\n", "x".repeat(MAX_LINE_BYTES + 10)).into_bytes(),
        );
        let mut buf = Vec::new();
        let first = read_line_capped(&mut reader, &mut buf).unwrap().unwrap();
        assert!(first.overflowed);
        assert_eq!(first.bytes, (MAX_LINE_BYTES + 11) as u64);
        let second = read_line_capped(&mut reader, &mut buf).unwrap().unwrap();
        assert!(!second.overflowed);
        assert_eq!(buf, b"next\n");
    }

    #[test]
    fn backfill_cutoff_skips_old_files_and_drops_old_records() {
        let mut fx = Fixture::new();
        fx.append("old.jsonl", &line("old", 1, 1));
        fx.append("old.jsonl", "{\"partial");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3 * 86_400);
        File::options()
            .write(true)
            .open(fx.root.join("old.jsonl"))
            .unwrap()
            .set_modified(past)
            .unwrap();
        fx.append("new.jsonl", &line("before", now - 2 * 86_400_000, 1));
        fx.append("new.jsonl", &line("after", now - 1000, 1));

        let cutoff = Some(now - 86_400_000);
        let scan = fx.scan(cutoff);
        assert_eq!(scan.records, 1);
        assert_eq!(
            fx.offset("old.jsonl"),
            line("old", 1, 1).len() as u64,
            "old file parked at its last full line"
        );
        let batch = fx.store.dirty_batch(10).unwrap();
        assert_eq!(batch.len(), 1);
        assert!(batch[0]
            .record_json
            .contains(&phtt_core::model::event_id(Agent::Codex, "after")));

        fx.append("old.jsonl", &format!("\":1}}\n{}", line("resumed", now, 1)));
        assert_eq!(
            fx.scan(cutoff).records,
            1,
            "an old file that grows is read from where it was parked"
        );
    }
}
