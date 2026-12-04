//! A throwaway Postgres cluster, for a test of a tool with `postgres`
//! (`agent-cli help database`): made, started and stopped by the script
//! `tests/postgres.sh` of the tool's repository, which names the Postgres
//! the tests run and refuses a host without it naming the line that
//! installs it.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// A throwaway Postgres cluster in a temp dir of its own, stopped and
/// removed on drop.
pub struct Cluster {
    /// Its directory: the data, the socket and the log.
    pub dir: PathBuf,
    script: PathBuf,
    url: String,
}

impl Cluster {
    /// Starts one with `script start`; `name`, short, tells it from the
    /// others this process starts. A test's own: it panics with what
    /// failed.
    pub fn start(script: &Path, name: &str) -> Cluster {
        // Short: a unix socket's path is at most 103 bytes on macOS.
        let dir = std::env::temp_dir().join(format!("acr-pg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
}

impl Drop for Cluster {
    fn drop(&mut self) {
        let _ = Command::new("sh")
            .arg(&self.script)
            .arg("stop")
            .arg(&self.dir)
            .output();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
