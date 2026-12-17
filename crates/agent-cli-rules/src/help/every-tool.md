## In Rust

- `--version` says the release `packaging/release.sh` stamps as it builds, in the variable `<NAME>_RELEASE` ([release](help:release)), else Cargo.toml's version. The skeleton writes no `build.rs`: a tool built outside a release says Cargo.toml's version, and no build of it watches git.
- A tool that says `1.2.3+<commits>.g<commit>[.dirty]` outside a release stamps it in a `build.rs` of its own, as agent-cli does. It asks git where its files are and watches them there, never a `.git/HEAD` it builds by hand: in a linked worktree `.git` is a file, and cargo, watching a path that is not there, builds the package anew at every build and replaces its binary, under any test running it.

```rust
use std::process::Command;

/// What `git <args>` printed, trimmed, or `None` where it failed.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    for dir in [git(&["rev-parse", "--git-dir"]), git(&["rev-parse", "--git-common-dir"])]
        .into_iter()
        .flatten()
    {
        for file in ["HEAD", "index", "packed-refs", "refs"] {
            println!("cargo:rerun-if-changed={dir}/{file}");
        }
    }
}
```
