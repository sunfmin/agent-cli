//! The real binary: what it prints on stdout and how it exits.

use std::process::Command;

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
    for topic in ["output", "release", "checklist"] {
        assert!(
            stdout.contains(&format!("- `agent-cli help {topic}`: ")),
            "{topic} missing from the index:\n{stdout}"
        );
    }
    assert_eq!(run(&["-h"]), (stdout.clone(), 0));
    assert_eq!(run(&["help"]), (stdout, 0));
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
