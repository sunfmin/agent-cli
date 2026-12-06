//! What a store's changes decide (`agent-cli help database`, "Changes"):
//! what a cursor names and admits, how long changes are kept, and the
//! cursor a read of them answers. A change on the runtime's table
//! `changes` is named by its `seq`, which only grows; its cursor is that
//! seq as text, opaque to the caller.

use crate::Refusal;

/// How many days a store keeps its changes unless its config says
/// otherwise.
pub const RETENTION_DAYS: u64 = 7;

/// A day, in milliseconds: what a retention of days is counted in.
pub const DAY_MS: i64 = 86_400_000;

/// How many changes a read answers when it names no `--limit`.
pub const CHANGES_LIMIT: u32 = 100;

/// The cursor of the change whose seq is `seq`.
pub fn cursor_of(seq: i64) -> String {
    seq.to_string()
}

/// The seq a cursor names: one a read or `changes` answered, a whole
/// number from 0, else `bad_cursor`.
pub fn cursor_seq(cursor: &str) -> Result<i64, Refusal> {
    let digits = !cursor.is_empty() && cursor.bytes().all(|byte| byte.is_ascii_digit());
    match cursor.parse::<i64>() {
        Ok(seq) if digits => Ok(seq),
        _ => Err(Refusal::BadCursor {
            cursor: cursor.to_owned(),
        }),
    }
}

/// Whether the changes after `since` may be read, those through `pruned`
/// having been pruned: a cursor before it would skip what was pruned,
/// `cursor_expired`.
pub fn admitted(since: i64, pruned: i64) -> Result<(), Refusal> {
    if since < pruned {
        Err(Refusal::CursorExpired {
            cursor: cursor_of(since),
            kept: cursor_of(pruned),
        })
    } else {
        Ok(())
    }
}

/// How long changes are kept, in milliseconds: `kept` days, the store's
/// config, else [`RETENTION_DAYS`]; a number of days that is not a whole
/// one above 0, or one too large to count, is `bad_retention`.
pub fn retention_ms(kept: Option<&str>) -> Result<i64, Refusal> {
    let Some(given) = kept else {
        return Ok(days_ms(RETENTION_DAYS));
    };
    match given.parse::<u64>() {
        Ok(days) if days > 0 && days <= MAX_DAYS => Ok(days_ms(days)),
        _ => Err(Refusal::BadRetention {
            given: given.to_owned(),
        }),
    }
}

/// The most days a retention may be: some thousand years, far below where
/// its milliseconds would overflow.
const MAX_DAYS: u64 = 365_000;

/// `days` in milliseconds, at most [`MAX_DAYS`] of them.
fn days_ms(days: u64) -> i64 {
    let days = i64::try_from(days).unwrap_or(0);
    days.saturating_mul(DAY_MS)
}

/// The time before which a change is pruned, at `now`, keeping
/// `retention` milliseconds of them.
pub fn prune_before(now: i64, retention: i64) -> i64 {
    now.saturating_sub(retention)
}

/// The cursor a read of the changes after `since` answers: the seq of the
/// `last` change it read when its limit cut it (`full`), else the store's
/// last seq, `store`, which a filter by kind may have read past, or
/// `since` itself when it is past that.
pub fn cursor_after(since: i64, last: Option<i64>, full: bool, store: i64) -> i64 {
    match last {
        Some(last) if full => last,
        _ => {
            if store > since {
                store
            } else {
                since
            }
        }
    }
}
