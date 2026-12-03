//! git, as `agent-cli new` runs it: the new tool is a repository of its
//! own, every file it holds staged and none committed, so the fits, which
//! read what git tracks, read all of it. Nothing leaves the machine.

use std::path::Path;

use agent_cli_skeleton::Finding;

use crate::program::succeed;

/// Makes `dir` a repository whose branch is `main`, the base slimfit.toml
/// names.
pub(crate) fn init(dir: &Path) -> Result<(), Finding> {
    let fix = format!(
        "install git, then run `git init -b main && git add -A` in {}, then `agent-cli doctor`",
        dir.display()
    );
    succeed(
        dir,
        "git",
        &["init", "--quiet", "--initial-branch", "main"],
        &fix,
    )
    .map(drop)
}

/// Stages every file of `dir` that is not ignored.
pub(crate) fn stage(dir: &Path) -> Result<(), Finding> {
    let fix = format!("run `git add -A` in {}", dir.display());
    succeed(dir, "git", &["add", "--all"], &fix).map(drop)
}
