//! What a new tool is pinned to, each read from its one home at build time:
//! the agent-cli commit this binary is built from (its agent-help), the Flux
//! revision of the workspace's `Cargo.toml`.

use std::{fs, path::Path, process::Command};

fn main() {
    // Read when the script runs, not with env!: cargo reuses a compiled build
    // script in a tree moved with its target/, which would read the old path.
    let dir = std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let root = Path::new(&dir).join("../..");
    let manifest = root.join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-env=AGENT_CLI_COMMIT={}", commit(&root));
    let manifest = fs::read_to_string(&manifest).expect("the workspace's Cargo.toml");
    let flux = manifest
        .lines()
        .find(|line| line.starts_with("flux-core = "))
        .and_then(|line| line.split_once("rev = \""))
        .and_then(|(_, rev)| rev.split_once('"'))
        .map(|(rev, _)| rev)
        .expect("Cargo.toml pins flux-core with rev = \"…\"");
    println!("cargo:rustc-env=AGENT_CLI_FLUX_REV={flux}");
}

/// The commit this binary is built from: `AGENT_CLI_COMMIT` when a build
/// outside a git checkout sets it, otherwise git's `HEAD`. Outside a checkout
/// and without it, a release build refuses, and any other (a mutant's, in
/// cargo-mutants' copy of the tree) pins [`UNPINNED`]: see ADR 0011.
fn commit(root: &Path) -> String {
    println!("cargo:rerun-if-env-changed=AGENT_CLI_COMMIT");
    if let Ok(commit) = std::env::var("AGENT_CLI_COMMIT") {
        return commit;
    }
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    // HEAD moves on a commit or a checkout: either file changes then.
    for file in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--git-path", file]) {
            println!("cargo:rerun-if-changed={}", root.join(path).display());
        }
    }
    git(&["rev-parse", "HEAD"])
        .or_else(|| (std::env::var("PROFILE").as_deref() != Ok("release")).then(|| UNPINNED.to_owned()))
        .expect(
            "agent-cli is built from a git checkout, or with AGENT_CLI_COMMIT=<the commit it is built from>",
        )
}

/// What a build that is not a release pins outside a git checkout: no
/// commit, so a tool it writes fails at its first fetch of agent-help.
const UNPINNED: &str = "unpinned-not-a-release-build-outside-git";
