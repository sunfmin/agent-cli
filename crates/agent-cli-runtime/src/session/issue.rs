//! Issuing, verifying, refreshing and revoking sessions: [`Sessions`], in
//! the tool's store, and [`Bearer`], the authenticator that verifies them.
//! The `session` feature's. What it decides is in the pure crate; each
//! store's SQL is a [`Ledger`] of its own, `sqlite`'s and `postgres`'s.
//!
//! An access token is `<key id>.<claims>.<signature>`: the claims
//! `{"sub", "iat", "exp"}` as JSON in base64url, the signature HMAC-SHA256
//! of the two before it, in base64url, by the key the id names. A refresh
//! token is 32 random bytes in base64url; the store holds the SHA-256 of
//! it, in hex, never the token.

#[cfg(feature = "db")]
use std::path::PathBuf;
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Ended, ISSUED_IRREVERSIBLE, Issued, Reply, SessionCommand};
use crate::{
    ACCESS_MS, KEY_MIN, REFRESH_MS, Refresh, Refusal, Refused, SESSION_OPEN, Undo, admits,
    env_name, expiry, hex, not_before, serve::Authenticator, serve::Headers, session_keys,
};

/// The key of `runtime_config` that holds the version of the session
/// tables' steps, each store's own.
pub(crate) const VERSION: &str = "session.version";

/// The runtime's own migration steps of the session tables, run after the
/// tool's on every open, in SQL both stores take. Only ever appended.
pub(crate) const STEPS: &[&str] = &["CREATE TABLE session_refresh (
        hash text PRIMARY KEY,
        chain text NOT NULL,
        user_id text NOT NULL,
        expires bigint NOT NULL,
        used boolean NOT NULL DEFAULT false,
        revoked boolean NOT NULL DEFAULT false
    );
    CREATE INDEX session_refresh_chain ON session_refresh (chain);
    CREATE INDEX session_refresh_user ON session_refresh (user_id);
    CREATE INDEX session_refresh_expires ON session_refresh (expires);
    CREATE TABLE session_revoked (
        user_id text PRIMARY KEY,
        not_before bigint NOT NULL
    );"];

/// The session tables of one open store: each method one statement, or one
/// transaction that locks the rows it reads before it writes, so servers
/// sharing the store refresh a token once. What is written is decided by
/// its caller, the same for every store.
pub(super) trait Ledger {
    /// Keeps `row`, a refresh token's, and drops the rows expired at `now`.
    fn keep(&mut self, row: &Row<'_>, now: i64) -> Result<(), Refusal>;
    /// In one transaction: the row of the refresh token whose hash is
    /// `hash`, locked, then what [`crate::refresh`] decides of it at `now`: on
    /// [`Refresh::Rotate`] the row is marked used and `next` kept, on its
    /// chain and user; on [`Refresh::EndChain`] its chain is ended. What it
    /// decided, and the token's user; none when no row has it.
    fn refresh(
        &mut self,
        hash: &str,
        next: &Next<'_>,
        now: i64,
    ) -> Result<Option<(Refresh, String)>, Refusal>;
    /// Ends the chain of the refresh token whose hash is `hash`, unless
    /// `dry_run`: none when no row has it, else whether it was still live.
    fn end(&mut self, hash: &str, dry_run: bool) -> Result<Option<bool>, Refusal>;
    /// In one transaction: ends every chain of `user`, and keeps
    /// `not_before` as its user's, unless `dry_run`: how many chains were
    /// live.
    fn revoke(&mut self, user: &str, not_before: i64, dry_run: bool) -> Result<u64, Refusal>;
    /// The `not_before` of `user`, none when it was never revoked.
    fn not_before(&mut self, user: &str) -> Result<Option<i64>, Refusal>;
}

/// A refresh token's row, as it is first kept.
pub(super) struct Row<'a> {
    pub hash: &'a str,
    pub chain: &'a str,
    pub user: &'a str,
    pub expires: i64,
}

/// The next refresh token of a chain, kept by a rotation.
pub(super) struct Next<'a> {
    pub hash: &'a str,
    pub expires: i64,
}

