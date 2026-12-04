//! Homebrew's `sunfmin/tap`, as `agent-cli new` reads it: the commit this
//! machine's clone of the tap is at, which a new tool's CI installs the fits
//! from. It reads, and changes nothing.

use std::path::Path;

use serde_json::Value;

use crate::program::run;

/// The tap, which every program a tool's gate needs is installed from.
pub(crate) const TAP: &str = "sunfmin/tap";

/// The commit of this machine's clone of the tap, as `brew tap-info`
/// answers it; none when brew answers none.
pub(crate) fn rev() -> Option<String> {
    let ran = run(Path::new("."), "brew", &["tap-info", "--json", TAP]).ok()?;
    let answer: Value = serde_json::from_str(&ran.stdout).ok()?;
    let head = answer[0]["HEAD"].as_str()?;
    let full = head.len() == 40 && head.bytes().all(|byte| byte.is_ascii_hexdigit());
    (ran.ok && full).then(|| head.to_owned())
}
