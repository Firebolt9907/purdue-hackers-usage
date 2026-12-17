//! `phtt run`: watch, scan, and upload until stopped.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use notify::Watcher;
use tokio::time::Instant;

use crate::api::Api;
use crate::config::{Config, Credentials};
use crate::engine::{self, ScanOptions, ScanReport};
use crate::health::source_health;
use crate::store::Store;
use crate::upload::{Backoff, UploadError, Uploader};
use crate::{now_ms, Ctx};

const RECONCILE_EVERY: Duration = Duration::from_secs(30);
const HEARTBEAT_EVERY: Duration = Duration::from_secs(60);
const FLUSH_DELAY: Duration = Duration::from_secs(3);
/// Editors and agents write in bursts; wait for a burst to settle before reading.
const EVENT_SETTLE: Duration = Duration::from_millis(300);
/// Acknowledged rows are kept this long so unchanged re-reads stay clean.
const KEEP_CLEAN_MS: i64 = 30 * 86_400_000;

pub fn scan_options(cfg: &Config) -> ScanOptions {
    ScanOptions {
        cutoff_ms: cfg.backfill_since_ms,
    }
}

/// Full scan of every enabled source.
pub fn scan_enabled(ctx: &Ctx, cfg: &Config, store: &mut Store) -> Result<ScanReport> {
    let env = cfg.env(&ctx.base_env);
    engine::scan_all(
        store,
        &ctx.enabled_adapters(cfg),
        &env,
        scan_options(cfg),
        &mut |_, _| {},
    )
}

pub fn uploader(ctx: &Ctx, cfg: &Config) -> Result<Option<Uploader>> {
    let creds = Credentials::load(&ctx.paths)?;
    Ok(creds.map(|c| Uploader::new(Api::new(ctx.http.clone(), &ctx.server(cfg)), c.device_token)))
}

/// `phtt run --once`: scan, upload everything queued with a heartbeat, exit.
pub async fn run_once(ctx: &Ctx) -> Result<()> {
    let cfg = Config::load_required(&ctx.paths)?;
    let mut store = Store::open(&ctx.paths.state_db())?;
    let report = scan_enabled(ctx, &cfg, &mut store)?;
    println!(
        "scanned: {} new records, {} changed",
        report.records(),
        report.changed_rows()
    );
    if cfg.paused {
        println!(
            "paused: {} records wait for `phtt resume`",
            store.pending()?
        );
        return Ok(());
    }
    let Some(mut up) = uploader(ctx, &cfg)? else {
        println!(
            "not paired: {} records queued; run `phtt setup` to start uploading",
            store.pending()?
        );
        return Ok(());
    };
    let sources = source_health(
        &cfg,
        &ctx.adapters(),
        &cfg.env(&ctx.base_env),
        &store,
        now_ms(),
    )?;
    let done = up
        .flush_with_retry(&mut store, Some(sources), &mut Backoff::standard(), 4)
        .await?;
    println!(
        "uploaded: {} records in {} requests",
        done.records, done.requests
    );
    store.prune_clean(now_ms() - KEEP_CLEAN_MS)?;
    Ok(())
}

/// What the loop is waiting for. Each deadline is independent; the loop wakes at the earliest.
struct Schedule {
    reconcile: Instant,
    heartbeat: Instant,
    flush: Option<Instant>,
    settle: Option<Instant>,
}

impl Schedule {
    fn next_wake(&self) -> Instant {
        [
            Some(self.reconcile),
            Some(self.heartbeat),
            self.flush,
            self.settle,
        ]
        .into_iter()
        .flatten()
        .min()
        .expect("reconcile is always scheduled")
    }

    fn flush_soon(&mut self, now: Instant) {
        let at = now + FLUSH_DELAY;
        self.flush = Some(self.flush.map_or(at, |f| f.min(at)));
    }
}

