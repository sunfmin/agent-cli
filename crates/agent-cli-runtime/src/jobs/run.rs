//! The runner of a tool's jobs: [`Jobs`] queues, shows, waits for,
//! cancels, resumes and runs them in the tool's store, and [`Steps`]
//! checkpoints a job's steps there. The `jobs` feature's; the commands and
//! answers it runs are its parent's, which a client builds without a store.
//! What it decides is here and in the pure crate; each store's SQL is a
//! [`Queue`] of its own, `sqlite`'s and `postgres`'s.

use std::{
    env, io,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
#[cfg(any(feature = "db", feature = "postgres"))]
use std::{ffi::OsString, path::Path};

use serde::{Serialize, de::DeserializeOwned};

use super::{JobAnswer, JobCommand, JobList, JobState, Ran, Reply, Wait};
use crate::{
    CANCEL_IRREVERSIBLE, Cancel, RESUME_IRREVERSIBLE, Refusal, Refused, Replay, Status, Undo,
    beat_ms, cancel, default_cap, env_name, job_to_take, lease_ms, replay, resume,
    store_failed as failed, stream::Events, waited,
};

/// The key of `runtime_config` that holds the version of the job tables'
/// steps, each store's own.
pub(crate) const VERSION: &str = "jobs.version";
/// The key of `runtime_config` that holds how many jobs may run at once.
pub(super) const CAP: &str = "jobs.cap";

/// How often a wait reads its job again.
const POLL: Duration = Duration::from_millis(20);

/// The job tables of one open store: each method one statement, or one
/// transaction that holds the job tables while it reads and writes, so
/// runners in many processes, on one machine or many, decide in turn. What
/// is written is decided by its caller, the same for every store.
pub(super) trait Queue {
    /// Keeps `value` at `key` in the table `runtime_config`.
    fn set_config(&mut self, key: &str, value: &str) -> Result<(), Refusal>;
    /// Adds a queued job of `command` and `request`: its id.
    fn queue(&mut self, command: &str, request: &str, created: i64) -> Result<i64, Refusal>;
    /// The events of job `job` after the one whose row is `after`, each
    /// with its row, in order.
    fn events(&mut self, job: i64, after: i64) -> Result<Vec<(i64, String)>, Refusal>;
    /// In one transaction: job `job`'s row, none when there is no such job,
    /// then the write `decide` answers for it. Whether it wrote.
    fn change(
        &mut self,
        job: i64,
        decide: &mut dyn FnMut(Option<Stored>) -> Result<Change, Refusal>,
    ) -> Result<bool, Refusal>;
    /// In one transaction: every job not yet ended, oldest first, and the
    /// cap the store keeps, from which [`to_take`] picks the one to take,
    /// `wanted` first; it is then taken, a new attempt, run by `runner`
    /// until `lease_until`.
    fn claim(
        &mut self,
        wanted: Option<i64>,
        runner: u32,
        lease_until: i64,
        now: i64,
    ) -> Result<Option<Claim>, Refusal>;
    /// Ends the job `claim` took, `status` unless it was asked to cancel,
    /// with `answer`, unless another runner has taken it since.
    fn finish(
        &mut self,
        claim: &Claim,
        status: &str,
        answer: &str,
        ended: i64,
    ) -> Result<(), Refusal>;
    /// In one transaction, before step `step` of job `id`, run by attempt
    /// `attempt`: refused by [`still_runs`] unless that attempt runs it
    /// and it was not asked to cancel; then what the store holds of the
    /// step, one that cannot be repeated (`once`) recorded as begun when it
    /// holds nothing.
    fn before_step(
        &mut self,
        at: (i64, i64),
        step: u32,
        once: bool,
    ) -> Result<Option<Option<String>>, Refusal>;
    /// Checkpoints step `step` of job `id` with its `output`, unless
    /// another runner has taken the job since attempt `attempt`.
    fn checkpoint(&mut self, at: (i64, i64), step: u32, output: &str) -> Result<(), Refusal>;
    /// Job `id`, or with none every job, oldest first.
    fn rows(&mut self, id: Option<i64>) -> Result<Vec<Row>, Refusal>;
    /// Keeps `line`, an event of job `id`, unless another runner has taken
    /// it since attempt `attempt`: whether it kept it.
    fn keep(&mut self, at: (i64, i64), line: &str) -> Result<bool, Refusal>;
    /// Beats the lease of job `id` to `lease_until`, while attempt
    /// `attempt` runs it: whether it still does.
    fn beat(&mut self, at: (i64, i64), lease_until: i64) -> Result<bool, Refusal>;
}

/// The job a claim takes, as [`job_to_take`] decides: `wanted`, else the
/// oldest of `rows`, every job not yet ended, queued or lost at `now`,
/// while the cap allows; `cap` the one the store keeps, else half the
/// cores.
pub(super) fn to_take(
    rows: &[(i64, Stored)],
    cap: Option<String>,
    wanted: Option<i64>,
    now: i64,
) -> Result<Option<i64>, Refusal> {
    let cap = match cap {
        Some(cap) => crate::cap(&cap)?,
        None => default_cap(thread::available_parallelism().map_or(1, usize::from)),
    };
    let jobs = rows
        .iter()
        .map(|(id, row)| Ok((*id, row.at(now)?)))
        .collect::<Result<Vec<_>, Refusal>>()?;
    Ok(job_to_take(wanted, &jobs, cap))
}

/// Whether attempt `attempt` of job `id` still runs it, the job now at
/// attempt `taken`, asked to cancel when `cancelled`: `job_lost` when
/// another runner has taken it, `job_cancelled` when asked to stop.
pub(super) fn still_runs(
    (id, attempt): (i64, i64),
    taken: i64,
    cancelled: bool,
) -> Result<(), Refusal> {
    let job = id.to_string();
    if taken != attempt {
        Err(Refusal::JobLost { job })
    } else if cancelled {
        Err(Refusal::JobCancelled { job })
    } else {
        Ok(())
    }
}

/// A job's status and lease, as its row holds them.
pub(super) struct Stored {
    pub(super) status: String,
    pub(super) lease_until: Option<i64>,
}

impl Stored {
    /// What the job is at `now`: lost when running past its lease.
    fn at(&self, now: i64) -> Result<Status, Refusal> {
        Ok(stored(&self.status)?.at(self.lease_until.unwrap_or(0), now))
    }
}

/// What a [`Queue::change`] writes to a job.
pub(super) enum Change {
    /// It ends cancelled, answering `answer`, at `ended`.
    Cancel { answer: String, ended: i64 },
    /// Its runner is asked to stop.
    AskCancel,
    /// It is queued again, no runner's.
    Requeue,
    /// Nothing.
    Nothing,
}

/// A job's row, as `job show` reads it.
pub(super) struct Row {
    pub(super) id: i64,
    pub(super) command: String,
    pub(super) status: Stored,
    pub(super) runner: Option<u32>,
    pub(super) created: i64,
    pub(super) started: Option<i64>,
    pub(super) ended: Option<i64>,
    pub(super) answer: Option<String>,
    /// How many of its steps are checkpointed.
    pub(super) steps: u32,
}

/// Where a tool's jobs are: its store.
#[derive(Clone, Debug)]
enum Place {
    /// The SQLite store at this path.
    #[cfg(feature = "db")]
    Sqlite(std::path::PathBuf),
    /// The Postgres store at this connection string.
    #[cfg(feature = "postgres")]
    Postgres(String),
}

/// A tool's jobs, in its store.
#[derive(Clone, Debug)]
pub struct Jobs {
    name: String,
    place: Place,
    steps: &'static [&'static str],
    cap: Option<usize>,
}

