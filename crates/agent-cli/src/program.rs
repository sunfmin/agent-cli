//! How `agent-cli new` runs another program: in the new tool's directory,
//! its stdout kept, its failure a finding with the fix that does by hand
//! what the run did not. Each program it runs has a module of its own,
//! which says what it runs and that fix.

use std::{path::Path, process::Command};

use agent_cli_skeleton::Finding;

/// What a run of a program answered: whether it exited 0, its stdout, and
/// what it said last (stderr's last line, else stdout's).
pub(crate) struct Ran {
    pub(crate) ok: bool,
    pub(crate) stdout: String,
    pub(crate) said: String,
}

/// Runs `program` with `args` in `dir`, to its end; what it answered, or
/// why it did not run.
pub(crate) fn run(dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let said = last_line(&String::from_utf8_lossy(&output.stderr))
        .or_else(|| last_line(&stdout))
        .unwrap_or_default();
    Ok(Ran {
        ok: output.status.success(),
        stdout,
        said,
    })
}

/// Runs `program` with `args` in `dir`: its stdout when it exits 0, else
/// the finding that it failed, with `fix`.
pub(crate) fn succeed(
    dir: &Path,
    program: &str,
    args: &[&str],
    fix: &str,
) -> Result<String, Finding> {
    match run(dir, program, args) {
        Ok(Ran {
            ok: true, stdout, ..
        }) => Ok(stdout),
        Ok(Ran { said, .. }) | Err(said) => Err(failed(program, args, dir, &said, fix)),
    }
}

/// The finding that `program args` failed in `dir`, saying `why`.
pub(crate) fn failed(program: &str, args: &[&str], dir: &Path, why: &str, fix: &str) -> Finding {
    Finding {
        diff: None,
        finding: format!(
            "`{program} {}` failed in {}: {why}",
            args.join(" "),
            dir.display()
        ),
        fix: String::from(fix),
    }
}

/// The last line of `text` that is not blank.
fn last_line(text: &str) -> Option<String> {
    text.lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .map(|line| String::from(line.trim()))
}
