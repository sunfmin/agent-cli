//! A tool's jobs (`agent-cli help jobs`): a long command answered at once
//! and run by a process of its own. A job is a row of the tool's store, its
//! steps checkpointed beside it; [`Jobs`] queues, shows, waits for, cancels,
//! resumes and runs them, and [`JobCommand`] is the `job` command a tool
//! mounts in its clap tree. There is no daemon: the queue is the store, and
//! the runners are processes the tool spawns, `<name> job run <id>`, each
//! taking the next queued job as it ends. What a job's command emits is
//! kept as rows of the store too, which `job follow` streams.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use clap::{Args, Subcommand};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    Cancel, Outcome, Refusal, Refused, Replay, Status, TIMED_OUT, beat_ms, cancel,
    db::{Store, config, failed, set_config},
    default_cap, env_name, lease_ms, may_start, replay, resume,
    stream::Events,
    waited,
};

/// The key of `runtime_config` that holds the version of [`STEPS`].
pub(crate) const VERSION: &str = "jobs.version";
/// The key of `runtime_config` that holds how many jobs may run at once.
const CAP: &str = "jobs.cap";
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

/// How often a wait reads its job again.
const POLL: Duration = Duration::from_millis(20);

/// The `job` command of a tool with `jobs`, and its `Request`: the tool
/// mounts it as `#[command(subcommand)] Job(JobCommand)` and hands it to
/// [`Jobs::answer`], but `follow`, a stream command, to [`Jobs::follow`].
/// `run` is the binary's own: it never sends it to a server.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand, Serialize, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum JobCommand {
    /// Lists every job, oldest first, each as `job show` answers it.
    #[command(verbatim_doc_comment)]
    List,
    /// Answers a job's state: its command, status, steps done and runner.
    ///
    /// Its status is `queued`, `running`, `lost` (its runner stopped beating
    /// its lease: `job resume` it), `done`, `failed` or `cancelled`.
    #[command(verbatim_doc_comment)]
    Show {
        /// The job's id, as its command answered it.
        job: String,
    },
    /// Waits for a job to end and answers what its command answered.
    ///
    /// The answer and exit code are the command's own, as if it had run
    /// quick. Past `--timeout` it answers the job's state with
    /// `"timed_out": true` and exit 3, and the job goes on. A lost job is
    /// refused at once, `job_lost`. Served, it is a long poll.
    #[command(verbatim_doc_comment)]
    Wait {
        /// The job's id.
        job: String,
        /// Waits at most this many seconds.
        #[arg(long, value_name = "SECONDS")]
        timeout: Option<u64>,
    },
    /// Prints a job's events as its command emits them, then its answer: a stream.
    ///
    /// Each event is a line `{"event": …}`, read from the store, where the
    /// job's runner keeps them; the last line is what `job wait` answers,
    /// and the exit code is its.
    #[command(verbatim_doc_comment)]
    Follow {
        /// The job's id.
        job: String,
    },
    /// Cancels a job.
    ///
    /// A queued or lost job ends cancelled at once; a running one at its
    /// runner's next step. Its answer is then `job_cancelled`.
    #[command(verbatim_doc_comment)]
    Cancel {
        /// The job's id.
        job: String,
    },
    /// Resumes a lost job from its last checkpoint.
    ///
    /// It is queued again and run by a runner of its own: the steps it had
    /// done answer what they did without running again. A job lost in a
    /// step that cannot be repeated fails there, `lost_unrepeatable`.
    #[command(verbatim_doc_comment)]
    Resume {
        /// The job's id.
        job: String,
        #[command(flatten)]
        #[serde(flatten)]
        wait: Wait,
    },
    /// Runs a job in this process, then each queued job after it.
    ///
    /// What the tool spawns, detached, for each job it queues; never run
    /// by hand. Answers the jobs it ran.
    #[command(verbatim_doc_comment)]
    Run {
        /// The job's id.
        job: String,
    },
}

/// The flags of every job command: `--wait` and `--timeout`.
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wait {
    /// Waits for the job to end and answers what the command answers,
    /// instead of answering it queued.
    #[arg(long)]
    pub wait: bool,
    /// With --wait, waits at most this many seconds; past it the answer is
    /// the job's state, exit 3, and the job goes on.
    #[arg(long, value_name = "SECONDS", requires = "wait")]
    pub timeout: Option<u64>,
}

