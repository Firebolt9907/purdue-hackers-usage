//! Opt-in completion hooks. An agent runs `phtt hook notify` when a turn ends; that leaves an
//! empty marker file in a collector-owned directory. The daemon watches that directory and
//! turns the marker into a debounced request to reconcile. The hook reads nothing from the
//! agent, uploads nothing, and never starts a collector, so the daemon stays the only writer
//! of the state database.

use std::io;
use std::path::{Path, PathBuf};

use notify::event::{ModifyKind, RenameMode};
use notify::EventKind;
use serde_json::{json, Value};

use crate::cli::HookTarget;
use crate::paths::Paths;

const MARKER: &str = "completed";
/// Seconds an agent may wait on the hook before giving up on it.
const HOOK_TIMEOUT_S: u64 = 5;

/// Where markers are dropped. Only the daemon creates it, so a missing directory means no
/// collector has run and a notification has nothing to wake.
pub(crate) fn dir(paths: &Paths) -> PathBuf {
    paths.state_dir.join("hooks")
}

/// Creates the hook directory and returns its canonical path, the form watch events report.
pub(crate) fn prepare_dir(paths: &Paths) -> io::Result<PathBuf> {
    let dir = dir(paths);
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dir)?;
    std::fs::canonicalize(&dir)
}

/// What `phtt hook notify` does. Best effort: every failure is ignored, nothing is read,
/// logged, or printed.
///
/// A fresh file is created each time, so the daemon sees a create event whether or not a
/// previous marker is still there. Replacing a file in place could emit no data event.
pub fn notify(paths: &Paths) {
    let dir = dir(paths);
    if !dir.is_dir() {
        return;
    }
    let marker = dir.join(MARKER);
    let _ = std::fs::remove_file(&marker);
    let _ = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&marker);
}

/// True when `event` shows a marker appearing or being written in `dir`. Reads, removals,
/// metadata changes such as chmod, and any other file are not requests.
pub(crate) fn is_request(event: &notify::Event, dir: &Path) -> bool {
    let is_marker = |p: &PathBuf| {
        p.file_name().is_some_and(|n| n == MARKER) && p.parent().is_some_and(|d| d == dir)
    };
    match event.kind {
        EventKind::Create(_) | EventKind::Modify(ModifyKind::Data(_)) => {
            event.paths.iter().any(is_marker)
        }
        // A rename shows the marker's new name last; a rename away from it is not a request.
        EventKind::Modify(ModifyKind::Name(RenameMode::From)) => false,
        EventKind::Modify(ModifyKind::Name(_)) => event.paths.last().is_some_and(is_marker),
        _ => false,
    }
}

/// The JSON to merge into the agent's own hook configuration for the completion event.
/// `config_dir` is passed on only when this collector does not use the default location.
pub fn config(target: HookTarget, exe: &Path, config_dir: Option<&Path>) -> Value {
    let exe = exe.to_string_lossy();
    let mut args: Vec<String> = Vec::new();
    if let Some(dir) = config_dir {
        args.push("--config-dir".into());
        args.push(dir.to_string_lossy().into_owned());
    }
    args.extend(["hook".into(), "notify".into()]);
    let handler = match target {
        // Claude Code spawns `command` with `args` directly, so nothing needs quoting.
        HookTarget::ClaudeCode => json!({
            "type": "command",
            "command": exe,
            "args": args,
            "async": true,
            "timeout": HOOK_TIMEOUT_S,
        }),
        // Codex only has a shell form.
        HookTarget::Codex => {
            let windows = cfg!(windows);
            let command = std::iter::once(exe.as_ref())
                .chain(args.iter().map(String::as_str))
                .map(|part| quote(part, windows))
                .collect::<Vec<_>>()
                .join(" ");
            json!({ "type": "command", "command": command, "timeout": HOOK_TIMEOUT_S })
        }
    };
    json!({ "hooks": { "Stop": [ { "hooks": [handler] } ] } })
}

