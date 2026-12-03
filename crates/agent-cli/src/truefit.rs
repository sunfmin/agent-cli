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
    let args = ["promise"];
    let fix = format!(
        "install truefit (`brew install sunfmin/tap/truefit`), then run `truefit promise` in {} and mark each candidate it lists",
        dir.display()
    );
    let ran =
        run(dir, "truefit", &args).map_err(|why| failed("truefit", &args, dir, &why, &fix))?;
    let answer: Value = serde_json::from_str(&ran.stdout)
        .map_err(|_| failed("truefit", &args, dir, &ran.said, &fix))?;
    let Some(unmarked) = answer["candidates"]["unmarked"].as_array() else {
        return Err(failed("truefit", &args, dir, &ran.said, &fix));
    };
    Ok(unmarked
        .iter()
        .map(|candidate| {
            let text = |key: &str| candidate[key].as_str().unwrap_or_default().to_owned();
            let hash = text("hash");
            Finding {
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