/// A job, as `job show` answers it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobState {
    /// Its id.
    pub job: String,
    /// Its command's path, `/note/import`.
    pub command: String,
    /// `queued`, `running`, `lost`, `done`, `failed` or `cancelled`.
    pub status: String,
    /// How many of its steps are done and checkpointed.
    pub steps: u32,
    /// The process id of its runner, while one runs it.
    pub runner: Option<u32>,
    /// When it was queued, in milliseconds since the epoch.
    pub created: i64,
    /// When a runner first took it.
    pub started: Option<i64>,
    /// When it ended.
    pub ended: Option<i64>,
    /// Whether a cancel or resume changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    /// Set when a wait ran out before the job ended.
    #[serde(default, skip_serializing_if = "is_false")]
    pub timed_out: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// `job list`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobList {
    /// Every job, oldest first.
    pub jobs: Vec<JobState>,
}

/// `job run`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ran {
    /// The id of each job it ran, in order.
    pub ran: Vec<String>,
}

/// What a job command answers besides its command's own answer: the tool's
/// `Answer` holds it as a variant, ahead of any that would read its JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reply {
    /// One job.
    Job(JobState),
    /// Every job.
    Jobs(JobList),
    /// What a runner ran.
    Ran(Ran),
}

impl Outcome for Reply {
    /// [`TIMED_OUT`] for a wait that ran out, else 0.
    fn exit_code(&self) -> u8 {
        match self {
            Reply::Job(state) if state.timed_out => TIMED_OUT,
            _ => 0,
        }
    }

    fn http_status(&self) -> u16 {
        200
    }
}

/// What a tool's `Answer` must be for its jobs: one it can store, read back,
/// derive an exit code from, and make from a refusal or a [`Reply`].
pub trait JobAnswer: Serialize + DeserializeOwned + Outcome + From<Refused> + From<Reply> {}

impl<A: Serialize + DeserializeOwned + Outcome + From<Refused> + From<Reply>> JobAnswer for A {}

/// A tool's jobs, in its store.
#[derive(Clone, Debug)]
pub struct Jobs {
    name: String,
    db: PathBuf,
    steps: &'static [&'static str],
    cap: Option<usize>,
}

impl Jobs {
    /// The jobs of tool `name`, in the store [`Store::open`] opens from
    /// `db` and `steps`. `cap`, the tool's flag, else `<NAME>_JOBS`, is how
    /// many may run at once; once given it is kept in the store, and with
    /// none ever given it is half the cores.
    pub fn new(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
        cap: Option<&str>,
    ) -> Result<Jobs, Refusal> {
        let from_env = env::var(env_name(name, "JOBS")).ok();
        let cap = cap.or(from_env.as_deref()).map(crate::cap).transpose()?;
        Ok(Jobs {
            name: name.to_owned(),
            db: Store::path(name, db)?,
            steps,
            cap,
        })
    }

    /// Queues `request`, the command at `path`, as a job and spawns its
    /// runner: answers it queued, or with `--wait` what it answers.
    pub fn submit<Q: Serialize, A: JobAnswer>(&self, path: &str, request: &Q, wait: Wait) -> A {
        answered(|| {
            let request = serde_json::to_string(request).map_err(failed)?;
            let mut store = self.store()?;
            let connection = store.connection();
            self.configure(connection)?;
            connection
                .execute(
                    "INSERT INTO job (command, request, status, created) \
                     VALUES (?1, ?2, 'queued', ?3)",
                    (path, request, now()),
                )
                .map_err(failed)?;
            let job = connection.last_insert_rowid().to_string();
            drop(store);
            self.started(&job, wait)
        })
    }