/// Where the store is.
#[derive(Clone, Debug)]
enum Place {
    #[cfg(feature = "db")]
    Sqlite(PathBuf),
    #[cfg(feature = "postgres")]
    Postgres(String),
}

/// One signing key: its id and its bytes.
#[derive(Clone)]
struct Key {
    id: String,
    bytes: Vec<u8>,
}

/// A tool's sessions, in its store: what its login issues, its `session`
/// command answers, and its [`Bearer`] verifies. Clone it to each server
/// thread: it holds where the store is and the keys, never a connection.
#[derive(Clone)]
pub struct Sessions {
    name: String,
    place: Place,
    steps: &'static [&'static str],
    /// The first signs; every one verifies.
    keys: Vec<Key>,
    access_ms: i64,
    refresh_ms: i64,
}

/// An access token's claims.
#[derive(Serialize, Deserialize)]
struct Claims {
    /// The user.
    sub: String,
    /// When it was issued, in milliseconds since the epoch.
    iat: i64,
    /// When it expires.
    exp: i64,
}

impl Sessions {
    /// Tool `name`'s sessions in its SQLite store, found as
    /// [`crate::db::Store::open`] finds it from `db` and migrated by
    /// `steps`, then by the session tables' own steps; signed with the
    /// `keys` given, else those in `<NAME>_SESSION_KEYS`: `<id>=<key>`,
    /// comma-separated, each key base64 of at least 32 bytes, the first the
    /// one that signs (`no_session_keys` without any).
    #[cfg(feature = "db")]
    pub fn new(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
        keys: Option<&str>,
    ) -> Result<Sessions, Refusal> {
        let place = Place::Sqlite(crate::db::Store::path(name, db)?);
        Sessions::at(name, place, steps, keys)
    }

    /// Tool `name`'s sessions in its Postgres store, at the connection
    /// string [`crate::pg::Store::url`] finds from `db`, otherwise as
    /// [`Sessions::new`]: every server sharing the store verifies and
    /// refreshes the sessions any of them issued.
    #[cfg(feature = "postgres")]
    pub fn postgres(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
        keys: Option<&str>,
    ) -> Result<Sessions, Refusal> {
        let place = Place::Postgres(crate::pg::Store::url(name, db)?);
        Sessions::at(name, place, steps, keys)
    }

