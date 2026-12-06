//! agent-cli's own history as this machine holds it: cargo's clones of
//! agent-cli's repository (`$CARGO_HOME/git/db/agent-cli-*`), fetched for
//! each tool built here that pins agent-help to a commit, read with git.
//! Nothing leaves the machine: a commit no clone holds is none.

use std::{fs, path::PathBuf};

use agent_cli_skeleton::History;

use crate::program::{Ran, run};

/// Cargo's clones of agent-cli's repository on this machine.
pub(crate) struct Cargo(Vec<PathBuf>);

impl Cargo {
    /// The clones under `$CARGO_HOME`, `~/.cargo` when it is not set.
    pub(crate) fn here() -> Cargo {
        let home = std::env::var_os("CARGO_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(|home| PathBuf::from(home).join(".cargo"))
            });
        let mut clones: Vec<PathBuf> = home
            .and_then(|home| fs::read_dir(home.join("git/db")).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("agent-cli-")
            })
            .map(|entry| entry.path())
            .collect();
        clones.sort();
        Cargo(clones)
    }
}

impl Cargo {
    /// What git answers to `args` in the first clone where it exits 0: none
    /// for a `commit` that is not hex, so nothing else reaches git's
    /// arguments.
    fn git(&self, commit: &str, args: &[&str]) -> Option<String> {
        if commit.is_empty() || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        self.0.iter().find_map(|clone| {
            let mut all = vec!["--git-dir", "."];
            all.extend(args);
            match run(clone, "git", &all) {
                Ok(Ran {
                    ok: true, stdout, ..
                }) => Some(stdout),
                _ => None,
            }
        })
    }
}

impl History for Cargo {
    fn read(&self, commit: &str, path: &str) -> Option<String> {
        self.git(commit, &["show", &format!("{commit}:{path}")])
    }

    fn changes(&self, commit: &str, path: &str) -> Vec<String> {
        self.git(
            commit,
            &["log", "--first-parent", "--format=%H", commit, "--", path],
        )
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
    }
}
