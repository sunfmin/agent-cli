//! `skills/agent-cli/SKILL.md` is generated: its front matter, then what
//! `agent-cli help all` prints. Nobody edits it by hand.

use std::{fs, path::Path, process::Command};

use agent_cli_rules::REWRITE;

#[test]
fn the_skill_is_what_the_binary_writes() {
    let output = Command::new(env!("CARGO_BIN_EXE_agent-cli"))
        .args(["help", "all"])
        .output()
        .expect("agent-cli runs");
    assert!(output.status.success(), "agent-cli help all failed");
    let manual = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let skill = agent_cli_rules::skill(&manual);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/agent-cli/SKILL.md");
    if std::env::var("AGENT_CLI_SKILL").as_deref() == Ok("write") {
        fs::write(&path, &skill).expect("SKILL.md is written");
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == skill,
        "skills/agent-cli/SKILL.md differs from what `agent-cli help all` writes; it is never edited by hand: change the help, then run `{REWRITE}`"
    );
}