impl Jobs {
    /// The jobs of tool `name`, in its SQLite store, the one
    /// [`crate::db::Store::open`] opens from `db` and `steps`. `cap`, the
    /// tool's flag, else `<NAME>_JOBS`, is how many may run at once; once
    /// given it is kept in the store, and with none ever given it is half
    /// the cores.
    #[cfg(feature = "db")]
    pub fn new(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
        cap: Option<&str>,
    ) -> Result<Jobs, Refusal> {
        let place = Place::Sqlite(crate::db::Store::path(name, db)?);
        Jobs::at(name, place, steps, cap)
    }

    /// The jobs of tool `name`, in its Postgres store, the one
    /// [`crate::pg::Store::open`] opens from `db` and `steps`, run by the
    /// runners of every server on it; `cap` as [`Jobs::new`]'s, kept in the
    /// store, so it bounds them all.
    #[cfg(feature = "postgres")]
    pub fn postgres(
        name: &str,
        db: Option<&Path>,
        steps: &'static [&'static str],
        cap: Option<&str>,
    ) -> Result<Jobs, Refusal> {
        let place = Place::Postgres(crate::pg::Store::url(name, db)?);
        Jobs::at(name, place, steps, cap)
    }

    fn at(
        name: &str,
        place: Place,
        steps: &'static [&'static str],
        cap: Option<&str>,
    ) -> Result<Jobs, Refusal> {
        let from_env = env::var(env_name(name, "JOBS")).ok();
        let cap = cap.or(from_env.as_deref()).map(crate::cap).transpose()?;
        Ok(Jobs {
            name: name.to_owned(),
            place,
            steps,
            cap,
        })
    }

    /// Queues `request`, the command at `path`, as a job and spawns its
    /// runner: answers it as it was queued, however soon a runner (a
    /// server's, on a store it shares) takes it, or with `--wait` what it
    /// answers.
    pub fn submit<Q: Serialize, A: JobAnswer>(&self, path: &str, request: &Q, wait: Wait) -> A {
        answered(|| {
            let request = serde_json::to_string(request).map_err(failed)?;
            let mut store = self.store()?;
            self.configure(&mut *store)?;
            let created = now();
            let job = store.queue(path, &request, created)?;
            drop(store);
            let queued = JobState {
                job: job.to_string(),
                command: path.to_owned(),
                status: Status::Queued.name().to_owned(),
                steps: 0,
                runner: None,
                created,
                started: None,
                ended: None,
                changed: None,
                undo: Undo::Unchanged,
                irreversible: None,
                timed_out: false,
            };
            self.started(queued, wait)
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
                let (mut state, _) = self.state(&job)?;
                state.changed = Some(true);
                irreversible(&mut state, RESUME_IRREVERSIBLE);
                self.started(state, wait)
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
                for (id, mut line) in self.store()?.events(id(job)?, after)? {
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
    /// what it answers. A resume (`resumed`) answers it changed, and why it
    /// cannot be undone.
    fn started<A: JobAnswer>(&self, state: JobState, wait: Wait) -> Result<A, Refusal> {
        self.spawn(&state.job)?;
        if wait.wait {
            self.wait(&state.job, wait.timeout)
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
        let changed = self.write(job, |status| {
            Ok(match cancel(job, status)? {
                Cancel::Now => Change::Cancel {
                    answer: cancelled.clone(),
                    ended: now(),
                },
                Cancel::Ask => Change::AskCancel,
                Cancel::Already => Change::Nothing,
            })
        })?;
        let (mut state, _) = self.state(job)?;
        state.changed = Some(changed);
        if changed {
            irreversible(&mut state, CANCEL_IRREVERSIBLE);
        }
        Ok(state)
    }

    /// Queues lost job `job` again, its checkpoints kept.
    fn resume(&self, job: &str) -> Result<(), Refusal> {
        self.write(job, |status| {
            resume(job, status)?;
            Ok(Change::Requeue)
        })
        .map(|_| ())
    }

    /// Writes what `change` answers for job `job` at its status now, in
    /// one transaction: whether it wrote.
    fn write(
        &self,
        job: &str,
        mut change: impl FnMut(Status) -> Result<Change, Refusal>,
    ) -> Result<bool, Refusal> {
        let now = now();
        self.store()?.change(id(job)?, &mut |row| {
            let row = row.ok_or_else(|| no_such_job(job))?;
            change(row.at(now)?)
        })
    }

    /// Runs job `job`, then each job queued after it, or lost, while the
    /// cap allows.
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
                at: (claim.id, claim.attempt),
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

    /// Takes job `wanted`, else another, as [`job_to_take`] picks: a queued
    /// one, or a lost one, whose runner was killed.
    fn claim(&self, wanted: Option<i64>, lease: i64) -> Result<Option<Claim>, Refusal> {
        let mut store = self.store()?;
        self.configure(&mut *store)?;
        let now = now();
        store.claim(wanted, std::process::id(), now.saturating_add(lease), now)
    }

    /// Ends the job `claim` took with `answer`, unless another runner has
    /// taken it since.
    fn finish<A: JobAnswer>(&self, claim: &Claim, answer: &A) -> Result<(), Refusal> {
        let status = Status::of_exit(answer.exit_code()).name();
        let answer = serde_json::to_string(answer).map_err(failed)?;
        self.store()?.finish(claim, status, &answer, now())
    }

    /// Job `job` as it is now, and its answer once it has one.
    fn state(&self, job: &str) -> Result<(JobState, Option<String>), Refusal> {
        let mut states = self.states(Some(id(job)?))?;
        states.pop().ok_or_else(|| no_such_job(job))
    }

    /// Job `id`, or with none every job, oldest first: each as it is now,
    /// and its answer once it has one.
    fn states(&self, id: Option<i64>) -> Result<Vec<(JobState, Option<String>)>, Refusal> {
        let rows = self.store()?.rows(id)?;
        let now = now();
        rows.into_iter()
            .map(|row| {
                let state = JobState {
                    job: row.id.to_string(),
                    command: row.command,
                    status: row.status.at(now)?.name().to_owned(),
                    steps: row.steps,
                    runner: row.runner,
                    created: row.created,
                    started: row.started,
                    ended: row.ended,
                    changed: None,
                    undo: Undo::Unchanged,
                    irreversible: None,
                    timed_out: false,
                };
                Ok((state, row.answer))
            })
            .collect()
    }

    /// Keeps the cap this process was given in the store.
    fn configure(&self, store: &mut dyn Queue) -> Result<(), Refusal> {
        match self.cap {
            Some(cap) => store.set_config(CAP, &cap.to_string()),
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
            .env(env_name(&self.name, "DB"), self.place.db())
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

    /// Its store, open: one connection, held for one read or write.
    fn store(&self) -> Result<Box<dyn Queue>, Refusal> {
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

impl Place {
    /// Its `--db`, as the runners it spawns are given it.
    fn db(&self) -> OsString {
        match self {
            #[cfg(feature = "db")]
            Place::Sqlite(path) => path.clone().into_os_string(),
            #[cfg(feature = "postgres")]
            Place::Postgres(url) => url.into(),
        }
    }
}

/// Where a job's events go: each line a row of the store, unless another
/// runner has taken the job since, which ends the stream (`closed`).
struct Kept<'a> {
    jobs: &'a Jobs,
    /// The job and the attempt that runs it.
    at: (i64, i64),
    /// What was written of the line not yet ended.
    line: Vec<u8>,
}

impl io::Write for Kept<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(bytes);
        while let Some(end) = self.line.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.line.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line[..end]);
            let kept = self
                .jobs
                .store()
                .and_then(|mut store| store.keep(self.at, &line));
            if kept != Ok(true) {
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
        let recorded = jobs.store()?.before_step((id, attempt), step, once)?;
        match replay(
            &id.to_string(),
            step,
            recorded.as_ref().map(Option::as_deref),
        )? {
            Replay::Ran(output) => serde_json::from_str(output).map_err(failed),
            Replay::Run => {
                let output = run()?;
                let json = serde_json::to_string(&output).map_err(failed)?;
                jobs.store()?.checkpoint((id, attempt), step, &json)?;
                Ok(output)
            }
        }
    }
}

/// A job a runner took.
pub(super) struct Claim {
    pub(super) id: i64,
    pub(super) attempt: i64,
    pub(super) request: String,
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
        // One store, opened again only after a failure: a beat is one
        // write, never a connection and a migration's check, so it keeps to
        // its lease while the store is busy.
        let thread = thread::spawn(move || {
            let mut open: Option<Box<dyn Queue>> = None;
            while stopped.recv_timeout(every) == Err(mpsc::RecvTimeoutError::Timeout) {
                let store = match open.take() {
                    Some(store) => Ok(store),
                    None => jobs.store(),
                };
                let Ok(mut store) = store else { continue };
                match store.beat((id, attempt), now().saturating_add(lease)) {
                    Ok(false) => return,
                    Ok(true) => open = Some(store),
                    Err(_) => {}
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

/// Marks `state`, changed by a write that cannot be undone, as its answer
/// says so: `"undo": null`, and `why`.
fn irreversible(state: &mut JobState, why: &str) {
    state.undo = Undo::Irreversible;
    state.irreversible = Some(why.to_owned());
}

#[cfg(all(test, feature = "db"))]
mod tests {
    use super::*;

    /// The lease job `id`'s row holds.
    fn lease(jobs: &Jobs, id: i64) -> Option<i64> {
        jobs.store().unwrap().rows(Some(id)).unwrap()[0]
            .status
            .lease_until
    }

    /// Waits for `settled` to hold, failing with `what` past two seconds.
    fn until(what: &str, mut settled: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while !settled() {
            assert!(Instant::now() < deadline, "{what}");
            thread::yield_now();
        }
    }

    /// A tool's `Answer`, as small as its jobs allow.
    #[derive(Debug, serde::Serialize, serde::Deserialize)]
    #[serde(untagged)]
    enum Answer {
        Reply(Reply),
        Refused(Refused),
    }

    impl From<Reply> for Answer {
        fn from(reply: Reply) -> Answer {
            Answer::Reply(reply)
        }
    }

    impl From<Refused> for Answer {
        fn from(refused: Refused) -> Answer {
            Answer::Refused(refused)
        }
    }

    impl crate::Outcome for Answer {
        fn exit_code(&self) -> u8 {
            u8::from(matches!(self, Answer::Refused(_)))
        }

        fn http_status(&self) -> u16 {
            200
        }
    }

    /// Jobs on a store of their own for test `test`, two jobs queued in it:
    /// their ids.
    fn two_queued(test: &str) -> (Jobs, String, String) {
        let dir = std::env::temp_dir().join(format!(
            "agent-cli-runtime-run-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let jobs = Jobs::new("jobs", Some(&dir.join("store.db")), &[], Some("1")).unwrap();
        let mut store = jobs.store().unwrap();
        let first = store.queue("/note/import", "{}", now()).unwrap();
        let second = store.queue("/note/add", "{}", now()).unwrap();
        (jobs, first.to_string(), second.to_string())
    }

    /// What `jobs` answers `command`, its work never run.
    fn answer(jobs: &Jobs, command: JobCommand) -> Answer {
        jobs.answer(command, |_: &mut Steps, _: &mut Events<'_>, _: ()| {
            Answer::Reply(Reply::Ran(Ran { ran: Vec::new() }))
        })
    }

    /// `job list` answers every job, oldest first.
    #[test]
    fn a_list_answers_every_job_oldest_first() {
        let (jobs, first, second) = two_queued("list");
        let Answer::Reply(Reply::Jobs(list)) = answer(&jobs, JobCommand::List) else {
            panic!("job list answered no list");
        };
        let listed: Vec<(&str, &str)> = list
            .jobs
            .iter()
            .map(|state| (state.job.as_str(), state.command.as_str()))
            .collect();
        assert_eq!(
            listed,
            vec![
                (first.as_str(), "/note/import"),
                (second.as_str(), "/note/add")
            ]
        );
    }

    /// `job cancel` of a queued job ends it at once, cancelled, its answer
    /// the refusal a wait reads; the other job stays queued.
    #[test]
    fn a_cancel_ends_a_queued_job_with_its_refusal() {
        let (jobs, first, second) = two_queued("cancel");
        let Answer::Reply(Reply::Job(cancelled)) =
            answer(&jobs, JobCommand::Cancel { job: first.clone() })
        else {
            panic!("job cancel answered no job");
        };
        assert_eq!(cancelled.status, "cancelled");
        assert_eq!(cancelled.changed, Some(true));
        assert!(cancelled.ended.is_some(), "{cancelled:?}");
        let row = &jobs
            .store()
            .unwrap()
            .rows(Some(first.parse().unwrap()))
            .unwrap()[0];
        let stored: serde_json::Value =
            serde_json::from_str(row.answer.as_deref().unwrap()).unwrap();
        assert_eq!(stored["faults"][0]["code"], "job_cancelled", "{stored}");
        let Answer::Reply(Reply::Job(other)) = answer(&jobs, JobCommand::Show { job: second })
        else {
            panic!("job show answered no job");
        };
        assert_eq!(other.status, "queued");
    }

    /// A beat moves the lease of the job it beats on past the one its claim
    /// took, and stops once the attempt no longer runs the job.
    #[test]
    fn a_beat_moves_the_lease_on_and_stops_once_its_attempt_no_longer_runs() {
        let dir =
            std::env::temp_dir().join(format!("agent-cli-runtime-run-beat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let jobs = Jobs::new("jobs", Some(&dir.join("store.db")), &[], Some("1")).unwrap();
        let mut store = jobs.store().unwrap();
        let id = store.queue("work", "{}", now()).unwrap();
        // A lease of 3 ms is beaten every millisecond.
        let claim = store
            .claim(Some(id), 7, now().saturating_add(3), now())
            .unwrap()
            .unwrap();
        let taken = lease(&jobs, id).unwrap();

        let beat = Beat::start(jobs.clone(), id, claim.attempt, 3);
        until(
            &format!("the lease stayed at {taken}, as the claim took it"),
            || lease(&jobs, id).is_some_and(|lease| lease > taken),
        );
        assert!(lease(&jobs, id).is_some_and(|lease| lease > taken));

        store.finish(&claim, "succeeded", "{}", now()).unwrap();
        let thread = beat.thread.as_ref().unwrap();
        until("the beat went on after the job ended", || {
            thread.is_finished()
        });
        assert!(thread.is_finished());
        drop(beat);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
