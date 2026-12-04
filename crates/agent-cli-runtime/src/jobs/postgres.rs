//! A tool's jobs in its Postgres store, which the runners of many servers
//! share: the job tables, and each [`Queue`] read and write on them. A
//! transaction that reads, then writes, first takes the job table in
//! `SHARE ROW EXCLUSIVE` mode, which only one holds at a time and every
//! other write to the table waits for (`help database`), so two runners
//! never decide from the same read: one job is taken by one runner, and the
//! cap holds across every server.

use postgres::Transaction;

use super::run::{CAP, Change, Claim, Queue, Row, Stored, still_runs, to_take};
use crate::{
    Refusal,
    pg::{Store, config, set_config},
    store_failed as failed,
};

/// The runtime's own migration steps on Postgres, run after the tool's on
/// every open: the same tables as SQLite's. Only ever appended.
pub(crate) const STEPS: &[&str] = &["CREATE TABLE job (
        id bigserial PRIMARY KEY,
        command text NOT NULL,
        request text NOT NULL,
        status text NOT NULL,
        attempt bigint NOT NULL DEFAULT 0,
        runner bigint,
        lease_until bigint,
        cancel boolean NOT NULL DEFAULT false,
        answer text,
        created bigint NOT NULL,
        started bigint,
        ended bigint
    );
    CREATE TABLE job_step (
        job bigint NOT NULL,
        step bigint NOT NULL,
        output text,
        PRIMARY KEY (job, step)
    );
    CREATE TABLE job_event (
        id bigserial PRIMARY KEY,
        job bigint NOT NULL,
        line text NOT NULL
    );
    CREATE INDEX job_event_job ON job_event (job, id);"];

impl Queue for Store {
    fn set_config(&mut self, key: &str, value: &str) -> Result<(), Refusal> {
        set_config(self.client(), key, value)
    }

    fn queue(&mut self, command: &str, request: &str, created: i64) -> Result<i64, Refusal> {
        self.client()
            .query_one(
                "INSERT INTO job (command, request, status, created) \
                 VALUES ($1, $2, 'queued', $3) RETURNING id",
                &[&command, &request, &created],
            )
            .map(|row| row.get(0))
            .map_err(failed)
    }

    fn events(&mut self, job: i64, after: i64) -> Result<Vec<(i64, String)>, Refusal> {
        let rows = self
            .client()
            .query(
                "SELECT id, line FROM job_event WHERE job = $1 AND id > $2 ORDER BY id",
                &[&job, &after],
            )
            .map_err(failed)?;
        Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
    }

    fn change(
        &mut self,
        job: i64,
        decide: &mut dyn FnMut(Option<Stored>) -> Result<Change, Refusal>,
    ) -> Result<bool, Refusal> {
        let mut transaction = locked(self)?;
        let row = transaction
            .query_opt("SELECT status, lease_until FROM job WHERE id = $1", &[&job])
            .map_err(failed)?
            .map(|row| Stored {
                status: row.get(0),
                lease_until: row.get(1),
            });
        match decide(row)? {
            Change::Cancel { answer, ended } => transaction.execute(
                "UPDATE job SET status = 'cancelled', answer = $2, ended = $3, \
                 runner = NULL, lease_until = NULL WHERE id = $1",
                &[&job, &answer, &ended],
            ),
            Change::AskCancel => {
                transaction.execute("UPDATE job SET cancel = true WHERE id = $1", &[&job])
            }
            Change::Requeue => transaction.execute(
                "UPDATE job SET status = 'queued', runner = NULL, lease_until = NULL \
                 WHERE id = $1",
                &[&job],
            ),
            Change::Nothing => return Ok(false),
        }
        .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(true)
    }

