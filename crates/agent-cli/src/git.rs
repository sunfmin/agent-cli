//! git, as `agent-cli new` runs it: the new tool is a repository of its
//! own, or with `--in-repo` a subdirectory of an existing one, every file it
//! holds staged and none committed, so the fits, which read what git tracks,
//! read all of it. Nothing leaves the machine.

use std::{
    fs, io,
    path::{Component, Path},
};

use agent_cli_skeleton::{Finding, Home};

use crate::program::{run, succeed};

/// Where `--in-repo` puts the tool at `dir`, missing or not: its path from
/// the root of the git repository holding its nearest existing directory,
/// or no repository when git finds none there.
pub(crate) fn home(dir: &Path) -> io::Result<Home> {
    let dir = std::path::absolute(dir)?;
    let mut existing = dir.as_path();
    while !existing.is_dir() {
        match existing.parent() {
            Some(parent) => existing = parent,
            None => return Ok(Home::NoRepo),
        }
    }
    let top = match run(existing, "git", &["rev-parse", "--show-toplevel"]) {
        Ok(ran) if ran.ok => fs::canonicalize(ran.stdout.trim())?,
        _ => return Ok(Home::NoRepo),
    };
    let rest = dir.strip_prefix(existing).unwrap_or(Path::new(""));
    let full = fs::canonicalize(existing)?.join(rest);
    let Ok(within) = full.strip_prefix(&top) else {
        return Ok(Home::NoRepo);
    };
    let mut at: Vec<String> = Vec::new();
    for component in within.components() {
        match component {
            Component::Normal(part) => at.push(part.to_string_lossy().into_owned()),
            Component::ParentDir => drop(at.pop()),
            _ => {}
        }
    }
    Ok(Home::InRepo(at.join("/")))
}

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

/// Stages every file under `dir` that is not ignored, and nothing outside
/// it: in a subdirectory of an existing repository, only the tool's.
pub(crate) fn stage(dir: &Path) -> Result<(), Finding> {
    let fix = format!("run `git add -A .` in {}", dir.display());
    succeed(dir, "git", &["add", "--all", "--", "."], &fix).map(drop)
}
