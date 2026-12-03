//! The real binary: what it prints on stdout and how it exits.

use std::process::Command;

/// The binary cargo built for these tests.
const BINARY: &str = env!("CARGO_BIN_EXE_{{name}}");

/// Runs the binary with `args`: its stdout, as JSON, and its exit code.
fn run(args: &[&str]) -> (serde_json::Value, i32) {
    let output = Command::new(BINARY)
        .args(args)
        .output()
        .expect("the binary runs");
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let answer = serde_json::from_str(&stdout).expect("one JSON object");
    (answer, output.status.code().expect("the binary exits"))
}

#[test]
fn doctor_answers_its_findings_and_exits_0() {
    assert_eq!(run(&["doctor"]), (serde_json::json!({ "findings": [] }), 0));
}

#[test]
fn an_unknown_argument_is_refused_with_its_fix_and_exits_2() {
    let (answer, code) = run(&["doctor", "--nope"]);
    assert_eq!(code, 2);
    assert_eq!(answer["faults"][0]["code"], "usage");
    assert!(
        answer["error"].as_str().unwrap().contains("--nope"),
        "{answer}"
    );
    assert!(
        answer["faults"][0]["fix"]
            .as_str()
            .unwrap()
            .contains("--help"),
        "{answer}"
    );
}
