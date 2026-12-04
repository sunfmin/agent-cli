//! truefit, as `agent-cli new` runs it: the promises its `truefit.toml`'s
//! sources make that no one has marked yet, each a finding whose fix marks
//! it. It writes nothing.

use std::path::Path;

use agent_cli_skeleton::Finding;
use serde_json::Value;

use crate::program::{failed, run};

/// Each promise truefit finds in `dir` unmarked, as the finding to mark it.
/// `truefit promise` exits 1 while one is unmarked: its answer is read
/// whatever its exit.
pub(crate) fn promises(dir: &Path) -> Result<Vec<Finding>, Finding> {
    let fault = |why: &str| {
        let fix = format!(
            "install truefit (`brew install sunfmin/tap/truefit`), then run `truefit promise` in {} and mark each candidate it lists",
            dir.display()
        );
        failed("truefit", &["promise"], dir, why, &fix)
    };
    let ran = run(dir, "truefit", &["promise"]).map_err(|why| fault(&why))?;
    let answer: Value = serde_json::from_str(&ran.stdout).map_err(|_| fault(&ran.said))?;
    let unmarked = answer["candidates"]["unmarked"]
        .as_array()
        .ok_or_else(|| fault(&ran.said))?;
    Ok(unmarked
        .iter()
        .map(|candidate| {
            let text = |key: &str| candidate[key].as_str().unwrap_or_default();
            let hash = text("hash");
            Finding {
                diff: None,
                finding: format!(
                    "truefit finds a promise to mark at {}: {}",
                    text("source"),
                    text("sentence")
                ),
                fix: format!(
                    "`truefit promise --mark {hash} promise` and register it in truefit.toml as a [[promise]] with the test that keeps it, or `truefit promise --mark {hash} not`"
                ),
            }
        })
        .collect())
}
