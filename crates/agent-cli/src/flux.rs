//! Homebrew's `sunfmin/tap/flux-toolchain`, as `new`, `upgrade` and
//! `doctor` read it: the Flux revision the installed toolchain was built
//! from, which a tool's spec crates are pinned to and its `verify.sh`
//! requires, and the Rust nightly it names, which a tool's gate runs on. It
//! reads, and changes nothing.

use std::{fs, path::Path};

use agent_cli_skeleton::{Finding, Pins};
use serde_json::Value;

use crate::program::run;

/// The formula.
const FORMULA: &str = "sunfmin/tap/flux-toolchain";

/// What a tool is pinned to on this machine: this binary's pins, Flux at
/// the revision the installed toolchain was built from, with the nightly it
/// names; when brew names none, this binary's own, with the finding that
/// says so.
pub(crate) fn pins() -> (Pins, Option<Finding>) {
    let inputs = inputs();
    let current = Pins {
        toolchain: inputs
            .as_ref()
            .and_then(|inputs| inputs["rust"].as_str())
            .map(String::from),
        ..Pins::current()
    };
    match inputs.as_ref().and_then(rev) {
        Some(flux) => (Pins { flux, ..current }, None),
        None => {
            let finding = Finding {
                diff: None,
                finding: format!(
                    "Cargo.toml pins Flux at {}, this agent-cli's own: brew names no installed {FORMULA} to read the revision it was built from",
                    current.flux
                ),
                fix: format!(
                    "brew install {FORMULA}, then run `agent-cli upgrade`: it pins the revision the toolchain was built from, the one verify.sh requires"
                ),
            };
            (current, Some(finding))
        }
    }
}

/// The installed toolchain's `share/flux-toolchain/inputs.json`; none when
/// brew names no prefix or it holds no such file.
fn inputs() -> Option<Value> {
    let ran = run(Path::new("."), "brew", &["--prefix", FORMULA]).ok()?;
    let prefix = ran.stdout.trim();
    if !ran.ok || prefix.is_empty() {
        return None;
    }
    let inputs = Path::new(prefix).join("share/flux-toolchain/inputs.json");
    serde_json::from_str(&fs::read_to_string(inputs).ok()?).ok()
}

/// The revision the toolchain was built from, as `inputs` records it; none
/// when it holds no full commit.
fn rev(inputs: &Value) -> Option<String> {
    let flux = inputs["flux"].as_str()?;
    let full = flux.len() == 40 && flux.bytes().all(|byte| byte.is_ascii_hexdigit());
    full.then(|| flux.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::rev;

    #[test]
    fn a_revision_is_a_full_commit_only() {
        let full = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(rev(&json!({ "flux": full })).as_deref(), Some(full));
        for flux in ["3333333", "0123456789abcdef0123456789abcdef0123456z"] {
            assert_eq!(rev(&json!({ "flux": flux })), None, "{flux}");
        }
    }
}
