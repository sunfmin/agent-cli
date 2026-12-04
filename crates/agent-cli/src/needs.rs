//! The programs a new tool's gate runs that this machine lacks, as `agent-cli
//! new` reads them, with `--dry-run` too: each fit the gate runs, and each
//! tool slimfit's own doctor says the suites of the tool's `slimfit.toml`
//! run. Each is a finding with the line that installs it; it installs
//! nothing. The Flux toolchain is [`crate::flux`]'s.

use std::{fs, path::Path, process};

use agent_cli_skeleton::{File, Finding, drift::FITS};
use serde_json::Value;

use crate::program::run;

/// What `dir`'s gate, of `files`, runs and this machine lacks: each fit
/// missing, then what slimfit's doctor finds missing, or, when it cannot be
/// asked (slimfit missing too), that it is to be asked.
pub(crate) fn missing(dir: &Path, files: &[File]) -> Vec<Finding> {
    let shown = dir.display();
    let mut findings: Vec<Finding> = FITS
        .into_iter()
        .filter(|fit| run(Path::new("."), fit, &["--version"]).is_err())
        .map(|fit| Finding {
            diff: None,
            finding: format!("{fit} is not installed: {shown}'s gate runs it"),
            fix: format!("brew install sunfmin/tap/{fit}"),
        })
        .collect();
    let toml = files.iter().find(|file| file.path == "slimfit.toml");
    let scratch = std::env::temp_dir().join(format!("agent-cli-needs-{}", process::id()));
    let asked = ask(&scratch, toml.map_or("", |file| file.contents.as_str()));
    let _ = fs::remove_dir_all(&scratch);
    match asked {
        Ok(tools) => findings.extend(tools),
        Err(why) => findings.push(Finding {
            diff: None,
            finding: format!("`slimfit doctor` could not say what {shown}'s suites run: {why}"),
            fix: format!("run `slimfit doctor` in {shown} and install each tool it finds missing"),
        }),
    }
    findings
}

/// `slimfit doctor`'s `tool_missing` findings in `scratch`, made a
/// repository holding only `slimfit_toml`.
fn ask(scratch: &Path, slimfit_toml: &str) -> Result<Vec<Finding>, String> {
    fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    fs::write(scratch.join("slimfit.toml"), slimfit_toml).map_err(|e| e.to_string())?;
    run(scratch, "git", &["init", "--quiet"])?;
    let ran = run(scratch, "slimfit", &["doctor"])?;
    let answer: Value = serde_json::from_str(&ran.stdout).map_err(|_| ran.said)?;
    let text = |finding: &Value, key: &str| String::from(finding[key].as_str().unwrap_or_default());
    Ok(answer["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|finding| finding["kind"] == "tool_missing")
        .map(|finding| Finding {
            diff: None,
            finding: text(finding, "what"),
            fix: text(finding, "fix"),
        })
        .collect())
}