    /// Answers a `job` command: `run` runs each job with `work`, the tool's
    /// own, which does a job's command in [`Steps`], its events kept in the
    /// store; `follow` answers as `wait` does, its events read by no one.
    pub fn answer<Q, A>(
        &self,
        command: JobCommand,
        work: impl Fn(&mut Steps, &mut Events<'_>, Q) -> A,
    ) -> A
    where
        Q: DeserializeOwned,
        A: JobAnswer,
    {
        answered(|| match command {
            JobCommand::List => {
                let jobs = self.states(None)?.into_iter().map(|(state, _)| state);
                Ok(A::from(Reply::Jobs(JobList {
                    jobs: jobs.collect(),
                })))
            }
            JobCommand::Show { job } => Ok(A::from(Reply::Job(self.state(&job)?.0))),
            JobCommand::Wait { job, timeout } => self.wait(&job, timeout),
            JobCommand::Follow { job } => Ok(self.follow(&job, &mut Events::to(&mut io::sink()))),
            JobCommand::Cancel { job } => self
                .cancel::<A>(&job)
                .map(|state| A::from(Reply::Job(state))),
            JobCommand::Resume { job, wait } => {
                self.resume(&job)?;
                self.started(&job, wait)
            }
            JobCommand::Run { job } => self.run(&job, work).map(|ran| A::from(Reply::Ran(ran))),
        })
    }

    /// Follows job `job` (`job follow`): emits each event its command
    /// emitted, as the job's runner kept it in the store, the ones to come
    /// as they come; once the job ends or is lost, answers what `job wait`
    /// answers.
    pub fn follow<A: JobAnswer>(&self, job: &str, events: &mut Events<'_>) -> A {
        answered(|| {
            let mut after = 0;
            loop {
                let (state, _) = self.state(job)?;
                let status = Status::named(&state.status).unwrap_or(Status::Failed);
                for (id, mut line) in self.events(job, after)? {
                    line.push('\n');
                    events.raw(line.as_bytes())?;
                    after = id;
                }
                if status.ended() || status == Status::Lost {
                    return self.wait(job, None);
                }
                thread::sleep(POLL);
            }
        })
    }

    /// The events of job `job` after the one whose row is `after`, each
    /// with its row, in order.
    fn events(&self, job: &str, after: i64) -> Result<Vec<(i64, String)>, Refusal> {
        let mut store = self.store()?;
        let mut statement = store
            .connection()
            .prepare("SELECT id, line FROM job_event WHERE job = ?1 AND id > ?2 ORDER BY id")
            .map_err(failed)?;
        statement
            .query_map((id(job)?, after), |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(failed)?
            .collect::<Result<_, _>>()
            .map_err(failed)
    }

    /// Resumes every lost job, as `serve` does when it starts: the ids it
    /// resumed.
    pub fn resume_lost(&self) -> Result<Vec<String>, Refusal> {
        let mut resumed = Vec::new();
        for (state, _) in self.states(None)? {
            if state.status == Status::Lost.name() && self.resume(&state.job).is_ok() {
                self.spawn(&state.job)?;
                resumed.push(state.job);
            }
        }
        Ok(resumed)
    }

    /// Answers job `job` as it is now, its runner spawned, or with `--wait`
    /// what it answers.
    fn started<A: JobAnswer>(&self, job: &str, wait: Wait) -> Result<A, Refusal> {
        let (state, _) = self.state(job)?;
        self.spawn(job)?;
        if wait.wait {
            self.wait(job, wait.timeout)
        } else {
            Ok(A::from(Reply::Job(state)))
        }
    }

    /// Waits for job `job` to end, at most `timeout` seconds.
    fn wait<A: JobAnswer>(&self, job: &str, timeout: Option<u64>) -> Result<A, Refusal> {
        let deadline = timeout.map(|seconds| Instant::now() + Duration::from_secs(seconds));
        loop {
            let (mut state, answer) = self.state(job)?;
            let status = Status::named(&state.status).unwrap_or(Status::Failed);
            if waited(job, status)? {
                let answer = answer.unwrap_or_default();
                return serde_json::from_str(&answer).map_err(failed);
            }
            if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                state.timed_out = true;
                return Ok(A::from(Reply::Job(state)));
            }
            thread::sleep(POLL);
        }
    }

    /// Cancels job `job`: its state after.
    fn cancel<A: JobAnswer>(&self, job: &str) -> Result<JobState, Refusal> {
        let cancelled = serde_json::to_string(&A::from(Refused::from(Refusal::JobCancelled {
            job: job.to_owned(),
        })))
        .map_err(failed)?;
        let changed = self.write(job, |connection, id, status| {
            match cancel(job, status)? {
                Cancel::Now => connection.execute(
                    "UPDATE job SET status = 'cancelled', answer = ?2, ended = ?3, \
                     runner = NULL, lease_until = NULL WHERE id = ?1",
                    (id, &cancelled, now()),
                ),
                Cancel::Ask => connection.execute("UPDATE job SET cancel = 1 WHERE id = ?1", [id]),
                Cancel::Already => return Ok(false),
            }
            .map_err(failed)?;
            Ok(true)
        })?;
        let (mut state, _) = self.state(job)?;
        state.changed = Some(changed);
        Ok(state)
    }

    /// Queues lost job `job` again, its checkpoints kept.
    fn resume(&self, job: &str) -> Result<(), Refusal> {
        self.write(job, |connection, id, status| {
            resume(job, status)?;
            connection
                .execute(
                    "UPDATE job SET status = 'queued', runner = NULL, lease_until = NULL \
                     WHERE id = ?1",
                    [id],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    /// Runs `change` on job `job` at its status now, in one transaction.
    fn write<T>(
        &self,
        job: &str,
        change: impl FnOnce(&Connection, i64, Status) -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let id = id(job)?;
        let mut store = self.store()?;
        let transaction = store
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let row: Option<(String, Option<i64>)> = transaction
            .query_row(
                "SELECT status, lease_until FROM job WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(failed)?;
        let (status, lease_until) = row.ok_or_else(|| no_such_job(job))?;
        let status = stored(&status)?.at(lease_until.unwrap_or(0), now());
        let changed = change(&transaction, id, status)?;
        transaction.commit().map_err(failed)?;
        Ok(changed)
    }

    /// Runs job `job`, then each job queued after it while the cap allows.
    fn run<Q, A>(
        &self,
        job: &str,
        work: impl Fn(&mut Steps, &mut Events<'_>, Q) -> A,
    ) -> Result<Ran, Refusal>
    where
        Q: DeserializeOwned,
        A: JobAnswer,
    {
        let lease = lease_ms(
            env::var(env_name(&self.name, "JOB_LEASE_MS"))
                .ok()
                .as_deref(),
        )?;
        let mut wanted = Some(id(job)?);
        let mut ran = Vec::new();
        while let Some(claim) = self.claim(wanted.take(), lease)? {
            let beating = Beat::start(self.clone(), claim.id, claim.attempt, lease);
            let mut steps = Steps {
                at: Some((self, claim.id, claim.attempt)),
                next: 0,
            };
            let mut kept = Kept {
                jobs: self,
                id: claim.id,
                attempt: claim.attempt,
                line: Vec::new(),
            };
            let answer = match serde_json::from_str::<Q>(&claim.request) {
                Ok(request) => work(&mut steps, &mut Events::to(&mut kept), request),
                Err(error) => A::from(Refused::from(failed(error))),
            };
            drop(beating);
            self.finish(&claim, &answer)?;
            ran.push(claim.id.to_string());
        }
        Ok(Ran { ran })
    }

    /// Takes job `wanted` if it is queued, else the oldest queued one, if
    /// the cap allows one more to run.
    fn claim(&self, wanted: Option<i64>, lease: i64) -> Result<Option<Claim>, Refusal> {
        let mut store = self.store()?;
        let connection = store.connection();
        self.configure(connection)?;
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let now = now();
        let running: u32 = transaction
            .query_row(
                "SELECT count(*) FROM job WHERE status = 'running' AND lease_until >= ?1",
                [now],
                |row| row.get(0),
            )
            .map_err(failed)?;
        let running = usize::try_from(running).unwrap_or(usize::MAX);
        let cap = match config(&transaction, CAP)? {
            Some(cap) => crate::cap(&cap)?,
            None => default_cap(thread::available_parallelism().map_or(1, usize::from)),
        };
        if !may_start(running, cap) {
            return Ok(None);
        }
        let claim = transaction
            .query_row(
                "UPDATE job SET status = 'running', attempt = attempt + 1, runner = ?2, \
                 lease_until = ?3, started = coalesce(started, ?4) \
                 WHERE id = (SELECT id FROM job WHERE status = 'queued' \
                             ORDER BY id = ?1 DESC, id LIMIT 1) \
                 RETURNING id, attempt, request",
                (
                    wanted.unwrap_or(0),
                    std::process::id(),
                    now.saturating_add(lease),
                    now,
                ),
                |row| {
                    Ok(Claim {
                        id: row.get(0)?,
                        attempt: row.get(1)?,
                        request: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(failed)?;
        transaction.commit().map_err(failed)?;
        Ok(claim)
    }

    /// Ends the job `claim` took with `answer`, unless another runner has
    /// taken it since.
    fn finish<A: JobAnswer>(&self, claim: &Claim, answer: &A) -> Result<(), Refusal> {
        let status = Status::of_exit(answer.exit_code()).name();
        let answer = serde_json::to_string(answer).map_err(failed)?;
        self.store()?
            .connection()
            .execute(
                "UPDATE job SET status = CASE WHEN cancel THEN 'cancelled' ELSE ?3 END, \
                 answer = ?4, ended = ?5, runner = NULL, lease_until = NULL \
                 WHERE id = ?1 AND attempt = ?2 AND status = 'running'",
                (claim.id, claim.attempt, status, answer, now()),
            )
            .map_err(failed)?;
        Ok(())
    }

    /// Before step `step` of job `id`, run by attempt `attempt`: what the
    /// store holds of the step. A step that cannot be repeated is recorded
    /// as begun before it runs.
    fn before_step(
        &self,
        id: i64,
        attempt: i64,
        step: u32,
        once: bool,
    ) -> Result<Option<Option<String>>, Refusal> {
        let mut store = self.store()?;
        let transaction = store
            .connection()
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(failed)?;
        let (taken, cancelled): (i64, bool) = transaction
            .query_row(
                "SELECT attempt, cancel FROM job WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(failed)?;
        let job = id.to_string();
        if taken != attempt {
            return Err(Refusal::JobLost { job });
        }
        if cancelled {
            return Err(Refusal::JobCancelled { job });
        }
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

    /// Checkpoints step `step` of job `id` with its `output`, unless another
    /// runner has taken the job since.
    fn checkpoint(&self, id: i64, attempt: i64, step: u32, output: &str) -> Result<(), Refusal> {
        self.store()?
            .connection()
            .execute(
                "INSERT OR REPLACE INTO job_step (job, step, output) \
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM job WHERE id = ?1 AND attempt = ?4)",
                (id, step, output, attempt),
            )
            .map_err(failed)?;
        Ok(())
    }

    /// Job `job` as it is now, and its answer once it has one.
    fn state(&self, job: &str) -> Result<(JobState, Option<String>), Refusal> {
        let mut states = self.states(Some(id(job)?))?;
        states.pop().ok_or_else(|| no_such_job(job))
    }

    /// Job `id`, or with none every job, oldest first: each as it is now,
    /// and its answer once it has one.
    fn states(&self, id: Option<i64>) -> Result<Vec<(JobState, Option<String>)>, Refusal> {
        let mut store = self.store()?;
        let mut statement = store
            .connection()
            .prepare(
                "SELECT id, command, status, runner, lease_until, created, started, ended, \
                 answer, (SELECT count(*) FROM job_step WHERE job = job.id AND output IS NOT NULL) \
                 FROM job WHERE ?1 IS NULL OR id = ?1 ORDER BY id",
            )
            .map_err(failed)?;
        let now = now();
        let rows = statement
            .query_map([id], |row| {
                let status: String = row.get(2)?;
                let lease_until: Option<i64> = row.get(4)?;
                let state = JobState {
                    job: row.get::<_, i64>(0)?.to_string(),
                    command: row.get(1)?,
                    status,
                    steps: row.get(9)?,
                    runner: row.get(3)?,
                    created: row.get(5)?,
                    started: row.get(6)?,
                    ended: row.get(7)?,
                    changed: None,
                    timed_out: false,
                };
                Ok((state, lease_until, row.get(8)?))
            })
            .map_err(failed)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(failed)?;
        rows.into_iter()
            .map(|(mut state, lease_until, answer)| {
                let status = stored(&state.status)?.at(lease_until.unwrap_or(0), now);
                state.status = status.name().to_owned();
                Ok((state, answer))
            })
            .collect()
    }

    /// Keeps the cap this process was given in the store.
    fn configure(&self, connection: &Connection) -> Result<(), Refusal> {
        match self.cap {
            Some(cap) => set_config(connection, CAP, &cap.to_string()),
            None => Ok(()),
        }
    }

    /// Spawns `<name> job run <job>`, this binary, detached, on this store
    /// and never on a server.
    fn spawn(&self, job: &str) -> Result<(), Refusal> {
        let spawn_failed = |error: std::io::Error| Refusal::Store {
            message: format!("could not start the runner of job {job}: {error}"),
        };
        let mut command = Command::new(env::current_exe().map_err(spawn_failed)?);
        command
            .args(["job", "run", job])
            .env(env_name(&self.name, "DB"), &self.db)
            .env_remove(env_name(&self.name, "SERVER"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn().map_err(spawn_failed)?;
        // A long-lived process, `serve`, reaps its runners as they end.
        thread::spawn(move || child.wait());
        Ok(())
    }

    fn store(&self) -> Result<Store, Refusal> {
        Store::open(&self.name, Some(&self.db), self.steps)
    }
}

/// Where a job's events go: each line a row of the store, unless another
/// runner has taken the job since, which ends the stream (`closed`).
struct Kept<'a> {
    jobs: &'a Jobs,
    id: i64,
    attempt: i64,
    /// What was written of the line not yet ended.
    line: Vec<u8>,
}

impl io::Write for Kept<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(bytes);
        while let Some(end) = self.line.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.line.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line[..end]);
            let kept = self.jobs.store().and_then(|mut store| {
                store
                    .connection()
                    .execute(
                        "INSERT INTO job_event (job, line) \
                         SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM job WHERE id = ?1 AND attempt = ?3)",
                        (self.id, &*line, self.attempt),
                    )
                    .map_err(failed)
            });
            if kept != Ok(1) {
                return Err(io::Error::other("the job is no longer this runner's"));
            }
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A job's steps, as its command runs them: each is checkpointed in the
/// store as it ends, and a resumed job's steps answer what they did without
/// running again. Run quick, [`Steps::here`], they only run.
pub struct Steps<'a> {
    at: Option<(&'a Jobs, i64, i64)>,
    next: u32,
}

impl Steps<'static> {
    /// Steps run in this process, as a quick command: nothing checkpointed.
    pub fn here() -> Steps<'static> {
        Steps { at: None, next: 0 }
    }
}

impl Steps<'_> {
    /// Runs the next step, `run`, which may run again after a kill and must
    /// leave the same world (idempotent): unless a run of the job before
    /// already did it, then its output is answered again.
    pub fn step<T: Serialize + DeserializeOwned>(
        &mut self,
        run: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        self.take(false, run)
    }

    /// Runs the next step, `run`, which cannot be repeated (a payment, a
    /// message sent): a job lost while it ran fails there when resumed,
    /// `lost_unrepeatable`.
    pub fn once<T: Serialize + DeserializeOwned>(
        &mut self,
        run: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        self.take(true, run)
    }

    fn take<T: Serialize + DeserializeOwned>(
        &mut self,
        once: bool,
        run: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<T, Refusal> {
        let step = self.next;
        self.next = step.saturating_add(1);
        let Some((jobs, id, attempt)) = self.at else {
            return run();
        };
        let recorded = jobs.before_step(id, attempt, step, once)?;
        match replay(
            &id.to_string(),
            step,
            recorded.as_ref().map(Option::as_deref),
        )? {
            Replay::Ran(output) => serde_json::from_str(output).map_err(failed),
            Replay::Run => {
                let output = run()?;
                let json = serde_json::to_string(&output).map_err(failed)?;
                jobs.checkpoint(id, attempt, step, &json)?;
                Ok(output)
            }
        }
    }
}

/// A job a runner took.
struct Claim {
    id: i64,
    attempt: i64,
    request: String,
}

/// A thread beating a job's lease until dropped, or until another runner
/// has taken the job.
struct Beat {
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Beat {
    fn start(jobs: Jobs, id: i64, attempt: i64, lease: i64) -> Beat {
        let (stop, stopped) = mpsc::channel();
        let every = Duration::from_millis(u64::try_from(beat_ms(lease)).unwrap_or(1));
        let thread = thread::spawn(move || {
            while stopped.recv_timeout(every) == Err(mpsc::RecvTimeoutError::Timeout) {
                let beaten = jobs.store().and_then(|mut store| {
                    store
                        .connection()
                        .execute(
                            "UPDATE job SET lease_until = ?3 \
                             WHERE id = ?1 AND attempt = ?2 AND status = 'running'",
                            (id, attempt, now().saturating_add(lease)),
                        )
                        .map_err(failed)
                });
                if beaten == Ok(0) {
                    return;
                }
            }
        });
        Beat {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Beat {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The answer `answer` gives, or the refusal it was refused with.
fn answered<A: From<Refused>>(answer: impl FnOnce() -> Result<A, Refusal>) -> A {
    answer().unwrap_or_else(|refusal| A::from(Refused::from(refusal)))
}

/// The row id of job `job`.
fn id(job: &str) -> Result<i64, Refusal> {
    job.parse().map_err(|_| no_such_job(job))
}

fn no_such_job(job: &str) -> Refusal {
    Refusal::NoSuchJob {
        job: job.to_owned(),
    }
}

/// The status a job's row holds.
fn stored(status: &str) -> Result<Status, Refusal> {
    Status::named(status).ok_or_else(|| Refusal::Store {
        message: format!("a job's status is {status}, which this binary does not know"),
    })
}

/// Milliseconds since the epoch.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}