pub async fn run_forever(ctx: &Ctx) -> Result<()> {
    let mut cfg = Config::load_required(&ctx.paths)?;
    let mut store = Store::open(&ctx.paths.state_db())?;
    let mut up = uploader(ctx, &cfg)?;
    let mut backoff = Backoff::standard();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            for path in event.paths {
                let _ = tx.send(path);
            }
        }
    })?;
    let mut watched: BTreeSet<PathBuf> = BTreeSet::new();
    let mut changed: BTreeSet<PathBuf> = BTreeSet::new();
    let start = Instant::now();
    let mut due = Schedule {
        reconcile: start,
        heartbeat: start,
        flush: Some(start),
        settle: None,
    };
    let mut shutdown = std::pin::pin!(shutdown_signal());
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "collector started");

    loop {
        tokio::select! {
            Some(path) = rx.recv() => {
                changed.insert(path);
                while let Ok(path) = rx.try_recv() {
                    changed.insert(path);
                }
                due.settle.get_or_insert_with(|| Instant::now() + EVENT_SETTLE);
                continue;
            }
            _ = tokio::time::sleep_until(due.next_wake()) => {}
            _ = &mut shutdown => break,
        }
        let now = Instant::now();

        if due.settle.is_some_and(|t| t <= now) {
            due.settle = None;
            let paths = std::mem::take(&mut changed);
            let env = cfg.env(&ctx.base_env);
            let report = tokio::task::block_in_place(|| {
                engine::scan_paths(
                    &mut store,
                    &ctx.enabled_adapters(&cfg),
                    &env,
                    &paths,
                    scan_options(&cfg),
                )
            });
            note_scan(report, &mut due, now);
        }

        if due.reconcile <= now {
            due.reconcile = now + RECONCILE_EVERY;
            match Config::load_required(&ctx.paths) {
                Ok(fresh) => cfg = fresh,
                Err(e) => tracing::warn!(error = %e, "keeping the previous config"),
            }
            up = uploader(ctx, &cfg)?;
            rewatch(&mut watcher, &mut watched, ctx, &cfg);
            let report = tokio::task::block_in_place(|| scan_enabled(ctx, &cfg, &mut store));
            note_scan(report, &mut due, now);
            store.prune_clean(now_ms() - KEEP_CLEAN_MS)?;
        }

        let heartbeat = due.heartbeat <= now;
        let flush_due = due.flush.is_some_and(|t| t <= now);
        if !(heartbeat || flush_due) {
            continue;
        }
        if heartbeat {
            due.heartbeat = now + HEARTBEAT_EVERY;
        }
        due.flush = None;
        let Some(uploader) = up.as_mut().filter(|_| !cfg.paused) else {
            continue;
        };
        let sources = if heartbeat {
            Some(source_health(
                &cfg,
                &ctx.adapters(),
                &cfg.env(&ctx.base_env),
                &store,
                now_ms(),
            )?)
        } else {
            None
        };
        match uploader.flush(&mut store, sources, now_ms()).await {
            Ok(done) => {
                backoff.reset();
                if done.records > 0 {
                    tracing::info!(records = done.records, requests = done.requests, "uploaded");
                }
            }
            Err(UploadError::Revoked) => {
                tracing::error!(
                    "device revoked by the server; uploads stopped until `phtt setup` pairs again"
                );
                up = None;
            }
            Err(e) => {
                let delay = backoff.next_delay();
                tracing::warn!(error = %e, retry_in_s = delay.as_secs(), "upload failed");
                due.flush = Some(now + delay);
            }
        }
    }
    tracing::info!("collector stopped");
    Ok(())
}

fn note_scan(report: Result<ScanReport>, due: &mut Schedule, now: Instant) {
    match report {
        Ok(report) => {
            for (agent, scan) in &report.agents {
                if scan.records > 0 || scan.error.is_some() {
                    tracing::info!(
                        agent = agent.slug(),
                        records = scan.records,
                        error = scan.error.as_deref(),
                        "scanned"
                    );
                }
            }
            if report.changed_rows() > 0 {
                due.flush_soon(now);
            }
        }
        Err(e) => tracing::error!(error = %e, "scan failed"),
    }
}

/// Watches each existing root of the enabled sources; roots created later are picked up here.
fn rewatch(
    watcher: &mut notify::RecommendedWatcher,
    watched: &mut BTreeSet<PathBuf>,
    ctx: &Ctx,
    cfg: &Config,
) {
    let env = cfg.env(&ctx.base_env);
    let roots: BTreeSet<PathBuf> = ctx
        .enabled_adapters(cfg)
        .iter()
        .flat_map(|a| a.roots(&env))
        .collect();
    for gone in watched.difference(&roots).cloned().collect::<Vec<_>>() {
        let _ = watcher.unwatch(&gone);
        watched.remove(&gone);
    }
    for root in roots {
        if !watched.contains(&root) {
            match watcher.watch(&root, notify::RecursiveMode::Recursive) {
                Ok(()) => {
                    watched.insert(root);
                }
                Err(e) => {
                    tracing::warn!(kind = ?e.kind, "cannot watch a source directory; relying on periodic scans")
                }
            }
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("installing a SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
