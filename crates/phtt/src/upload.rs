//! Sends the outbox to `/api/ingest` in bounded, idempotent batches.

use std::time::Duration;

use anyhow::Context;
use phtt_core::consts::MAX_INGEST_BATCH;
use phtt_core::wire::{IngestRequest, SourceHealth};
use phtt_core::UsageRecord;

use crate::api::{Api, CallError};
use crate::store::{OutboxRow, Store};

#[derive(Debug, thiserror::Error)]
pub enum UploadError {
    #[error("this device was revoked on the server; run `phtt setup` to pair it again")]
    Revoked,
    #[error("{0}")]
    Transient(String),
    #[error("{0}")]
    Rejected(String),
    #[error(transparent)]
    Local(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flushed {
    pub records: usize,
    pub requests: usize,
}

pub struct Uploader {
    api: Api,
    token: String,
    /// Shrinks when the server answers 413, and stays small for the rest of the process.
    batch_limit: usize,
}

/// The exact request body for the next batch. `preview` prints this, so it is the single
/// place that decides what leaves the machine.
pub fn build_request(
    rows: &[OutboxRow],
    sources: Vec<SourceHealth>,
) -> anyhow::Result<IngestRequest> {
    let records = rows
        .iter()
        .map(|r| serde_json::from_str::<UsageRecord>(&r.record_json).context("corrupt outbox row"))
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(IngestRequest { records, sources })
}

impl Uploader {
    pub fn new(api: Api, token: String) -> Uploader {
        Uploader {
            api,
            token,
            batch_limit: MAX_INGEST_BATCH,
        }
    }

    pub fn batch_limit(&self) -> usize {
        self.batch_limit
    }

    /// Sends every dirty row, oldest first. `sources` rides on the first request; when there
    /// is nothing queued it is sent alone as a heartbeat.
    pub async fn flush(
        &mut self,
        store: &mut Store,
        sources: Option<Vec<SourceHealth>>,
        now_ms: i64,
    ) -> Result<Flushed, UploadError> {
        if store.revoked()? {
            return Err(UploadError::Revoked);
        }
        let mut sources = sources;
        let mut done = Flushed::default();
        loop {
            let rows = store.dirty_batch(self.batch_limit)?;
            if rows.is_empty() && sources.is_none() {
                return Ok(done);
            }
            let body = build_request(&rows, sources.take().unwrap_or_default())?;
            match self.api.ingest(&self.token, &body).await {
                Ok(()) => {
                    store.mark_clean(&rows)?;
                    store.set_last_upload_ms(now_ms)?;
                    done.records += rows.len();
                    done.requests += 1;
                }
                Err(CallError::TooLarge) if self.batch_limit > 1 => {
                    self.batch_limit /= 2;
                    sources = Some(body.sources);
                }
                Err(CallError::TooLarge) => {
                    return Err(UploadError::Rejected(
                        "the server refused even a single record as too large".into(),
                    ))
                }
                Err(CallError::Unauthorized) => {
                    store.set_revoked(true)?;
                    return Err(UploadError::Revoked);
                }
                Err(CallError::Transient(e)) => return Err(UploadError::Transient(e)),
                Err(CallError::Rejected(e)) => return Err(UploadError::Rejected(e)),
            }
        }
    }

    /// Sends source health alone, retrying transient failures. Used by `setup` to prove the
    /// server accepts this device without waiting for the whole history to upload.
    pub async fn heartbeat(
        &mut self,
        store: &Store,
        sources: Vec<SourceHealth>,
        backoff: &mut Backoff,
        attempts: u32,
    ) -> Result<(), UploadError> {
        let body = IngestRequest {
            records: Vec::new(),
            sources,
        };
        for attempt in 1..=attempts {
            match self.api.ingest(&self.token, &body).await {
                Ok(()) => return Ok(()),
                Err(CallError::Unauthorized) => {
                    store.set_revoked(true)?;
                    return Err(UploadError::Revoked);
                }
                Err(CallError::Transient(e)) if attempt < attempts => {
                    tracing::warn!(error = %e, "heartbeat failed, retrying");
                    tokio::time::sleep(backoff.next_delay()).await;
                }
                Err(CallError::Transient(e)) => return Err(UploadError::Transient(e)),
                Err(e) => return Err(UploadError::Rejected(e.to_string())),
            }
        }
        unreachable!("the last attempt always returns")
    }

    /// `flush`, retrying transient failures with backoff up to `attempts` times.
    pub async fn flush_with_retry(
        &mut self,
        store: &mut Store,
        sources: Option<Vec<SourceHealth>>,
        backoff: &mut Backoff,
        attempts: u32,
    ) -> Result<Flushed, UploadError> {
        let mut total = Flushed::default();
        for attempt in 1..=attempts {
            match self.flush(store, sources.clone(), crate::now_ms()).await {
                Ok(done) => {
                    backoff.reset();
                    total.records += done.records;
                    total.requests += done.requests;
                    return Ok(total);
                }
                Err(UploadError::Transient(e)) if attempt < attempts => {
                    let delay = backoff.next_delay();
                    tracing::warn!(error = %e, delay_ms = delay.as_millis() as u64, "upload failed, retrying");
                    tokio::time::sleep(delay).await;
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!("the last attempt always returns")
    }
}

/// Exponential backoff with jitter, between `base` and `max`.
#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    max: Duration,
    failures: u32,
}

impl Backoff {
    pub fn new(base: Duration, max: Duration) -> Backoff {
        Backoff {
            base,
            max,
            failures: 0,
        }
    }

    /// One second up to five minutes, as used by the collector.
    pub fn standard() -> Backoff {
        Backoff::new(Duration::from_secs(1), Duration::from_secs(300))
    }

    pub fn next_delay(&mut self) -> Duration {
        let ceiling = self
            .base
            .saturating_mul(1 << self.failures.min(20))
            .min(self.max);
        self.failures += 1;
        // Full range of the upper half, so many collectors restarted together spread out.
        let half = ceiling / 2;
        half + Duration::from_nanos(fastrand::u64(0..=(ceiling - half).as_nanos() as u64))
    }

    pub fn reset(&mut self) {
        self.failures = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_jittered_and_caps() {
        let mut b = Backoff::new(Duration::from_secs(1), Duration::from_secs(300));
        let delays: Vec<Duration> = (0..12).map(|_| b.next_delay()).collect();
        assert!(delays[0] >= Duration::from_millis(500) && delays[0] <= Duration::from_secs(1));
        assert!(delays[3] >= Duration::from_secs(4) && delays[3] <= Duration::from_secs(8));
        assert!(delays.iter().all(|d| *d <= Duration::from_secs(300)));
        assert!(delays[11] >= Duration::from_secs(150));
        b.reset();
        assert!(b.next_delay() <= Duration::from_secs(1));
    }
}
