//! What a tool's sessions decide (`agent-cli help sessions`): whether an
//! access token still admits its caller, what a refresh does with the row
//! the store holds of its token, and which signing keys a tool was given.

use crate::Refusal;

/// How long an access token admits its caller unless the tool says, in
/// milliseconds: 15 minutes, the bound of a revoke that reaches no store.
pub const ACCESS_MS: i64 = 15 * 60 * 1000;

/// How long a refresh token may be used unless the tool says, in
/// milliseconds: 30 days.
pub const REFRESH_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// The fewest bytes a signing key may be: HMAC-SHA256's own output.
pub const KEY_MIN: usize = 32;

/// The commands of `session` any caller may call, unauthenticated: a
/// refresh and a logout each carry the refresh token that proves them, and
/// an access token may have expired by then.
pub const SESSION_OPEN: [&str; 2] = ["/session/refresh", "/session/logout"];

/// Whether an access token issued at `issued` and expiring at `expires`
/// admits its caller at `now`, every time in milliseconds since the epoch:
/// not once it expired (`credential_expired`), nor when its user's sessions
/// were revoked after it was issued, `not_before` the time of the last
/// revoke (`bad_credential`).
pub fn admits(issued: i64, expires: i64, now: i64, not_before: Option<i64>) -> Result<(), Refusal> {
    if now >= expires {
        return Err(Refusal::CredentialExpired {
            message: format!("the access token expired at {expires} ms; now is {now} ms"),
        });
    }
    match not_before {
        Some(not_before) if issued < not_before => Err(Refusal::BadCredential {
            message: String::from("the access token's sessions were revoked after it was issued"),
        }),
        _ => Ok(()),
    }
}

/// What the store holds of a refresh token, found by its hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// When it stops being usable, in milliseconds since the epoch.
    pub expires: i64,
    /// Whether a refresh already used it, rotating it to the next.
    pub used: bool,
    /// Whether its chain was ended: by a logout, a revoke or a replay.
    pub revoked: bool,
}

/// What a refresh does with the token it was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refresh {
    /// Marks it used and issues the next token of its chain.
    Rotate,
    /// It was used before: someone else holds a copy. Ends its whole chain,
    /// then refuses `refresh_reused`.
    EndChain,
}

/// What a refresh at `now` does with the token whose row is `held`: one
/// revoked or expired is refused, `bad_credential` or `credential_expired`;
/// one used before is a replay, which ends its chain however old it is, a
/// stolen copy being as likely to come late; else it is rotated.
pub fn refresh(held: Held, now: i64) -> Result<Refresh, Refusal> {
    if held.revoked {
        return Err(Refusal::BadCredential {
            message: String::from("the refresh token's session was ended"),
        });
    }
    if held.used {
        return Ok(Refresh::EndChain);
    }
    if now >= held.expires {
        return Err(Refusal::CredentialExpired {
            message: format!("the refresh token expired at {} ms", held.expires),
        });
    }
    Ok(Refresh::Rotate)
}

/// The signing keys `given` in `env`, `<id>=<key>` comma-separated, each
/// key in base64: each id and its encoded key, in order, the first the one
/// that signs and the others only verifying, so a key is rotated by putting
/// the new one first and dropping the old once the tokens it signed have
/// expired. An id is letters, digits, `-` and `_`, each once; no keys at
/// all is `no_session_keys`, a malformed list `bad_session_keys`.
pub fn session_keys<'a>(
    env: &str,
    given: Option<&'a str>,
) -> Result<Vec<(&'a str, &'a str)>, Refusal> {
    let bad = |message: String| Refusal::BadSessionKeys {
        env: env.to_owned(),
        message,
    };
    let given = given.unwrap_or_default().trim();
    if given.is_empty() {
        return Err(Refusal::NoSessionKeys {
            env: env.to_owned(),
        });
    }
    let mut keys: Vec<(&str, &str)> = Vec::new();
    for pair in given.split(',') {
        let Some((id, key)) = pair.trim().split_once('=') else {
            return Err(bad(format!("`{pair}` is not `<id>=<key>`")));
        };
        if !is_key_id(id) {
            return Err(bad(format!(
                "`{id}` is not a key id: letters, digits, `-` and `_`"
            )));
        }
        if keys.iter().any(|(seen, _)| *seen == id) {
            return Err(bad(format!("the key id `{id}` is given twice")));
        }
        keys.push((id, key));
    }
    Ok(keys)
}

/// Whether `id` may name a signing key: one or more ASCII letters, digits,
/// `-` and `_`, so it stands in a token between dots.
pub fn is_key_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// The time a revoke at `now` writes as its user's `not_before`: one past
/// it, so a token issued in the revoke's own millisecond is revoked too.
pub fn not_before(now: i64) -> i64 {
    now.saturating_add(1)
}

/// When something issued at `now` that lasts `lasting` milliseconds stops.
pub fn expiry(now: i64, lasting: i64) -> i64 {
    now.saturating_add(lasting)
}
