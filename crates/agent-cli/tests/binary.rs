//! The real binary: what it prints on stdout and how it exits, and the skill
//! generated from it.

use std::{fs, path::Path, process::Command};

/// Runs `agent-cli` with `args`: its stdout and its exit code.
fn run(args: &[&str]) -> (String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_agent-cli"))
        .args(args)
        .output()
        .expect("agent-cli runs");
    (
        String::from_utf8(output.stdout).expect("stdout is UTF-8"),
        output.status.code().expect("agent-cli exits"),
    )
}

#[test]
fn help_answers_the_index_naming_every_topic() {
    let (stdout, code) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("# `agent-cli`\n"), "{stdout}");
    for topic in ["output", "diagnose", "release", "checklist"] {
        assert!(
            stdout.contains(&format!("- `agent-cli help {topic}`: ")),
            "{topic} missing from the index:\n{stdout}"
        );
    }
    assert_eq!(run(&["-h"]), (stdout.clone(), 0));
    assert_eq!(run(&["help"]), (stdout, 0));
}

#[test]
fn version_answers_the_stamped_version() {
    let (stdout, code) = run(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(
        stdout,
        format!("agent-cli {}\n", env!("AGENT_CLI_VERSION")),
        "{stdout}"
    );
    assert_eq!(run(&["-V"]), (stdout, 0));
}

#[test]
fn help_all_answers_every_topic_whole() {
    let (stdout, code) = run(&["help", "all"]);
    assert_eq!(code, 0);
    let (release, _) = run(&["help", "release"]);
    let body = release.split_once('\n').expect("a title, then the topic").1;
    assert!(stdout.contains(body.trim()), "{stdout}");
    assert!(stdout.contains("cargo-xwin"), "{stdout}");
}

#[test]
fn an_unknown_topic_is_one_json_error_naming_the_topics_there_are() {
    let (stdout, code) = run(&["help", "nope"]);
    assert_eq!(code, 1);
    let answer: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    let error = answer["error"].as_str().expect("an error");
    assert!(
        error.contains("nope") && error.contains("release"),
        "{error}"
    );
}

#[test]
fn an_unknown_argument_is_one_json_error() {
    let (stdout, code) = run(&["--nope"]);
    assert_eq!(code, 1);
    let answer: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    assert!(
        answer["error"]
            .as_str()
            .expect("an error")
            .contains("--nope")
    );
}

/// The command that rewrites `skills/agent-cli/SKILL.md` from the binary.
const REWRITE: &str = "AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary";

/// `skills/agent-cli/SKILL.md` is generated: its front matter, then what
/// `agent-cli help all` prints. Nobody edits it by hand.
#[test]
fn the_skill_is_what_the_binary_writes() {
    let (manual, code) = run(&["help", "all"]);
    assert_eq!(code, 0, "agent-cli help all failed");
    let skill = format!(
        "---\n# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `{REWRITE}`.\nname: agent-cli\ndescription: How every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Use whenever the user wants to build or design a new CLI or command-line tool, whatever it does and whether or not they mention agents or Rust, wants a new subcommand, or is deciding a CLI's output, errors, help or release. Load it together with any general design skill, since it fixes the language and structure those leave open.\n---\n\n{manual}"
    );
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
