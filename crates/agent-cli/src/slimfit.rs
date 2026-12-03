//! slimfit, as `agent-cli new` runs it: its init measures the new tool's
//! tests by the `slimfit.toml` the skeleton wrote, into the baseline
//! `slimfit check` holds the gate to.

use std::path::Path;

use agent_cli_skeleton::Finding;

use crate::program::succeed;

/// Measures `dir`'s tests into `.slimfit/baseline.json`.
pub(crate) fn init(dir: &Path) -> Result<(), Finding> {
    let fix = format!(
        "install slimfit (`brew install sunfmin/tap/slimfit`) and do what `slimfit doctor` says, then run `slimfit init` in {}",
        dir.display()
    );
    succeed(dir, "slimfit", &["init"], &fix).map(drop)
}
