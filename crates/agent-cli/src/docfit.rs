//! docfit, as `agent-cli new` runs it: its init registers each document the
//! new tool has under its kind, in `docfit.toml`, and writes the baseline
//! `docfit check` holds the gate to.

use std::path::Path;

use agent_cli_skeleton::Finding;

use crate::program::succeed;

/// Registers `dir`'s documents and writes `.docfit/baseline.json`.
pub(crate) fn init(dir: &Path) -> Result<(), Finding> {
    let fix = format!(
        "install docfit (`brew install sunfmin/tap/docfit`), then run `docfit init` in {}",
        dir.display()
    );
    succeed(dir, "docfit", &["init"], &fix).map(drop)
}
