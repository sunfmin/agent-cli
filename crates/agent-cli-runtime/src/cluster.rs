//! A throwaway Postgres cluster, for a test of a tool with `postgres`
//! (`agent-cli help database`): made, started and stopped by the script
//! `tests/postgres.sh` of the tool's repository, which names the Postgres
//! the tests run and refuses a host without it naming the line that
//! installs it.

use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU32, Ordering},
};

/// A throwaway Postgres cluster in a temp dir of its own, stopped and
/// removed on drop.
pub struct Cluster {
    /// Its directory: the data, the socket, the log and, in the file `name`,
    /// the name it was started by.
    pub dir: PathBuf,
    script: PathBuf,
    url: String,
}

impl Cluster {
    /// Starts one with `script start`; `name`, of any length, says whose it
    /// is to whoever finds its directory, and need not be unique. A test's
    /// own: it panics with what failed.
    pub fn start(script: &Path, name: &str) -> Cluster {
        reap(script);
        // Named by the process and a count, never by `name`: the socket's
        // path is under it, and a path's length is limited.
        let nth = STARTED.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{PREFIX}{}-{nth}", std::process::id()));
        if dir.exists() {
            // A dead process's, whose id this one has now: `reap` took it
            // for this one's.
            stop(script, &dir);
        }
        std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(dir.join("name"), name))
            .unwrap_or_else(|error| panic!("{}: {error}", dir.display()));
        let started = Command::new("sh")
            .arg(script)
            .arg("start")
            .arg(&dir)
            .output()
            .unwrap_or_else(|error| panic!("{}: {error}", script.display()));
        assert!(
            started.status.success(),
            "{}",
            String::from_utf8_lossy(&started.stderr)
        );
        let url = String::from_utf8_lossy(&started.stdout).trim().to_owned();
        Cluster {
            dir,
            script: script.to_path_buf(),
            url,
        }
    }

    /// The connection string of its database `postgres`, the store.
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// Stops it now, and removes it: a store that does not answer, for a
    /// test of what a tool does then (`/readyz`).
    pub fn stop(&self) {
        stop(&self.script, &self.dir);
    }
}

/// What a cluster's directory is named by, before the id of the process
/// that started it.
const PREFIX: &str = "acr-pg-";

/// How many clusters this process has started.
static STARTED: AtomicU32 = AtomicU32::new(0);

/// Stops and removes each cluster in the temp dir whose process is gone: one
/// killed mid-test is never dropped, and left running it holds shared memory
/// the host has little of, until no cluster starts.
fn reap(script: &Path) {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let pid = name
            .to_str()
            .and_then(|name| name.strip_prefix(PREFIX))
            .and_then(|rest| rest.split_once('-'))
            .map(|(pid, _)| pid.to_owned());
        let Some(pid) = pid.filter(|pid| pid.parse::<u32>().is_ok()) else {
            continue;
        };
        let alive = Command::new("kill")
            .args(["-0", &pid])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if !alive {
            stop(script, &entry.path());
        }
    }
}

/// Stops the cluster in `dir` with `script stop`, and removes `dir`.
fn stop(script: &Path, dir: &Path) {
    let _ = Command::new("sh").arg(script).arg("stop").arg(dir).output();
    let _ = std::fs::remove_dir_all(dir);
}

impl Drop for Cluster {
    fn drop(&mut self) {
        stop(&self.script, &self.dir);
    }
}
