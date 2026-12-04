//! What a session's and an operator's credentials are made of: random
//! bytes in base64url, kept by the store as their SHA-256, and the time
//! they are judged at.

use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

use crate::{Refusal, hex};

/// `bytes` random bytes in base64url.
pub(crate) fn fresh_token(bytes: usize) -> Result<String, Refusal> {
    let mut random = vec![0; bytes];
    getrandom::fill(&mut random).map_err(|error| Refusal::Store {
        message: format!("no random bytes: {error}"),
    })?;
    Ok(URL_SAFE_NO_PAD.encode(random))
}

/// The hash a token is kept as: its SHA-256, in hex.
pub(crate) fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Now, in milliseconds since the epoch.
pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}
