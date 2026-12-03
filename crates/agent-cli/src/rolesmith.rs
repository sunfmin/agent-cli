//! rolesmith, as `agent-cli new` runs it: the new tool's agents get the
//! role of a Rust CLI's coder, recorded in its `rolesmith.toml` at the
//! revision this machine's source of it has now, never one fixed here.

use std::path::Path;

use agent_cli_skeleton::Finding;

use crate::program::succeed;

/// The role, as its source names it.
const ROLE: &str = "felix/rust-cli-coder";

/// Installs [`ROLE`] for Claude Code in `dir`: rolesmith writes
/// `rolesmith.toml`, its managed section of `CLAUDE.md`, the role's skills
/// and their lines in `.gitignore`.
pub(crate) fn install(dir: &Path) -> Result<(), Finding> {
    let fix = format!(
        "install rolesmith (`brew install sunfmin/tap/rolesmith`) and its source (`rolesmith source add felix https://github.com/sunfmin/lore`), then run `rolesmith use {ROLE} --into claude-code` in {}",
        dir.display()
    );
    let args = ["use", ROLE, "--into", "claude-code", "--json"];
    succeed(dir, "rolesmith", &args, &fix).map(drop)
}
