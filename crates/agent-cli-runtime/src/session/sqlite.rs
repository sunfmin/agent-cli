//! A tool's sessions in its SQLite store: the session tables, and each
//! [`Ledger`] read and write on them. A transaction that reads, then
//! writes, is immediate: it holds the store's one write lock from its first
//! read.

use rusqlite::{OptionalExtension, TransactionBehavior};

use super::issue::{Ledger, Next, Row};
use crate::{
    Held, Refresh, Refusal,
    db::{Store, failed},
};

/// The runtime's own migration steps, run after the tool's on every open.
/// Only ever appended.
pub(crate) const STEPS: &[&str] = &["CREATE TABLE session_refresh (
        hash TEXT PRIMARY KEY,
        chain TEXT NOT NULL,
        user_id TEXT NOT NULL,
        expires INTEGER NOT NULL,
        used INTEGER NOT NULL DEFAULT 0,
        revoked INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX session_refresh_chain ON session_refresh (chain);
    CREATE INDEX session_refresh_user ON session_refresh (user_id);
    CREATE INDEX session_refresh_expires ON session_refresh (expires);
    CREATE TABLE session_revoked (
        user_id TEXT PRIMARY KEY,
        not_before INTEGER NOT NULL
    );"];

impl Ledger for Store {
    fn keep(&mut self, row: &Row<'_>, now: i64) -> Result<(), Refusal> {
        let transaction = self
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        transaction
            .execute("DELETE FROM session_refresh WHERE expires <= ?1", [now])
            .map_err(failed)?;
        transaction
            .execute(
                "INSERT INTO session_refresh (hash, chain, user_id, expires) \
                 VALUES (?1, ?2, ?3, ?4)",
                (row.hash, row.chain, row.user, row.expires),
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)
    }

    fn refresh(
        &mut self,
        hash: &str,
        next: &Next<'_>,
        decide: &dyn Fn(Held) -> Result<Refresh, Refusal>,
    ) -> Result<Option<(Refresh, String)>, Refusal> {
        let transaction = self
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let found: Option<(String, String, Held)> = transaction
            .query_row(
                "SELECT chain, user_id, expires, used, revoked FROM session_refresh \
                 WHERE hash = ?1",
                [hash],
                |row| {
                    let held = Held {
                        expires: row.get(2)?,
                        used: row.get(3)?,
                        revoked: row.get(4)?,
                    };
                    Ok((row.get(0)?, row.get(1)?, held))
                },
            )
            .optional()
            .map_err(failed)?;
        let Some((chain, user, held)) = found else {
            return Ok(None);
        };
        let decided = decide(held)?;
        match decided {
            Refresh::Rotate => {
                transaction
                    .execute(
                        "UPDATE session_refresh SET used = 1 WHERE hash = ?1",
                        [hash],
                    )
                    .map_err(failed)?;
                transaction
                    .execute(
                        "INSERT INTO session_refresh (hash, chain, user_id, expires) \
                         VALUES (?1, ?2, ?3, ?4)",
                        (next.hash, &chain, &user, next.expires),
                    )
                    .map_err(failed)?;
            }
            Refresh::EndChain => {
                transaction
                    .execute(
                        "UPDATE session_refresh SET revoked = 1 WHERE chain = ?1",
                        [&chain],
                    )
                    .map_err(failed)?;
            }
        }
        transaction.commit().map_err(failed)?;
        Ok(Some((decided, user)))
    }

    fn end(&mut self, hash: &str, dry_run: bool) -> Result<Option<bool>, Refusal> {
        let transaction = self
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let chain: Option<String> = transaction
            .query_row(
                "SELECT chain FROM session_refresh WHERE hash = ?1",
                [hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        let Some(chain) = chain else {
            return Ok(None);
        };
        let live: bool = transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM session_refresh WHERE chain = ?1 AND revoked = 0)",
                [&chain],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if live && !dry_run {
            transaction
                .execute(
                    "UPDATE session_refresh SET revoked = 1 WHERE chain = ?1",
                    [&chain],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
        }
        Ok(Some(live))
    }

    fn revoke(&mut self, user: &str, not_before: i64, dry_run: bool) -> Result<u64, Refusal> {
        let transaction = self
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let live: i64 = transaction
            .query_row(
                "SELECT count(DISTINCT chain) FROM session_refresh \
                 WHERE user_id = ?1 AND revoked = 0",
                [user],
                |row| row.get(0),
            )
            .map_err(failed)?;
        if !dry_run {
            transaction
                .execute(
                    "UPDATE session_refresh SET revoked = 1 WHERE user_id = ?1",
                    [user],
                )
                .map_err(failed)?;
            transaction
                .execute(
                    "INSERT INTO session_revoked (user_id, not_before) VALUES (?1, ?2) \
                     ON CONFLICT (user_id) DO UPDATE SET \
                     not_before = max(not_before, excluded.not_before)",
                    (user, not_before),
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
        }
        Ok(u64::try_from(live).unwrap_or(0))
    }

    fn not_before(&mut self, user: &str) -> Result<Option<i64>, Refusal> {
        self.connection()
            .query_row(
                "SELECT not_before FROM session_revoked WHERE user_id = ?1",
                [user],
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)
    }
}
