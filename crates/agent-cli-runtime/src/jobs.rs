//! A tool's jobs (`agent-cli help jobs`): a long command answered at once
//! and run by a process of its own. A job is a row of the tool's store, its
//! steps checkpointed beside it; [`Jobs`] queues, shows, waits for, cancels,
//! resumes and runs them, and [`JobCommand`] is the `job` command a tool
//! mounts in its clap tree. There is no daemon: the queue is the store, and
//! the runners are processes the tool spawns, `<name> job run <id>`, each
//! taking the next queued job as it ends. What a job's command emits is
//! kept as rows of the store too, which `job follow` streams.
//!
//! The command and its answers need no store: the feature `job-command`
//! builds them alone, for a client that sends `job` commands to a server.
//! [`Jobs`] and [`Steps`] are the feature `jobs`'s.

use clap::{Args, Subcommand};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{Outcome, Refused, TIMED_OUT, Undo};

#[cfg(all(feature = "jobs", feature = "postgres"))]
mod postgres;
#[cfg(feature = "jobs")]
mod run;
#[cfg(all(feature = "jobs", feature = "db"))]
mod sqlite;
#[cfg(all(feature = "jobs", feature = "postgres"))]
pub(crate) use postgres::STEPS as POSTGRES_STEPS;
#[cfg(feature = "jobs")]
pub(crate) use run::VERSION;
#[cfg(feature = "jobs")]
pub use run::{Jobs, Steps};
#[cfg(all(feature = "jobs", feature = "db"))]
pub(crate) use sqlite::STEPS as SQLITE_STEPS;

#[cfg(all(feature = "jobs", not(any(feature = "db", feature = "postgres"))))]
compile_error!("jobs run in the tool's store: take `db` or `postgres` beside `jobs`");

/// The `job` command of a tool with `jobs`, and its `Request`: the tool
/// mounts it as `#[command(subcommand)] Job(JobCommand)` and hands it to
/// [`Jobs::answer`], but `follow`, a stream command, to [`Jobs::follow`].
/// `run` is the binary's own: it never sends it to a server.
#[derive(Clone, Debug, PartialEq, Eq, Subcommand, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum JobCommand {
    /// Lists every job, oldest first, each as `job show` answers it.
    #[command(verbatim_doc_comment)]
    List,
    /// Answers a job's state: its command, status, steps done and runner.
    ///
    /// Its status is `queued`, `running`, `lost` (its runner stopped beating
    /// its lease: the next runner to take a job takes it, or `job resume`
    /// it), `done`, `failed` or `cancelled`.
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
    /// runner's next step. Its answer is then `job_cancelled`. It cannot be
    /// undone: a cancel that changed the job answers `"undo": null`, and
    /// `irreversible` says why.
    #[command(verbatim_doc_comment)]
    Cancel {
        /// The job's id.
        job: String,
    },
    /// Resumes a lost job from its last checkpoint.
    ///
    /// It is queued again and run by a runner of its own: the steps it had
    /// done answer what they did without running again. A job lost in a
    /// step that cannot be repeated fails there, `lost_unrepeatable`. It
    /// cannot be undone: it answers `"undo": null`, and `irreversible` says
    /// why.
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
#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
    /// How a cancel or resume that changed it is undone: neither can be, so
    /// it is `null`, `irreversible` beside it.
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    pub undo: Undo,
    /// Why a cancel or resume that changed it cannot be undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub irreversible: Option<String>,
    /// Set when a wait ran out before the job ended.
    #[serde(default, skip_serializing_if = "is_false")]
    pub timed_out: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// `job list`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JobList {
    /// Every job, oldest first.
    pub jobs: Vec<JobState>,
}

/// `job run`'s answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ran {
    /// The id of each job it ran, in order.
    pub ran: Vec<String>,
}

/// What a job command answers besides its command's own answer: the tool's
/// `Answer` holds it as a variant, ahead of any that would read its JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
