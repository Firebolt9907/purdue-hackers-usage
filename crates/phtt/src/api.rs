//! Calls to the phtt server. See `docs/api.md`.

use std::time::Duration;

use phtt_core::wire::{ApiError, IngestRequest, PairRequest, PairResponse};
use reqwest::StatusCode;

/// Result of one HTTP call to the server, sorted by what the caller should do next.
#[derive(Debug, thiserror::Error)]
pub enum CallError {
    #[error("the server rejected the device token")]
    Unauthorized,
    #[error("the batch is too large for the server")]
    TooLarge,
    /// Network failure, timeout, 429 or 5xx. Worth retrying.
    #[error("server unavailable: {0}")]
    Transient(String),
    #[error("server rejected the request: {0}")]
    Rejected(String),
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("phtt/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
        .expect("static client configuration is valid")
}

#[derive(Clone)]
pub struct Api {
    http: reqwest::Client,
    server: String,
}

impl Api {
    pub fn new(http: reqwest::Client, server: &str) -> Api {
        Api {
            http,
            server: server.trim_end_matches('/').to_string(),
        }
    }

    pub fn server(&self) -> &str {
        &self.server
    }

    pub async fn ingest(&self, token: &str, body: &IngestRequest) -> Result<(), CallError> {
        let resp = self
            .http
            .post(self.url("/api/ingest"))
            .bearer_auth(token)
            .json(body)
            .send()
            .await;
        check(resp).await.map(drop)
    }

    pub async fn ping(&self, token: &str) -> Result<(), CallError> {
        let resp = self
            .http
            .get(self.url("/api/ping"))
            .bearer_auth(token)
            .send()
            .await;
        check(resp).await.map(drop)
    }

    pub async fn revoke(&self, token: &str) -> Result<(), CallError> {
        let resp = self
            .http
            .delete(self.url("/api/device"))
            .bearer_auth(token)
            .send()
            .await;
        check(resp).await.map(drop)
    }

    pub async fn pair(&self, body: &PairRequest) -> Result<PairResponse, CallError> {
        let resp = check(
            self.http
                .post(self.url("/api/pair"))
                .json(body)
                .send()
                .await,
        )
        .await?;
        resp.json()
            .await
            .map_err(|e| CallError::Rejected(format!("unexpected pairing response ({e})")))
    }

    /// The server's clock from its `Date` header, for the clock-skew check.
    pub async fn healthz(&self) -> Result<Option<std::time::SystemTime>, CallError> {
        let resp = check(self.http.get(self.url("/healthz")).send().await).await?;
        Ok(resp
            .headers()
            .get(reqwest::header::DATE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| httpdate::parse_http_date(v).ok()))
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.server, path)
    }
}

async fn check(resp: reqwest::Result<reqwest::Response>) -> Result<reqwest::Response, CallError> {
    let resp = resp.map_err(|e| CallError::Transient(describe(&e)))?;
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let message = resp
        .json::<ApiError>()
        .await
        .map(|e| e.error)
        .unwrap_or_else(|_| status.to_string());
    Err(match status {
        StatusCode::UNAUTHORIZED => CallError::Unauthorized,
        StatusCode::PAYLOAD_TOO_LARGE => CallError::TooLarge,
        StatusCode::TOO_MANY_REQUESTS => CallError::Transient(message),
        s if s.is_server_error() => CallError::Transient(message),
        _ => CallError::Rejected(message),
    })
}

/// Short reason for logs and status lines.
pub fn describe(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "timed out".into()
    } else if e.is_connect() {
        "cannot connect".into()
    } else {
        e.to_string()
    }
}
