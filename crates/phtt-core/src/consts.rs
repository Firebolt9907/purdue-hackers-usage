//! Identity-provider and deployment constants shared by the CLI and the server.

/// Purdue Hackers ID, an OpenID Connect provider (better-auth `oauth-provider`).
pub const ID_ISSUER: &str = "https://id.purduehackers.com/api/auth";
pub const ID_DEVICE_CODE_URL: &str = "https://id.purduehackers.com/api/auth/device/code";
pub const ID_TOKEN_URL: &str = "https://id.purduehackers.com/api/auth/oauth2/token";
pub const ID_AUTHORIZE_URL: &str = "https://id.purduehackers.com/api/auth/oauth2/authorize";
pub const ID_JWKS_URL: &str = "https://id.purduehackers.com/api/auth/jwks";

/// OAuth Client ID Metadata Document for the CLI (public client, device grant).
/// ID fetches this URL, so it must be served as `application/json`. GitHub Pages does.
pub const CLI_CLIENT_ID: &str =
    "https://jeffthepineapple.github.io/purdue-hackers-usage/oauth/cli.json";

/// Scopes requested for pairing. We only need to prove who the user is.
pub const PAIR_SCOPE: &str = "openid profile";

/// Server the collector reports to. Release builds set `PHTT_SERVER_URL` at compile time.
pub const DEFAULT_SERVER_URL: &str = match option_env!("PHTT_SERVER_URL") {
    Some(url) => url,
    None => "http://127.0.0.1:8787",
};

/// Prefix of device credentials issued by the server.
pub const DEVICE_TOKEN_PREFIX: &str = "phtt_dt_";

/// Largest number of records accepted in one `/api/ingest` call.
pub const MAX_INGEST_BATCH: usize = 500;
