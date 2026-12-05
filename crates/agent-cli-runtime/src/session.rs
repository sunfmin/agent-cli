//! A tool's sessions (`agent-cli help sessions`): a user logged in by the
//! tool's own login holds a short access token, signed, which any server of
//! the tool verifies with no store but one row, and a refresh token, random,
//! kept only as its hash, which `session refresh` trades for the next pair.
//! A refresh token used twice is a stolen copy: its whole chain ends.
//! [`Sessions`] issues, refreshes and revokes them in the tool's store, and
//! [`Bearer`] is the authenticator of a server that issued them.
//!
//! The command and its answers need no store: the feature `session-command`
//! builds them alone, for a client that sends `session` commands to a
//! server. [`Sessions`] and [`Bearer`] are the feature `session`'s.

use clap::Subcommand;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{DryRun, Outcome, Undo};

#[cfg(feature = "session")]
mod issue;
#[cfg(all(feature = "session", feature = "postgres"))]
mod postgres;
#[cfg(all(feature = "session", feature = "db"))]
mod sqlite;
#[cfg(feature = "session")]
pub use issue::{Bearer, Sessions};
#[cfg(feature = "session")]
pub(crate) use issue::{STEPS, VERSION};

#[cfg(all(feature = "session", not(any(feature = "db", feature = "postgres"))))]
compile_error!("sessions are kept in the tool's store: take `db` or `postgres` beside `session`");

/// Why an issued session cannot be undone, as its answer's `irreversible`
/// says: its undo, a logout, needs its refresh token, a secret no undo line
/// carries.
pub const ISSUED_IRREVERSIBLE: &str = "a session is ended by `session logout`, which needs its refresh token: an undo line carries no secret";

/// Why ending sessions cannot be undone, as its answer's `irreversible`
/// says.
pub const ENDED_IRREVERSIBLE: &str =
    "an ended session's tokens are refused for good: its user logs in again";

/// The `session` command of a tool with `session`, and its `Request`: the
/// tool mounts it as `#[command(subcommand)] Session(SessionCommand)` and
/// hands it to [`Sessions::answer`]. `refresh` and `logout` are open to any
/// caller, the refresh token they carry their proof; who may `revoke` is the
/// tool's `handle`'s to decide.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "verb", rename_all = "snake_case")]
// A refresh token is base64url, which starts with `-` about 1 time in 64:
// `allow_hyphen_values` keeps it `--refresh`'s value, never a flag.
pub enum SessionCommand {
    /// Trades a refresh token for a new access token and refresh token.
    ///
    /// It answers `{"user", "access", "access_expires", "refresh",
    /// "refresh_expires", "changed": true, "undo": null, "irreversible"}`,
    /// times in milliseconds since the epoch. The refresh token given is used
    /// up: given again, it is a stolen copy, refused `refresh_reused`, and
    /// every token of its session, the new ones too, is refused from then
    /// on. Served, it is open: an expired access token cannot call it.
    #[command(verbatim_doc_comment)]
    Refresh {
        /// The refresh token the login or the last refresh answered.
        #[arg(long, allow_hyphen_values = true)]
        refresh: String,
    },
    /// Ends the session a refresh token belongs to: a write, irreversible.
    ///
    /// Its refresh tokens are refused from then on; its access token admits
    /// until it expires, at most its lifetime. It answers `{"ended": 1,
    /// "changed": true, "undo": null, "irreversible"}`, or `"ended": 0` and
    /// `"changed": false` for a session already ended. With `--dry-run` it
    /// answers the same and ends nothing.
    #[command(verbatim_doc_comment)]
    Logout {
        /// The session's refresh token.
        #[arg(long, allow_hyphen_values = true)]
        refresh: String,
        #[command(flatten)]
        #[serde(default, with = "flag")]
        #[schemars(with = "bool")]
        dry_run: DryRun,
    },
    /// Ends every session of a user: a write, irreversible.
    ///
    /// Every refresh token of the user is refused from then on, and every
    /// access token issued up to now, on every server sharing the store. It
    /// answers `{"ended": <sessions>, "changed": true, "undo": null,
    /// "irreversible"}`. With `--dry-run` it answers how many it would end
    /// and ends nothing.
    #[command(verbatim_doc_comment)]
    Revoke {
        /// The user's id, as the tool's login issued its sessions to.
        #[arg(long)]
        user: String,
        #[command(flatten)]
        #[serde(default, with = "flag")]
        #[schemars(with = "bool")]
        dry_run: DryRun,
    },
}

/// A session issued, by the tool's login or by `session refresh`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Issued {
    /// The user it was issued to.
    pub user: String,
    /// The access token, sent as `Authorization: Bearer <access>`.
    pub access: String,
    /// When the access token expires, in milliseconds since the epoch.
    pub access_expires: i64,
    /// The refresh token, which `session refresh` trades once for the next.
    pub refresh: String,
    /// When the refresh token expires, in milliseconds since the epoch.
    pub refresh_expires: i64,
    /// Always true: a session was issued.
    pub changed: bool,
    /// `null`: a session is not undone, it is ended.
    pub undo: Undo,
    /// Why it cannot be undone.
    pub irreversible: String,
}

/// What `session logout` and `session revoke` answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ended {
    /// How many sessions it ended, or with `--dry-run` would.
    pub ended: u64,
    /// Whether it changed the store, or with `--dry-run` would.
    pub changed: bool,
    /// `null` when it changed something: an ended session stays ended.
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
    /// Why it cannot be undone, when it changed something.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irreversible: Option<String>,
}

impl Ended {
    /// The answer to a write that ended `ended` sessions, and changed the
    /// store when `changed`.
    pub fn of(ended: u64, changed: bool) -> Ended {
        Ended {
            ended,
            changed,
            undo: if changed {
                Undo::Irreversible
            } else {
                Undo::Unchanged
            },
            irreversible: changed.then(|| ENDED_IRREVERSIBLE.to_owned()),
        }
    }
}

/// What a session command answers: the tool's `Answer` holds it as a
/// variant, ahead of any that would read its JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Reply {
    /// A session issued.
    Issued(Issued),
    /// Sessions ended.
    Ended(Ended),
}

impl Outcome for Reply {
    fn exit_code(&self) -> u8 {
        0
    }

    fn http_status(&self) -> u16 {
        200
    }
}

/// `--dry-run` in a `Request`'s JSON: `"dry_run": <bool>`.
mod flag {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::DryRun;

    pub fn serialize<S: Serializer>(flag: &DryRun, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(flag.dry_run)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DryRun, D::Error> {
        Ok(DryRun {
            dry_run: bool::deserialize(deserializer)?,
        })
    }
}
