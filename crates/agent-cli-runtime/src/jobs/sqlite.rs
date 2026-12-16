//! A tool's jobs in its SQLite store: the job tables, and each
//! [`Queue`] read and write on them. A transaction that reads, then writes,
//! is immediate: it holds the store's one write lock from its first read.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use super::run::{CAP, Change, Claim, Queue, Row, Stored, still_runs, to_take};
use crate::{
    Refusal,
    db::{Store, config, failed, set_config},
};

/// The runtime's own migration steps, run after the tool's on every open.
/// Only ever appended.
pub(crate) const STEPS: &[&str] = &[
    "CREATE TABLE job (
        id INTEGER PRIMARY KEY,
        command TEXT NOT NULL,
        request TEXT NOT NULL,
        status TEXT NOT NULL,
        attempt INTEGER NOT NULL DEFAULT 0,
        runner INTEGER,
        lease_until INTEGER,
        cancel INTEGER NOT NULL DEFAULT 0,
        answer TEXT,
        created INTEGER NOT NULL,
        started INTEGER,
        ended INTEGER
    );
    CREATE TABLE job_step (
        job INTEGER NOT NULL,
        step INTEGER NOT NULL,
        output TEXT,
        PRIMARY KEY (job, step)
    );",
    "CREATE TABLE job_event (
        id INTEGER PRIMARY KEY,
        job INTEGER NOT NULL,
        line TEXT NOT NULL
    );
    CREATE INDEX job_event_job ON job_event (job, id);",
];

impl Queue for Store {
    fn set_config(&mut self, key: &str, value: &str) -> Result<(), Refusal> {
        set_config(self.connection(), key, value)
    }

    fn queue(&mut self, command: &str, request: &str, created: i64) -> Result<i64, Refusal> {
        let connection = self.connection();
        connection
            .execute(
                "INSERT INTO job (command, request, status, created) \
                 VALUES (?1, ?2, 'queued', ?3)",
                (command, request, created),
            )
            .map_err(failed)?;
        Ok(connection.last_insert_rowid())
    }

