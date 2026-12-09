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
    unmarked(&ran.stdout).ok_or_else(|| fault(&ran.said))
}

/// The finding to mark each promise truefit's answer, `stdout`, lists
/// unmarked; none when `stdout` is not its answer.
fn unmarked(stdout: &str) -> Option<Vec<Finding>> {
    let answer: Value = serde_json::from_str(stdout).ok()?;
    let unmarked = answer["candidates"]["unmarked"].as_array()?;
    Some(
        unmarked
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
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::unmarked;

    #[test]
    fn each_unmarked_candidate_is_a_finding_whose_fix_marks_its_hash() {
        let answer = r#"{"candidates": {"unmarked": [{"hash": "ab12", "sentence": "Never twice.", "source": "docs/adr/0001-x.md:3"}], "unregistered": []}}"#;
        let found = unmarked(answer).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].finding,
            "truefit finds a promise to mark at docs/adr/0001-x.md:3: Never twice."
        );
        assert!(
            found[0]
                .fix
                .starts_with("`truefit promise --mark ab12 promise` and register it")
                && found[0]
                    .fix
                    .ends_with("or `truefit promise --mark ab12 not`"),
            "{}",
            found[0].fix
        );
        assert_eq!(found[0].diff, None);
        let none = r#"{"candidates": {"unmarked": [], "unregistered": []}}"#;
        assert_eq!(unmarked(none), Some(Vec::new()));
        for not_its_answer in ["", "{}", r#"{"error": [{"fault": "x"}]}"#] {
            assert_eq!(unmarked(not_its_answer), None, "{not_its_answer}");
        }
    }
}
