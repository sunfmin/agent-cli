//! Each command of `agent-cli` as data: a [`Request`], what the binary
//! parsed, and the [`Answer`] its `handle` gives. Help is neither: the binary
//! answers it from the manual.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    Fault, Finding,
    drift::{self, Drift, Task},
};

/// A command, as data. Each `dir` is on the machine `handle` runs on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// `agent-cli new <name>`: a write, only decided with `dry_run`.
    New {
        name: String,
        desc: String,
        when: String,
        dir: PathBuf,
        with: Vec<String>,
        release: bool,
        in_repo: bool,
        dry_run: bool,
    },
    /// `agent-cli add <capability>`: a write, only decided with `dry_run`.
    Add {
        capability: String,
        dir: PathBuf,
        dry_run: bool,
    },
    /// `agent-cli upgrade`: a write, only decided with `dry_run`.
    Upgrade { dir: PathBuf, dry_run: bool },
    /// `agent-cli doctor`.
    Doctor { dir: PathBuf },
    /// `agent-cli next`, every task with `all`.
    Next { dir: PathBuf, all: bool },
}

/// What a command answers, the JSON object it prints. Read back, it is the
/// first kind whose fields fit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    /// Any command, refused or failed.
    Refused(Refused),
    /// `new`, `add` and `upgrade`: each file written, and what the tool lacks.
    Written {
        written: Vec<String>,
        findings: Vec<Finding>,
    },
    /// `doctor`: each drift, and how many of each rule.
    Doctor {
        findings: Vec<Drift>,
        counts: BTreeMap<String, u64>,
    },
    /// `next`: its tasks, and how many there are of each kind.
    Next {
        by: String,
        #[serde(flatten)]
        tasks: Tasks,
        counts: BTreeMap<String, u64>,
        next: String,
    },
}

/// The tasks `next` answers. `All` is ahead of `First`, whose `task` may be
/// missing when read back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Tasks {
    /// With `--all`, every one.
    All { tasks: Vec<Task> },
    /// Without, the first, if any.
    First { task: Option<Task> },
}

/// Why a command did not do what it was asked: a summary, and every fault
/// with its fix, none when the command failed rather than refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refused {
    pub error: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faults: Vec<Fault>,
}

impl From<String> for Refused {
    fn from(error: String) -> Refused {
        Refused {
            error,
            faults: Vec::new(),
        }
    }
}

impl From<Vec<Fault>> for Refused {
    fn from(faults: Vec<Fault>) -> Refused {
        let error = match faults.as_slice() {
            [fault] => fault.message.clone(),
            _ => format!("{} faults: see each one's fix", faults.len()),
        };
        Refused { error, faults }
    }
}

impl Answer {
    /// `doctor`'s answer to `drifts`.
    pub fn doctor(drifts: Vec<Drift>) -> Answer {
        Answer::Doctor {
            counts: counts(drifts.iter().map(|drift| drift.rule.code())),
            findings: drifts,
        }
    }

    /// `next`'s answer to `drifts`, `by` the agent-cli that read them: every
    /// task with `all`, else the first.
    pub fn next(by: String, drifts: &[Drift], all: bool) -> Answer {
        let tasks = drift::tasks(drifts);
        let counts = counts(tasks.iter().map(|task| task.kind.as_str()));
        let next = String::from(match tasks.first() {
            Some(_) => "do each task by its steps, then check its accept and commit",
            None => "nothing: the repository keeps every rule, or declares where it departs",
        });
        Answer::Next {
            by,
            tasks: if all {
                Tasks::All { tasks }
            } else {
                let task = tasks.into_iter().next();
                Tasks::First { task }
            },
            counts,
            next,
        }
    }

    /// The exit code: 1 for a refusal, else 0, whatever `doctor` finds.
    pub fn exit_code(&self) -> u8 {
        match self {
            Answer::Refused(_) => 1,
            _ => 0,
        }
    }
}

/// How many of each of `keys` there are.
fn counts<'a>(keys: impl Iterator<Item = &'a str>) -> BTreeMap<String, u64> {
    let mut counts = BTreeMap::new();
    for key in keys {
        let count: &mut u64 = counts.entry(String::from(key)).or_default();
        *count = count.saturating_add(1);
    }
    counts
}