    fn claim(
        &mut self,
        wanted: Option<i64>,
        runner: u32,
        lease_until: i64,
        now: i64,
    ) -> Result<Option<Claim>, Refusal> {
        let mut transaction = locked(self)?;
        let rows: Vec<(i64, Stored)> = transaction
            .query(
                "SELECT id, status, lease_until FROM job \
                 WHERE status IN ('queued', 'running') ORDER BY id",
                &[],
            )
            .map_err(failed)?
            .iter()
            .map(|row| {
                let stored = Stored {
                    status: row.get(1),
                    lease_until: row.get(2),
                };
                (row.get(0), stored)
            })
            .collect();
        let cap = config(&mut transaction, CAP)?;
        let Some(job) = to_take(&rows, cap, wanted, now)? else {
            return Ok(None);
        };
        let row = transaction
            .query_one(
                "UPDATE job SET status = 'running', attempt = attempt + 1, runner = $2, \
                 lease_until = $3, started = coalesce(started, $4) \
                 WHERE id = $1 RETURNING id, attempt, request",
                &[&job, &i64::from(runner), &lease_until, &now],
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(Some(Claim {
            id: row.get(0),
            attempt: row.get(1),
            request: row.get(2),
        }))
    }

    fn finish(
        &mut self,
        claim: &Claim,
        status: &str,
        answer: &str,
        ended: i64,
    ) -> Result<(), Refusal> {
        self.client()
            .execute(
                "UPDATE job SET status = CASE WHEN cancel THEN 'cancelled' ELSE $3 END, \
                 answer = $4, ended = $5, runner = NULL, lease_until = NULL \
                 WHERE id = $1 AND attempt = $2 AND status = 'running'",
                &[&claim.id, &claim.attempt, &status, &answer, &ended],
            )
            .map_err(failed)?;
        Ok(())
    }

    fn before_step(
        &mut self,
        (id, attempt): (i64, i64),
        step: u32,
        once: bool,
    ) -> Result<Option<Option<String>>, Refusal> {
        let mut transaction = locked(self)?;
        let row = transaction
            .query_one("SELECT attempt, cancel FROM job WHERE id = $1", &[&id])
            .map_err(failed)?;
        still_runs((id, attempt), row.get(0), row.get(1))?;
        let step = i64::from(step);
        let recorded: Option<Option<String>> = transaction
            .query_opt(
                "SELECT output FROM job_step WHERE job = $1 AND step = $2",
                &[&id, &step],
            )
            .map_err(failed)?
            .map(|row| row.get(0));
        if recorded.is_none() && once {
            transaction
                .execute(
                    "INSERT INTO job_step (job, step) VALUES ($1, $2)",
                    &[&id, &step],
                )
                .map_err(failed)?;
        }
        transaction.commit().map_err(failed)?;
        Ok(recorded)
    }

    fn checkpoint(
        &mut self,
        (id, attempt): (i64, i64),
        step: u32,
        output: &str,
    ) -> Result<(), Refusal> {
        self.client()
            .execute(
                "INSERT INTO job_step (job, step, output) \
                 SELECT $1, $2, $3 WHERE EXISTS (SELECT FROM job WHERE id = $1 AND attempt = $4) \
                 ON CONFLICT (job, step) DO UPDATE SET output = excluded.output",
                &[&id, &i64::from(step), &output, &attempt],
            )
            .map_err(failed)?;
        Ok(())
    }

    fn rows(&mut self, id: Option<i64>) -> Result<Vec<Row>, Refusal> {
        let rows = self
            .client()
            .query(
                "SELECT id, command, status, runner, lease_until, created, started, ended, \
                 answer, (SELECT count(*) FROM job_step WHERE job = job.id AND output IS NOT NULL) \
                 FROM job WHERE $1::bigint IS NULL OR id = $1 ORDER BY id",
                &[&id],
            )
            .map_err(failed)?;
        rows.iter()
            .map(|row| {
                let runner: Option<i64> = row.get(3);
                let steps: i64 = row.get(9);
                Ok(Row {
                    id: row.get(0),
                    command: row.get(1),
                    status: Stored {
                        status: row.get(2),
                        lease_until: row.get(4),
                    },
                    runner: runner.map(u32::try_from).transpose().map_err(failed)?,
                    created: row.get(5),
                    started: row.get(6),
                    ended: row.get(7),
                    answer: row.get(8),
                    steps: u32::try_from(steps).map_err(failed)?,
                })
            })
            .collect()
    }

    fn keep(&mut self, (id, attempt): (i64, i64), line: &str) -> Result<bool, Refusal> {
        let kept = self
            .client()
            .execute(
                "INSERT INTO job_event (job, line) \
                 SELECT $1, $2 WHERE EXISTS (SELECT FROM job WHERE id = $1 AND attempt = $3)",
                &[&id, &line, &attempt],
            )
            .map_err(failed)?;
        Ok(kept == 1)
    }

    fn beat(&mut self, (id, attempt): (i64, i64), lease_until: i64) -> Result<bool, Refusal> {
        let beaten = self
            .client()
            .execute(
                "UPDATE job SET lease_until = $3 \
                 WHERE id = $1 AND attempt = $2 AND status = 'running'",
                &[&id, &attempt, &lease_until],
            )
            .map_err(failed)?;
        Ok(beaten > 0)
    }
}

/// A transaction that holds the job table, as one that reads, then writes,
/// does from its first read.
fn locked(store: &mut Store) -> Result<Transaction<'_>, Refusal> {
    let mut transaction = store.client().transaction().map_err(failed)?;
    transaction
        .batch_execute("LOCK TABLE job IN SHARE ROW EXCLUSIVE MODE")
        .map_err(failed)?;
    Ok(transaction)
}
