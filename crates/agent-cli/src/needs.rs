//! The programs a new tool's gate runs that this machine lacks, as `agent-cli
//! new` reads them, with `--dry-run` too: each fit the gate runs, and each
//! tool slimfit's own doctor says the suites of the tool's `slimfit.toml`
//! run. Each is a finding with the line that installs it; it installs
//! nothing. The Flux toolchain is [`crate::flux`]'s.

use std::{fs, path::Path, process};

use agent_cli_skeleton::{Finding, drift::FITS};
use serde_json::Value;

use crate::{program::run, tap::TAP};

/// What `dir`'s gate runs and this machine lacks: each fit missing, then
/// what slimfit's doctor finds missing for `slimfit_toml`, or, with no
/// slimfit to ask, that its doctor says it once slimfit is installed.
pub(crate) fn missing(dir: &Path, slimfit_toml: &str) -> Vec<Finding> {
    let lacking: Vec<&str> = FITS
        .into_iter()
        .filter(|fit| run(Path::new("."), fit, &["--version"]).is_err())
        .collect();
    let mut findings: Vec<Finding> = lacking
        .iter()
        .map(|fit| {
            let mut fix = format!("brew install {TAP}/{fit}");
            if *fit == "slimfit" {
                fix.push_str(&format!(
                    ", then install each tool `slimfit doctor` finds missing in {}: its doctor names what its suites run",
                    dir.display()
                ));
            }
            Finding {
                finding: format!("{fit} is not installed: {}'s gate runs it", dir.display()),
                fix,
            }
        })
        .collect();
    if !lacking.contains(&"slimfit") {
        findings.extend(slimfit_doctor(dir, slimfit_toml));
    }
    findings
}

/// Each tool `slimfit doctor` finds missing in a scratch repository holding
/// only `slimfit_toml`, removed after; when it cannot be asked, the finding
/// that says so.
fn slimfit_doctor(dir: &Path, slimfit_toml: &str) -> Vec<Finding> {
    let scratch = std::env::temp_dir().join(format!("agent-cli-needs-{}", process::id()));
    let asked = ask(&scratch, slimfit_toml);
    let _ = fs::remove_dir_all(&scratch);
    asked.unwrap_or_else(|why| {
        vec![Finding {
            finding: format!(
                "`slimfit doctor` could not say what {}'s suites run: {why}",
                dir.display()
            ),
            fix: format!(
                "run `slimfit doctor` in {} and install each tool it finds missing",
                dir.display()
            ),
        }]
    })
}

/// `slimfit doctor`'s `tool_missing` findings in `scratch`, made a
/// repository holding `slimfit_toml`.
fn ask(scratch: &Path, slimfit_toml: &str) -> Result<Vec<Finding>, String> {
    let _ = fs::remove_dir_all(scratch);
    fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    fs::write(scratch.join("slimfit.toml"), slimfit_toml).map_err(|e| e.to_string())?;
    let git = run(scratch, "git", &["init", "--quiet"])?;
    if !git.ok {
        return Err(format!("`git init` failed: {}", git.said));
    }
    let ran = run(scratch, "slimfit", &["doctor"])?;
    let answer: Value = serde_json::from_str(&ran.stdout).map_err(|_| ran.said.clone())?;
    let findings = answer["findings"].as_array().ok_or(ran.said)?;
    Ok(findings
        .iter()
        .filter(|finding| finding["kind"] == "tool_missing")
        .map(|finding| Finding {
            finding: String::from(finding["what"].as_str().unwrap_or_default()),
            fix: String::from(finding["fix"].as_str().unwrap_or_default()),
        })
        .collect())
}