    fn at(
        name: &str,
        place: Place,
        steps: &'static [&'static str],
        given: Option<&str>,
    ) -> Result<Sessions, Refusal> {
        let env = env_name(name, "SESSION_KEYS");
        let read = std::env::var(&env).ok();
        Ok(Sessions {
            name: name.to_owned(),
            place,
            steps,
            keys: keys(&env, given.or(read.as_deref()))?,
            access_ms: ACCESS_MS,
            refresh_ms: REFRESH_MS,
        })
    }

    /// The same sessions, an access token admitting for `access` and a
    /// refresh token usable for `refresh` (15 minutes and 30 days unless it
    /// says). An access token's lifetime bounds how long a revoked one is
    /// admitted by a server that cannot reach the store.
    pub fn lasting(mut self, access: Duration, refresh: Duration) -> Sessions {
        let ms = |duration: Duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX);
        self.access_ms = ms(access);
        self.refresh_ms = ms(refresh);
        self
    }

    /// Issues a session to `user`, whom the tool's login has just
    /// verified: a new chain, its first refresh token kept as its hash.
    pub fn issue(&self, user: &str) -> Result<Issued, Refusal> {
        let now = now();
        let (refresh, hash) = fresh_refresh()?;
        let chain = fresh_token(16)?;
        let row = Row {
            hash: &hash,
            chain: &chain,
            user,
            expires: expiry(now, self.refresh_ms),
        };
        self.store()?.keep(&row, now)?;
        Ok(self.issued(user, refresh, row.expires, now))
    }

    /// Answers a `session` command: a refresh, a logout or a revoke, the
    /// refusal of each as the tool's `Answer`.
    pub fn answer<A: From<Reply> + From<Refused>>(&self, command: SessionCommand) -> A {
        let answered = match command {
            SessionCommand::Refresh { refresh } => self.refresh(&refresh).map(Reply::Issued),
            SessionCommand::Logout { refresh, dry_run } => {
                self.logout(&refresh, dry_run.dry_run).map(Reply::Ended)
            }
            SessionCommand::Revoke { user, dry_run } => {
                self.revoke(&user, dry_run.dry_run).map(Reply::Ended)
            }
        };
        match answered {
            Ok(reply) => A::from(reply),
            Err(refusal) => A::from(Refused::from(refusal)),
        }
    }

    /// Trades `token`, a refresh token, for the next session of its chain;
    /// a token used before ends its chain, `refresh_reused`.
    pub fn refresh(&self, token: &str) -> Result<Issued, Refusal> {
        let now = now();
        let (next, next_hash) = fresh_refresh()?;
        let following = Next {
            hash: &next_hash,
            expires: expiry(now, self.refresh_ms),
        };
        match self.store()?.refresh(&hash(token), &following, now)? {
            Some((Refresh::Rotate, user)) => Ok(self.issued(&user, next, following.expires, now)),
            Some((Refresh::EndChain, _)) => Err(Refusal::RefreshReused),
            None => Err(unknown_refresh()),
        }
    }

    /// Ends the session `token`, a refresh token, belongs to, unless
    /// `dry_run`; `bad_credential` for a token no session has.
    pub fn logout(&self, token: &str, dry_run: bool) -> Result<Ended, Refusal> {
        match self.store()?.end(&hash(token), dry_run)? {
            None => Err(unknown_refresh()),
            Some(live) => Ok(Ended::of(u64::from(live), live)),
        }
    }

    /// Ends every session of `user`, unless `dry_run`: its refresh tokens
    /// and every access token issued up to now.
    pub fn revoke(&self, user: &str, dry_run: bool) -> Result<Ended, Refusal> {
        let ended = self.store()?.revoke(user, not_before(now()), dry_run)?;
        // The user's not-before moves, so a revoke always changes the store.
        Ok(Ended::of(ended, true))
    }

    /// The user `token`, an access token, was issued to, if it admits now:
    /// signed by one of the keys, not expired, and not issued before its
    /// user's last revoke, which is read from the store.
    pub fn verify(&self, token: &str) -> Result<String, Refusal> {
        let bad = |message: &str| Refusal::BadCredential {
            message: message.to_owned(),
        };
        let mut parts = token.split('.');
        let (Some(id), Some(claims), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad("the access token is not `<key>.<claims>.<signature>`"));
        };
        let key =
            self.keys.iter().find(|key| key.id == id).ok_or_else(|| {
                bad("the access token was signed by a key this server does not have")
            })?;
        let signature = URL_SAFE_NO_PAD
            .decode(signature)
            .map_err(|_| bad("the access token's signature is not base64url"))?;
        mac(&key.bytes, id, claims)
            .verify_slice(&signature)
            .map_err(|_| bad("the access token's signature does not hold"))?;
        let claims: Claims = URL_SAFE_NO_PAD
            .decode(claims)
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .ok_or_else(|| bad("the access token's claims are not its claims"))?;
        let now = now();
        admits(claims.iat, claims.exp, now, None)?;
        let not_before = self.store()?.not_before(&claims.sub)?;
        admits(claims.iat, claims.exp, now, not_before)?;
        Ok(claims.sub)
    }

    /// The authenticator of a server that issued these sessions: a caller
    /// is the user its access token names, and the commands at `open`
    /// besides `session refresh` and `session logout` are any caller's.
    pub fn bearer(self, open: &[&'static str]) -> Bearer {
        let mut paths: Vec<&'static str> = SESSION_OPEN.to_vec();
        paths.extend(open.iter().filter(|path| !SESSION_OPEN.contains(path)));
        Bearer {
            sessions: self,
            open: paths,
        }
    }

    /// The answer issuing a session to `user` at `now`, its refresh token
    /// `refresh` expiring at `refresh_expires`.
    fn issued(&self, user: &str, refresh: String, refresh_expires: i64, now: i64) -> Issued {
        let access_expires = expiry(now, self.access_ms);
        Issued {
            user: user.to_owned(),
            access: self.sign(user, now, access_expires),
            access_expires,
            refresh,
            refresh_expires,
            changed: true,
            undo: Undo::Irreversible,
            irreversible: ISSUED_IRREVERSIBLE.to_owned(),
        }
    }

    /// An access token for `user`, issued at `iat`, expiring at `exp`,
    /// signed by the first key.
    fn sign(&self, user: &str, iat: i64, exp: i64) -> String {
        let key = &self.keys[0];
        let claims = Claims {
            sub: user.to_owned(),
            iat,
            exp,
        };
        let json = serde_json::to_vec(&claims).unwrap_or_default();
        let claims = URL_SAFE_NO_PAD.encode(json);
        let signature = mac(&key.bytes, &key.id, &claims).finalize().into_bytes();
        format!("{}.{claims}.{}", key.id, URL_SAFE_NO_PAD.encode(signature))
    }

    /// Its store, open: one connection, held for one read or write.
    fn store(&self) -> Result<Box<dyn Ledger>, Refusal> {
        Ok(match &self.place {
            #[cfg(feature = "db")]
            Place::Sqlite(path) => {
                Box::new(crate::db::Store::open(&self.name, Some(path), self.steps)?)
            }
            #[cfg(feature = "postgres")]
            Place::Postgres(url) => Box::new(crate::pg::Store::open(
                &self.name,
                Some(Path::new(url)),
                self.steps,
            )?),
        })
    }
}