fn quote(part: &str, windows: bool) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-./:@%+=,".contains(c);
    if !part.is_empty() && part.chars().all(plain) {
        return part.to_string();
    }
    if windows {
        format!("\"{part}\"")
    } else {
        format!("'{}'", part.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use notify::event::{AccessKind, CreateKind, DataChange, MetadataKind, RemoveKind};
    use phtt_core::{Adapter, Agent, Env};

    use super::*;
    use crate::config::Config;
    use crate::engine::tests::{line, FakeAdapter};
    use crate::service::{DryRunSystem, Platform};
    use crate::store::Store;
    use crate::{api, daemon, Ctx};

    fn event(kind: EventKind, path: &Path) -> notify::Event {
        notify::Event::new(kind).add_path(path.to_path_buf())
    }

    #[test]
    fn only_marker_creation_and_writes_are_requests() {
        let dir = Path::new("/state/hooks");
        let marker = dir.join(MARKER);
        let other = dir.join("unrelated");
        let nested = dir.join("sub").join(MARKER);
        let yes = [
            event(EventKind::Create(CreateKind::File), &marker),
            event(
                EventKind::Modify(ModifyKind::Data(DataChange::Content)),
                &marker,
            ),
            event(EventKind::Modify(ModifyKind::Name(RenameMode::To)), &marker),
        ];
        let no = [
            event(
                EventKind::Modify(ModifyKind::Metadata(MetadataKind::Permissions)),
                &marker,
            ),
            event(EventKind::Access(AccessKind::Any), &marker),
            event(EventKind::Remove(RemoveKind::File), &marker),
            event(
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                &marker,
            ),
            event(EventKind::Create(CreateKind::File), &other),
            event(EventKind::Create(CreateKind::File), &nested),
        ];
        assert!(yes.iter().all(|e| is_request(e, dir)));
        assert!(no.iter().all(|e| !is_request(e, dir)));
    }

    #[test]
    fn claude_code_snippet_is_exec_form_under_stop() {
        let exe = Path::new("/opt/my tools/phtt");
        let snippet = config(HookTarget::ClaudeCode, exe, None);
        assert_eq!(
            snippet,
            json!({ "hooks": { "Stop": [ { "hooks": [ {
                "type": "command",
                "command": "/opt/my tools/phtt",
                "args": ["hook", "notify"],
                "async": true,
                "timeout": 5,
            } ] } ] } })
        );
        let with_dir = config(HookTarget::ClaudeCode, exe, Some(Path::new("/data/ph")));
        assert_eq!(
            with_dir["hooks"]["Stop"][0]["hooks"][0]["args"],
            json!(["--config-dir", "/data/ph", "hook", "notify"])
        );
    }

    #[cfg(unix)]
    #[test]
    fn codex_snippet_quotes_the_shell_command() {
        let snippet = config(
            HookTarget::Codex,
            Path::new("/opt/my tools/it's/phtt"),
            Some(Path::new("/data/ph")),
        );
        assert_eq!(
            snippet,
            json!({ "hooks": { "Stop": [ { "hooks": [ {
                "type": "command",
                "command": r"'/opt/my tools/it'\''s/phtt' --config-dir /data/ph hook notify",
                "timeout": 5,
            } ] } ] } })
        );
        assert_eq!(
            quote("C:\\Program Files\\phtt.exe", true),
            "\"C:\\Program Files\\phtt.exe\""
        );
        assert_eq!(
            quote(r"/opt/test\tools/phtt", false),
            r"'/opt/test\tools/phtt'"
        );
    }

    /// What the agent's own settings would look like after pasting the snippet in by hand.
    #[test]
    fn snippet_merges_beside_existing_stop_hooks() {
        let snippet = config(HookTarget::ClaudeCode, Path::new("/bin/phtt"), None);
        let mut settings = json!({
            "model": "x",
            "hooks": { "Stop": [ { "hooks": [ { "type": "command", "command": "mine" } ] } ] }
        });
        let groups = settings["hooks"]["Stop"].as_array_mut().unwrap();
        groups.extend(snippet["hooks"]["Stop"].as_array().unwrap().iter().cloned());
        assert_eq!(settings["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(settings["model"], "x");
        assert_eq!(
            settings["hooks"]["Stop"][1]["hooks"][0]["args"][1],
            "notify"
        );
    }

    #[test]
    fn notify_is_a_silent_no_op_until_the_daemon_made_the_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::under(&tmp.path().join("phtt"));
        notify(&paths);
        assert!(!paths.state_dir.exists(), "notify must not create anything");

        prepare_dir(&paths).unwrap();
        notify(&paths);
        notify(&paths);
        let marker = dir(&paths).join(MARKER);
        assert_eq!(std::fs::metadata(&marker).unwrap().len(), 0);
        assert_eq!(std::fs::read_dir(dir(&paths)).unwrap().count(), 1);
    }

    /// Exposes `late` only once `open` is set, so the periodic scan and the source watcher
    /// cannot find its file before a hook asks for a reconcile.
    struct Gated {
        inner: FakeAdapter,
        late: PathBuf,
        open: Arc<AtomicBool>,
    }

    impl Adapter for Gated {
        fn agent(&self) -> Agent {
            self.inner.agent()
        }
        fn roots(&self, env: &Env) -> Vec<PathBuf> {
            let mut roots = self.inner.roots(env);
            if self.open.load(Ordering::SeqCst) {
                roots.push(self.late.clone());
            }
            roots
        }
        fn is_session_file(&self, path: &Path) -> bool {
            self.inner.is_session_file(path)
        }
        fn initial_state(&self, path: &Path) -> serde_json::Value {
            self.inner.initial_state(path)
        }
        fn parse_line(
            &self,
            path: &Path,
            line: &str,
            state: &mut serde_json::Value,
            out: &mut Vec<phtt_core::UsageRecord>,
        ) {
            self.inner.parse_line(path, line, state, out)
        }
    }

    async fn until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if done() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        done()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_marker_triggers_a_reconcile_long_before_the_periodic_one() {
        let tmp = tempfile::tempdir().unwrap();
        let (base, late) = (tmp.path().join("base"), tmp.path().join("late"));
        for dir in [&base, &late] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::File::create(base.join("a.jsonl"))
            .unwrap()
            .write_all(line("a", 1, 1).as_bytes())
            .unwrap();
        std::fs::File::create(late.join("b.jsonl"))
            .unwrap()
            .write_all(line("b", 2, 1).as_bytes())
            .unwrap();

        let open = Arc::new(AtomicBool::new(false));
        let adapter = Gated {
            inner: FakeAdapter {
                agent: Agent::Codex,
                root: base,
            },
            late,
            open: open.clone(),
        };
        let ctx = Arc::new(Ctx {
            paths: Paths::under(&tmp.path().join("phtt")),
            base_env: Env::default(),
            adapters: vec![Box::new(adapter)],
            discover: Box::new(|_| Vec::new()),
            server_override: None,
            id_base: String::new(),
            release_api: String::new(),
            system: Box::new(DryRunSystem),
            interactive: false,
            exe: tmp.path().join("phtt-bin"),
            platform: Platform::Linux,
            http: api::http_client(),
            id_second: Duration::from_millis(1),
            uid: String::new(),
            windows_user: String::new(),
        });
        Config {
            sources: vec![Agent::Codex],
            ..Config::default()
        }
        .save(&ctx.paths)
        .unwrap();

        // A marker left over from before the daemon started is not an event.
        let hooks = prepare_dir(&ctx.paths).unwrap();
        let marker = hooks.join(MARKER);
        std::fs::write(&marker, b"").unwrap();

        let store = Store::open(&ctx.paths.state_db()).unwrap();
        let daemon = tokio::spawn({
            let ctx = ctx.clone();
            async move { daemon::run_forever(&ctx).await }
        });
        let tracked = || store.tracked_files(Agent::Codex).unwrap();
        assert!(
            until(Duration::from_secs(10), || tracked() == 1).await,
            "the first reconcile reads the visible source"
        );

        open.store(true, Ordering::SeqCst);
        // Neither a chmod of the marker nor an unrelated file asks for anything.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&marker, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        std::fs::write(hooks.join("unrelated"), b"x").unwrap();
        std::fs::remove_file(&marker).unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(
            tracked(),
            1,
            "chmod, removal, and other files do not trigger"
        );

        let sent = Instant::now();
        notify(&ctx.paths);
        assert!(
            until(Duration::from_secs(10), || tracked() == 2).await,
            "the hook marker triggers a reconcile"
        );
        assert!(sent.elapsed() < Duration::from_secs(10));
        daemon.abort();
    }
}