    fn events(&mut self, job: i64, after: i64) -> Result<Vec<(i64, String)>, Refusal> {
        let mut statement = self
            .connection()
            .prepare("SELECT id, line FROM job_event WHERE job = ?1 AND id > ?2 ORDER BY id")
            .map_err(failed)?;
        statement
            .query_map((job, after), |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(failed)?
            .collect::<Result<_, _>>()
            .map_err(failed)
    }

    fn change(
        &mut self,
        job: i64,
        decide: &mut dyn FnMut(Option<Stored>) -> Result<Change, Refusal>,
    ) -> Result<bool, Refusal> {
        let transaction = immediate(self.connection())?;
        let row = transaction
            .query_row(
                "SELECT status, lease_until FROM job WHERE id = ?1",
                [job],
                |row| {
                    Ok(Stored {
                        status: row.get(0)?,
                        lease_until: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(failed)?;
        match decide(row)? {
            Change::Cancel { answer, ended } => transaction.execute(
                "UPDATE job SET status = 'cancelled', answer = ?2, ended = ?3, \
                 runner = NULL, lease_until = NULL WHERE id = ?1",
                (job, answer, ended),
            ),
            Change::AskCancel => {
                transaction.execute("UPDATE job SET cancel = 1 WHERE id = ?1", [job])
            }
            Change::Requeue => transaction.execute(
                "UPDATE job SET status = 'queued', runner = NULL, lease_until = NULL \
                 WHERE id = ?1",
                [job],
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
        let transaction = immediate(self.connection())?;
        let rows = {
            let mut statement = transaction
                .prepare(
                    "SELECT id, status, lease_until FROM job \
                     WHERE status IN ('queued', 'running') ORDER BY id",
                )
                .map_err(failed)?;
            statement
                .query_map([], |row| {
                    let stored = Stored {
                        status: row.get(1)?,
                        lease_until: row.get(2)?,
                    };
                    Ok((row.get(0)?, stored))
                })
                .map_err(failed)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?
        };
        let Some(job) = to_take(&rows, config(&transaction, CAP)?, wanted, now)? else {
            return Ok(None);
        };
        let claim = transaction
            .query_row(
                "UPDATE job SET status = 'running', attempt = attempt + 1, runner = ?2, \
                 lease_until = ?3, started = coalesce(started, ?4) \
                 WHERE id = ?1 RETURNING id, attempt, request",
                (job, runner, lease_until, now),
                |row| {
                    Ok(Claim {
                        id: row.get(0)?,
                        attempt: row.get(1)?,
                        request: row.get(2)?,
                    })
                },
            )
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(Some(claim))
    }

    fn finish(
        &mut self,
        claim: &Claim,
        status: &str,
        answer: &str,
        ended: i64,
    ) -> Result<(), Refusal> {
        self.connection()
            .execute(
                "UPDATE job SET status = CASE WHEN cancel THEN 'cancelled' ELSE ?3 END, \
                 answer = ?4, ended = ?5, runner = NULL, lease_until = NULL \
                 WHERE id = ?1 AND attempt = ?2 AND status = 'running'",
                (claim.id, claim.attempt, status, answer, ended),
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
        let transaction = immediate(self.connection())?;
        let (taken, cancelled): (i64, bool) = transaction
            .query_row(
                "SELECT attempt, cancel FROM job WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(failed)?;
        still_runs((id, attempt), taken, cancelled)?;
        let recorded: Option<Option<String>> = transaction
            .query_row(
                "SELECT output FROM job_step WHERE job = ?1 AND step = ?2",
                (id, step),
                |row| row.get(0),
            )
            .optional()
            .map_err(failed)?;
        if recorded.is_none() && once {
            transaction
                .execute(
                    "INSERT INTO job_step (job, step) VALUES (?1, ?2)",
                    (id, step),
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
        self.connection()
            .execute(
                "INSERT OR REPLACE INTO job_step (job, step, output) \
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM job WHERE id = ?1 AND attempt = ?4)",
                (id, step, output, attempt),
            )
            .map_err(failed)?;
        Ok(())
    }

    fn rows(&mut self, id: Option<i64>) -> Result<Vec<Row>, Refusal> {
        let mut statement = self
            .connection()
            .prepare(
                "SELECT id, command, status, runner, lease_until, created, started, ended, \
                 answer, (SELECT count(*) FROM job_step WHERE job = job.id AND output IS NOT NULL) \
                 FROM job WHERE ?1 IS NULL OR id = ?1 ORDER BY id",
            )
            .map_err(failed)?;
        statement
            .query_map([id], |row| {
                Ok(Row {
                    id: row.get(0)?,
                    command: row.get(1)?,
                    status: Stored {
                        status: row.get(2)?,
                        lease_until: row.get(4)?,
                    },
                    runner: row.get(3)?,
                    created: row.get(5)?,
                    started: row.get(6)?,
                    ended: row.get(7)?,
                    answer: row.get(8)?,
                    steps: row.get(9)?,
                })
            })
            .map_err(failed)?
            .collect::<Result<_, _>>()
            .map_err(failed)
    }

    fn keep(&mut self, (id, attempt): (i64, i64), line: &str) -> Result<bool, Refusal> {
        let kept = self
            .connection()
            .execute(
                "INSERT INTO job_event (job, line) \
                 SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM job WHERE id = ?1 AND attempt = ?3)",
                (id, line, attempt),
            )
            .map_err(failed)?;
        Ok(kept == 1)
    }

    fn beat(&mut self, (id, attempt): (i64, i64), lease_until: i64) -> Result<bool, Refusal> {
        let beaten = self
            .connection()
            .execute(
                "UPDATE job SET lease_until = ?3 \
                 WHERE id = ?1 AND attempt = ?2 AND status = 'running'",
                (id, attempt, lease_until),
            )
            .map_err(failed)?;
        Ok(beaten > 0)
    }
}

/// A transaction that holds the write lock from its first read.
fn immediate(connection: &mut Connection) -> Result<rusqlite::Transaction<'_>, Refusal> {
    connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store of its own in the temp directory, for test `test`.
    fn store(test: &str) -> Store {
        let dir = std::env::temp_dir().join(format!(
            "agent-cli-runtime-sqlite-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Store::open("jobs", Some(&dir.join("store.db")), &[]).unwrap()
    }

    /// The lease job `id`'s row holds.
    fn lease(store: &mut Store, id: i64) -> Option<i64> {
        store.rows(Some(id)).unwrap()[0].status.lease_until
    }

    /// A beat moves the lease only while the attempt that beats still runs
    /// the job: a stale attempt's, or one after the job ended, is told so.
    #[test]
    fn a_beat_holds_the_lease_only_for_the_attempt_that_runs_the_job() {
        let mut store = store("beat");
        let id = store.queue("work", "{}", 1).unwrap();
        let claim = store.claim(Some(id), 7, 100, 1).unwrap().unwrap();

        assert!(store.beat((id, claim.attempt), 200).unwrap());
        assert_eq!(lease(&mut store, id), Some(200));

        assert!(!store.beat((id, claim.attempt + 1), 300).unwrap());
        assert_eq!(lease(&mut store, id), Some(200));

        store.finish(&claim, "succeeded", "{}", 2).unwrap();
        assert!(!store.beat((id, claim.attempt), 400).unwrap());
        assert_eq!(lease(&mut store, id), None);
    }

    /// A step that cannot be repeated is recorded as begun before it runs,
    /// so the next look at it finds it begun and unfinished; a step that
    /// may repeat leaves nothing until its checkpoint.
    #[test]
    fn only_a_step_that_cannot_be_repeated_is_recorded_as_begun() {
        let mut store = store("before-step");
        let id = store.queue("work", "{}", 1).unwrap();
        let at = (
            id,
            store.claim(Some(id), 7, 100, 1).unwrap().unwrap().attempt,
        );

        assert_eq!(store.before_step(at, 0, false).unwrap(), None);
        assert_eq!(store.before_step(at, 0, false).unwrap(), None);

        assert_eq!(store.before_step(at, 1, true).unwrap(), None);
        assert_eq!(store.before_step(at, 1, true).unwrap(), Some(None));

        store.checkpoint(at, 1, "\"done\"").unwrap();
        assert_eq!(
            store.before_step(at, 1, true).unwrap(),
            Some(Some("\"done\"".to_owned()))
        );
    }
    /// A cancel ends the job whole, as one write: its status, its answer
    /// and when it ended, and the lease and runner of a lost job cleared;
    /// no other job is touched.
    #[test]
    fn a_cancel_ends_the_job_with_its_answer_and_no_runner() {
        let mut store = store("cancel");
        let lost = store.queue("work", "{}", 1).unwrap();
        let other = store.queue("work", "{}", 1).unwrap();
        store.claim(Some(lost), 7, 100, 1).unwrap().unwrap();

        let wrote = store
            .change(lost, &mut |row| {
                assert_eq!(row.unwrap().lease_until, Some(100));
                Ok(Change::Cancel {
                    answer: "\"cancelled\"".to_owned(),
                    ended: 200,
                })
            })
            .unwrap();
        assert!(wrote);

        let rows = store.rows(None).unwrap();
        let held = |id| {
            let row = rows.iter().find(|row| row.id == id).unwrap();
            (
                row.status.status.as_str(),
                row.answer.as_deref(),
                row.ended,
                row.runner,
                row.status.lease_until,
            )
        };
        assert_eq!(
            held(lost),
            ("cancelled", Some("\"cancelled\""), Some(200), None, None)
        );
        assert_eq!(held(other), ("queued", None, None, None, None));
    }
}
