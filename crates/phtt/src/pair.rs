//! OAuth device authorization grant against Purdue Hackers ID (RFC 8628).

use std::time::Duration;

use anyhow::{bail, Context, Result};
use phtt_core::consts::{CLI_CLIENT_ID, PAIR_SCOPE};
use serde::Deserialize;

use crate::api::describe;

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    pub expires_in: u64,
    #[serde(default)]
    pub interval: Option<u64>,
}

impl DeviceCode {
    pub fn link(&self) -> &str {
        self.verification_uri_complete
            .as_deref()
            .unwrap_or(&self.verification_uri)
    }
}

/// One answer of the token endpoint, as the polling loop sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    IdToken(String),
    Pending,
    SlowDown,
    Denied,
    Expired,
}

pub struct IdClient {
    http: reqwest::Client,
    base: String,
    /// Length of one protocol second. Tests shrink it so polling runs in milliseconds.
    pub second: Duration,
}

impl IdClient {
    /// `base` is the issuer, `phtt_core::consts::ID_ISSUER` unless `PHTT_ID_BASE` overrides it.
    pub fn new(http: reqwest::Client, base: &str) -> IdClient {
        IdClient {
            http,
            base: base.trim_end_matches('/').to_string(),
            second: Duration::from_secs(1),
        }
    }

    pub async fn start(&self) -> Result<DeviceCode> {
        let resp = self
            .http
            .post(format!("{}/device/code", self.base))
            .json(&serde_json::json!({ "client_id": CLI_CLIENT_ID, "scope": PAIR_SCOPE }))
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("cannot reach Purdue Hackers ID: {}", describe(&e)))?;
        let status = resp.status();
        if !status.is_success() {
            let body: serde_json::Value = resp.json().await.unwrap_or_default();
            bail!(
                "Purdue Hackers ID refused the sign-in request ({status}: {})",
                oauth_error(&body)
            );
        }
        resp.json()
            .await
            .context("unexpected response from Purdue Hackers ID")
    }

    pub async fn poll(&self, code: &DeviceCode) -> Result<Poll> {
        let resp = self
            .http
            .post(format!("{}/oauth2/token", self.base))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", code.device_code.as_str()),
                ("client_id", CLI_CLIENT_ID),
            ])
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("cannot reach Purdue Hackers ID: {}", describe(&e)))?;
        let status = resp.status();
        let body: serde_json::Value = resp.json().await.unwrap_or_default();
        if status.is_success() {
            let token = body["id_token"]
                .as_str()
                .context("Purdue Hackers ID returned no id_token")?;
            return Ok(Poll::IdToken(token.to_string()));
        }
        match oauth_error(&body).as_str() {
            "authorization_pending" => Ok(Poll::Pending),
            "slow_down" => Ok(Poll::SlowDown),
            "access_denied" => Ok(Poll::Denied),
            "expired_token" => Ok(Poll::Expired),
            other => bail!("Purdue Hackers ID sign-in failed ({status}: {other})"),
        }
    }

    /// Polls until the user approves, denies, or the code expires. Returns the ID token.
    pub async fn wait(&self, code: &DeviceCode) -> Result<String> {
        let mut interval = code.interval.unwrap_or(5).max(1);
        let deadline = tokio::time::Instant::now() + self.second * code.expires_in as u32;
        loop {
            tokio::time::sleep(self.second * interval as u32).await;
            match self.poll(code).await? {
                Poll::IdToken(token) => return Ok(token),
                Poll::Pending => {}
                Poll::SlowDown => interval += 5,
                Poll::Denied => bail!("sign-in was denied in the browser"),
                Poll::Expired => bail!("the sign-in code expired; run `phtt setup` again"),
            }
            if tokio::time::Instant::now() >= deadline {
                bail!("the sign-in code expired; run `phtt setup` again");
            }
        }
    }
}

fn oauth_error(body: &serde_json::Value) -> String {
    body["error"]
        .as_str()
        .unwrap_or("unknown_error")
        .to_string()
}
