use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use phtt_core::consts::DEVICE_TOKEN_PREFIX;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

pub const SESSION_TOKEN_PREFIX: &str = "phtt_st_";

pub fn random_b64(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("operating system random source failed");
    URL_SAFE_NO_PAD.encode(buf)
}

pub fn new_device_token() -> String {
    format!("{DEVICE_TOKEN_PREFIX}{}", random_b64(32))
}

pub fn new_session_token() -> String {
    format!("{SESSION_TOKEN_PREFIX}{}", random_b64(32))
}

pub fn new_device_id() -> String {
    format!("dev_{}", random_b64(12))
}

/// Hex SHA-256. Tokens are looked up by this digest, so lookup timing reveals nothing usable
/// about the token itself.
pub fn hash_token(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 15) as usize] as char);
    }
    out
}

/// Value of cookie `name` from a `Cookie` request header.
pub fn cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header.split(';').find_map(|pair| {
        let (k, v) = pair.trim().split_once('=')?;
        (k == name).then_some(v)
    })
}

/// A `Set-Cookie` value. `max_age_s == 0` deletes the cookie.
pub fn set_cookie(name: &str, value: &str, path: &str, max_age_s: i64, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{name}={value}; Path={path}; Max-Age={max_age_s}; HttpOnly; SameSite=Lax{secure}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_have_prefix_and_enough_entropy() {
        let t = new_device_token();
        assert!(t.starts_with("phtt_dt_"));
        assert_eq!(t.len(), "phtt_dt_".len() + 43);
        assert_ne!(t, new_device_token());
        assert_eq!(hash_token(&t).len(), 64);
    }

    #[test]
    fn pkce_matches_rfc7636_example() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn cookie_lookup_matches_whole_names() {
        let h = "a=1; phtt_session_x=2; phtt_session=3";
        assert_eq!(cookie(h, "phtt_session"), Some("3"));
        assert_eq!(cookie(h, "b"), None);
    }
}
