//! A tool's sessions in its Postgres store: the session tables, and each
//! [`Ledger`] read and write on them. A transaction that reads, then
//! writes, locks the rows it reads first (`FOR UPDATE`), so servers sharing
//! the store rotate a refresh token once.

use postgres::GenericClient;

use super::issue::{Ledger, Next, Row};
use crate::{Held, Refresh, Refusal, pg::Store, refresh, store_failed as failed};

impl Ledger for Store {
    fn keep(&mut self, row: &Row<'_>, now: i64) -> Result<(), Refusal> {
        let mut transaction = self.client().transaction().map_err(failed)?;
        transaction
            .execute("DELETE FROM session_refresh WHERE expires <= $1", &[&now])
            .map_err(failed)?;
        insert(&mut transaction, row)?;
        transaction.commit().map_err(failed)
    }

    fn refresh(
        &mut self,
        hash: &str,
        next: &Next<'_>,
        now: i64,
    ) -> Result<Option<(Refresh, String)>, Refusal> {
        let mut transaction = self.client().transaction().map_err(failed)?;
        let Some(row) = transaction
            .query_opt(
                "SELECT chain, user_id, expires, used, revoked FROM session_refresh \
                 WHERE hash = $1 FOR UPDATE",
                &[&hash],
            )
            .map_err(failed)?
        else {
            return Ok(None);
        };
        let (chain, user): (String, String) = (row.get(0), row.get(1));
        let held = Held {
            expires: row.get(2),
            used: row.get(3),
            revoked: row.get(4),
        };
        let decided = refresh(held, now)?;
        match decided {
            Refresh::Rotate => {
                transaction
                    .execute(
                        "UPDATE session_refresh SET used = true WHERE hash = $1",
                        &[&hash],
                    )
                    .map_err(failed)?;
                let row = Row {
                    hash: next.hash,
                    chain: &chain,
                    user: &user,
                    expires: next.expires,
                };
                insert(&mut transaction, &row)?;
            }
            Refresh::EndChain => {
                transaction
                    .execute(
                        "UPDATE session_refresh SET revoked = true WHERE chain = $1",
                        &[&chain],
                    )
                    .map_err(failed)?;
            }
        }
        transaction.commit().map_err(failed)?;
        Ok(Some((decided, user)))
    }

    fn end(&mut self, hash: &str, dry_run: bool) -> Result<Option<bool>, Refusal> {
        let mut transaction = self.client().transaction().map_err(failed)?;
        let Some(row) = transaction
            .query_opt(
                "SELECT chain FROM session_refresh WHERE hash = $1 FOR UPDATE",
                &[&hash],
            )
            .map_err(failed)?
        else {
            return Ok(None);
        };
        let chain: String = row.get(0);
        let live: bool = transaction
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM session_refresh WHERE chain = $1 AND NOT revoked)",
                &[&chain],
            )
            .map_err(failed)?
            .get(0);
        if live && !dry_run {
            transaction
                .execute(
                    "UPDATE session_refresh SET revoked = true WHERE chain = $1",
                    &[&chain],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
        }
        Ok(Some(live))
    }

    fn revoke(&mut self, user: &str, not_before: i64, dry_run: bool) -> Result<u64, Refusal> {
        let mut transaction = self.client().transaction().map_err(failed)?;
        let live: i64 = transaction
            .query_one(
                "SELECT count(DISTINCT chain) FROM session_refresh \
                 WHERE user_id = $1 AND NOT revoked",
                &[&user],
            )
            .map_err(failed)?
            .get(0);
        if !dry_run {
            transaction
                .execute(
                    "UPDATE session_refresh SET revoked = true WHERE user_id = $1",
                    &[&user],
                )
                .map_err(failed)?;
            transaction
                .execute(
                    "INSERT INTO session_revoked (user_id, not_before) VALUES ($1, $2) \
                     ON CONFLICT (user_id) DO UPDATE SET \
                     not_before = greatest(session_revoked.not_before, excluded.not_before)",
                    &[&user, &not_before],
                )
                .map_err(failed)?;
            transaction.commit().map_err(failed)?;
        }
        Ok(u64::try_from(live).unwrap_or(0))
    }

    fn not_before(&mut self, user: &str) -> Result<Option<i64>, Refusal> {
        let row = self
            .client()
            .query_opt(
                "SELECT not_before FROM session_revoked WHERE user_id = $1",
                &[&user],
            )
            .map_err(failed)?;
        Ok(row.map(|row| row.get(0)))
    }
}

/// Keeps `row`, a refresh token's.
fn insert(client: &mut impl GenericClient, row: &Row<'_>) -> Result<(), Refusal> {
    client
        .execute(
            "INSERT INTO session_refresh (hash, chain, user_id, expires) VALUES ($1, $2, $3, $4)",
            &[&row.hash, &row.chain, &row.user, &row.expires],
        )
        .map(|_| ())
        .map_err(failed)
}