/// The authenticator of a server whose tool issues [`Sessions`]: a caller
/// is `Some(user)`, the user its `Authorization: Bearer <access>` names; a
/// caller of an open command is `None`.
#[derive(Clone)]
pub struct Bearer {
    sessions: Sessions,
    open: Vec<&'static str>,
}

impl Authenticator for Bearer {
    type Identity = Option<String>;

    fn open(&self) -> &[&str] {
        &self.open
    }

    fn anyone(&self) -> Option<String> {
        None
    }

    fn authenticate(&self, headers: &Headers<'_>) -> Result<Option<String>, Refusal> {
        let token = headers.bearer().ok_or(Refusal::NoCredential)?;
        self.sessions.verify(token).map(Some)
    }
}

/// The refusal of a refresh token no session has.
fn unknown_refresh() -> Refusal {
    Refusal::BadCredential {
        message: String::from("no session has this refresh token"),
    }
}

/// The keys `given` in `env`: each id and its decoded bytes.
fn keys(env: &str, given: Option<&str>) -> Result<Vec<Key>, Refusal> {
    session_keys(env, given)?
        .into_iter()
        .map(|(id, key)| {
            let bad = |message: String| Refusal::BadSessionKeys {
                env: env.to_owned(),
                message,
            };
            let bytes = STANDARD
                .decode(key)
                .map_err(|error| bad(format!("the key `{id}` is not base64: {error}")))?;
            if bytes.len() < KEY_MIN {
                return Err(bad(format!(
                    "the key `{id}` is {} bytes, under {KEY_MIN}",
                    bytes.len()
                )));
            }
            Ok(Key {
                id: id.to_owned(),
                bytes,
            })
        })
        .collect()
}

/// The MAC of an access token's `id` and `claims` under `key`.
fn mac(key: &[u8], id: &str, claims: &str) -> Hmac<Sha256> {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(key).expect("HMAC takes any key");
    mac.update(id.as_bytes());
    mac.update(b".");
    mac.update(claims.as_bytes());
    mac
}

/// A new refresh token and its hash.
fn fresh_refresh() -> Result<(String, String), Refusal> {
    let token = fresh_token(32)?;
    let hash = hash(&token);
    Ok((token, hash))
}

/// `bytes` random bytes in base64url.
fn fresh_token(bytes: usize) -> Result<String, Refusal> {
    let mut random = vec![0; bytes];
    getrandom::fill(&mut random).map_err(|error| Refusal::Store {
        message: format!("no random bytes: {error}"),
    })?;
    Ok(URL_SAFE_NO_PAD.encode(random))
}

/// The hash a refresh token is kept as: its SHA-256, in hex.
fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// Now, in milliseconds since the epoch.
fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}
