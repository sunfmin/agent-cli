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

impl History for Cargo {
    fn read(&self, commit: &str, path: &str) -> Option<String> {
        // A commit is hex: nothing else reaches git's arguments.
        if commit.is_empty() || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let object = format!("{commit}:{path}");
        self.0.iter().find_map(|clone| {
            match run(clone, "git", &["--git-dir", ".", "show", &object]) {
                Ok(Ran {
                    ok: true, stdout, ..
                }) => Some(stdout),
                _ => None,
            }
        })
    }
}
