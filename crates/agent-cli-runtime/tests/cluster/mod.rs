//! A throwaway Postgres cluster for a test: initdb into a temp dir, started
//! on a unix socket there, stopped and removed when the test ends. The
//! Postgres it runs is the one `tests/postgres.sh` of the repo names.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// A throwaway Postgres cluster, stopped and removed on drop.
pub struct Cluster {
    pub dir: PathBuf,
    bin: PathBuf,
}

impl Cluster {
    /// Starts one; `name`, short, tells it from the others this test
    /// process starts.
    pub fn start(name: &str) -> Cluster {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/postgres.sh");
        let found = Command::new("sh").arg(&script).output().unwrap();
        assert!(
            found.status.success(),
            "{}",
            String::from_utf8_lossy(&found.stderr)
        );
        let bin = PathBuf::from(String::from_utf8(found.stdout).unwrap().trim());
        // Short: a unix socket's path is at most 103 bytes on macOS.
        let dir = std::env::temp_dir().join(format!("acr-pg-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("s")).unwrap();
        let cluster = Cluster { dir, bin };
        cluster.run(
            "initdb",
            &[
                "-A",
                "trust",
                "-U",
                "postgres",
                "--no-locale",
                "-E",
                "UTF8",
                "-D",
            ],
            &[&cluster.dir.join("data")],
        );
        let options = format!(
            "-k {} -c listen_addresses= -F",
            cluster.dir.join("s").display()
        );
        cluster.run(
            "pg_ctl",
            &["-w", "-o", &options, "start", "-D"],
            &[
                &cluster.dir.join("data"),
                Path::new("-l"),
                &cluster.dir.join("log"),
            ],
        );
        cluster
    }

    fn run(&self, program: &str, args: &[&str], paths: &[&Path]) {
        let output = Command::new(self.bin.join(program))
            .args(args)
            .args(paths)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{program}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// Stops it at once, its clients cut off: a store that does not answer.
    pub fn stop(&self) {
        let _ = Command::new(self.bin.join("pg_ctl"))
            .args(["-w", "-m", "immediate", "stop", "-D"])
            .arg(self.dir.join("data"))
            .output();
    }

    /// The connection string of its database `postgres`, the store.
    pub fn url(&self) -> String {
        format!(
            "host={} user=postgres dbname=postgres",
            self.dir.join("s").display()
        )
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        self.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
