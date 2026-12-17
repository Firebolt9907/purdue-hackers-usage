use std::sync::RwLock;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

use crate::error::ApiError;
use crate::now_ms;

/// Unknown `kid` values trigger a refetch at most this often, so forged kids cannot hammer ID.
const MIN_REFETCH: Duration = Duration::from_secs(30);
/// Known keys are refreshed this often so keys ID retires stop verifying.
const MAX_KEY_AGE: Duration = Duration::from_secs(3600);
const CLOCK_SKEW_S: i64 = 60;

/// Verifies ID tokens issued by Purdue Hackers ID: EdDSA over Ed25519 keys from the issuer JWKS.
pub struct IdVerifier {
    issuer: String,
    jwks_url: String,
    http: reqwest::Client,
    keys: RwLock<Vec<Key>>,
    /// Serializes JWKS fetches and records when the last one happened.
    fetched: tokio::sync::Mutex<Option<Instant>>,
}

#[derive(Clone)]
struct Key {
    kid: Option<String>,
    key: VerifyingKey,
}

/// The claims the server keeps. Email and the rest are never read.
#[derive(Debug, Clone, PartialEq)]
pub struct IdClaims {
    pub sub: String,
    pub name: String,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    #[serde(default)]
    kid: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    fn contains(&self, want: &str) -> bool {
        match self {
            Audience::One(a) => a == want,
            Audience::Many(all) => all.iter().any(|a| a == want),
        }
    }
}

#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: Audience,
    exp: i64,
    #[serde(default)]
    iat: Option<i64>,
    #[serde(default)]
    nbf: Option<i64>,
    #[serde(default)]
    nonce: Option<String>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    kty: String,
    #[serde(default)]
    crv: Option<String>,
    #[serde(default)]
    x: Option<String>,
    #[serde(default)]
    kid: Option<String>,
    #[serde(default, rename = "use")]
    use_: Option<String>,
}

fn reject(message: &str) -> ApiError {
    ApiError::unauthorized(format!("invalid id_token: {message}"))
}

impl IdVerifier {
    pub fn new(issuer: &str, http: reqwest::Client) -> IdVerifier {
        IdVerifier {
            issuer: issuer.to_string(),
            jwks_url: format!("{issuer}/jwks"),
            http,
            keys: RwLock::new(Vec::new()),
            fetched: tokio::sync::Mutex::new(None),
        }
    }

    /// Checks signature, `iss`, `aud`, `exp`, `iat`, and (when given) `nonce`.
    pub async fn verify(
        &self,
        token: &str,
        audience: &str,
        nonce: Option<&str>,
    ) -> Result<IdClaims, ApiError> {
        let mut parts = token.split('.');
        let (Some(h64), Some(p64), Some(s64), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(reject("not a compact JWS"));
        };
        let header: Header = decode_json(h64).ok_or_else(|| reject("bad header"))?;
        if header.alg != "EdDSA" {
            return Err(reject("unsupported alg"));
        }
        let sig = URL_SAFE_NO_PAD
            .decode(s64)
            .ok()
            .and_then(|b| Signature::from_slice(&b).ok());
        let sig = sig.ok_or_else(|| reject("bad signature encoding"))?;

        let keys = self.keys_for(header.kid.as_deref()).await?;
        if keys.is_empty() {
            return Err(reject("unknown signing key"));
        }
        let signed = &token.as_bytes()[..h64.len() + 1 + p64.len()];
        if !keys.iter().any(|k| k.verify_strict(signed, &sig).is_ok()) {
            return Err(reject("signature does not verify"));
        }

        let claims: Claims = decode_json(p64).ok_or_else(|| reject("bad claims"))?;
        let now = now_ms() / 1000;
        if claims.iss != self.issuer {
            return Err(reject("wrong issuer"));
        }
        if !claims.aud.contains(audience) {
            return Err(reject("wrong audience"));
        }
        if claims.exp + CLOCK_SKEW_S <= now {
            return Err(reject("expired"));
        }
        if claims.iat.is_some_and(|iat| iat > now + CLOCK_SKEW_S)
            || claims.nbf.is_some_and(|nbf| nbf > now + CLOCK_SKEW_S)
        {
            return Err(reject("issued in the future"));
        }
        if let Some(want) = nonce {
            if !claims
                .nonce
                .as_deref()
                .is_some_and(|got| crate::tokens::ct_eq(got, want))
            {
                return Err(reject("nonce mismatch"));
            }
        }
        if claims.sub.is_empty() {
            return Err(reject("missing sub"));
        }
        Ok(IdClaims {
            sub: claims.sub,
            name: claims.name.unwrap_or_default(),
        })
    }

    async fn keys_for(&self, kid: Option<&str>) -> Result<Vec<VerifyingKey>, ApiError> {
        let stale = self
            .fetched
            .lock()
            .await
            .is_none_or(|at| at.elapsed() > MAX_KEY_AGE);
        if stale {
            self.refresh(Duration::ZERO).await?;
        }
        let found = self.matching(kid);
        if !found.is_empty() {
            return Ok(found);
        }
        self.refresh(MIN_REFETCH).await?;
        Ok(self.matching(kid))
    }

    fn matching(&self, kid: Option<&str>) -> Vec<VerifyingKey> {
        let keys = self.keys.read().unwrap_or_else(|p| p.into_inner());
        keys.iter()
            .filter(|k| kid.is_none() || k.kid.as_deref() == kid)
            .map(|k| k.key)
            .collect()
    }

    /// Refetches the JWKS unless one was fetched less than `min_gap` ago.
    async fn refresh(&self, min_gap: Duration) -> Result<(), ApiError> {
        let mut fetched = self.fetched.lock().await;
        if fetched.is_some_and(|at| at.elapsed() < min_gap) {
            return Ok(());
        }
        match self.fetch().await {
            Ok(keys) => {
                *self.keys.write().unwrap_or_else(|p| p.into_inner()) = keys;
                *fetched = Some(Instant::now());
                Ok(())
            }
            Err(e) => {
                tracing::warn!(error = %e, "fetching ID JWKS failed");
                if self
                    .keys
                    .read()
                    .unwrap_or_else(|p| p.into_inner())
                    .is_empty()
                {
                    Err(ApiError::new(
                        StatusCode::BAD_GATEWAY,
                        "identity provider unavailable",
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    async fn fetch(&self) -> anyhow::Result<Vec<Key>> {
        let jwks: Jwks = self
            .http
            .get(&self.jwks_url)
            .timeout(Duration::from_secs(10))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(jwks
            .keys
            .into_iter()
            .filter(|k| {
                k.kty == "OKP"
                    && k.crv.as_deref() == Some("Ed25519")
                    && k.use_.as_deref().is_none_or(|u| u == "sig")
            })
            .filter_map(|k| {
                let x: [u8; 32] = URL_SAFE_NO_PAD.decode(k.x?).ok()?.try_into().ok()?;
                Some(Key {
                    kid: k.kid,
                    key: VerifyingKey::from_bytes(&x).ok()?,
                })
            })
            .collect())
    }
}

fn decode_json<T: serde::de::DeserializeOwned>(b64: &str) -> Option<T> {
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(b64).ok()?).ok()
}
