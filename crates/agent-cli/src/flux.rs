//! Homebrew's `sunfmin/tap/flux-toolchain`, as `new`, `upgrade` and
//! `doctor` read it: the Flux revision the installed toolchain was built
//! from, which a tool's spec crates are pinned to and its `verify.sh`
//! requires. It reads, and changes nothing.

use std::{fs, path::Path};

use agent_cli_skeleton::{Finding, Pins};
use serde_json::Value;

use crate::program::run;

/// The formula.
const FORMULA: &str = "sunfmin/tap/flux-toolchain";

/// What a tool is pinned to on this machine: this binary's pins, Flux at
/// the revision the installed toolchain was built from; when brew names
/// none, this binary's own, with the finding that says so.
pub(crate) fn pins() -> (Pins, Option<Finding>) {
    let current = Pins::current();
    match rev() {
        Some(flux) => (Pins { flux, ..current }, None),
        None => {
            let finding = Finding {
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

/// The revision the installed toolchain was built from, as its
/// `share/flux-toolchain/inputs.json` records it; none when brew names no
/// prefix or the prefix holds no full commit.
fn rev() -> Option<String> {
    let ran = run(Path::new("."), "brew", &["--prefix", FORMULA]).ok()?;
    let prefix = ran.stdout.trim();
    let inputs = Path::new(prefix).join("share/flux-toolchain/inputs.json");
    let inputs: Value = serde_json::from_str(&fs::read_to_string(inputs).ok()?).ok()?;
    let flux = inputs["flux"].as_str()?;
    let full = flux.len() == 40 && flux.bytes().all(|byte| byte.is_ascii_hexdigit());
    (ran.ok && !prefix.is_empty() && full).then(|| flux.to_owned())
}
