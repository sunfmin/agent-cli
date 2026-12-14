//! agent-cli's own `Request` and `Answer` keep the JSON `agent-cli help
//! handle` gives every tool's, and each reads back as it was written.

use agent_cli_skeleton::{
    Fault, Finding, Refusal,
    command::{Answer, Refused, Request},
    drift::{Drift, Rule},
};
use serde_json::{Value, json};

/// `value` is written as `json`, and `json` read as `value`.
fn same<T>(value: T, json: Value)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_value(&value).unwrap(), json);
    assert_eq!(serde_json::from_value::<T>(json).unwrap(), value);
}

#[test]
fn a_request_is_its_command_s_name_beside_its_fields() {
    same(
        Request::New {
            name: "plans".into(),
            desc: "Plans the week".into(),
            when: "Use when planning".into(),
            dir: "plans".into(),
            with: vec!["db".into()],
            release: true,
            in_repo: false,
            dry_run: true,
        },
        json!({"command": "new", "name": "plans", "desc": "Plans the week", "when": "Use when planning", "dir": "plans", "with": ["db"], "release": true, "in_repo": false, "dry_run": true}),
    );
    same(
        Request::Next {
            dir: ".".into(),
            all: true,
        },
        json!({"command": "next", "dir": ".", "all": true}),
    );
}

fn drift() -> Drift {
    Drift {
        rule: Rule::RemoteShell,
        finding: "it runs ssh".into(),
        fix: "pipe".into(),
        files: vec!["src/lib.rs".into()],
    }
}

#[test]
fn an_answer_is_its_fields_alone() {
    let finding = |diff: Option<&str>| Finding {
        finding: "f".into(),
        fix: "x".into(),
        diff: diff.map(String::from),
    };
    same(
        Answer::Written {
            written: vec!["plans/gate.sh".into()],
            findings: vec![finding(None), finding(Some("d"))],
        },
        json!({"written": ["plans/gate.sh"], "findings": [{"finding": "f", "fix": "x"}, {"finding": "f", "fix": "x", "diff": "d"}]}),
    );
    same(
        Answer::doctor(vec![drift(), drift()]),
        json!({
            "findings": vec![json!({"rule": "remote_shell", "finding": "it runs ssh", "fix": "pipe", "files": ["src/lib.rs"]}); 2],
            "counts": {"remote_shell": 2},
        }),
    );
    for all in [true, false] {
        for drifts in [vec![], vec![drift()]] {
            let answer = Answer::next("agent-cli 1".into(), &drifts, all);
            let json = serde_json::to_value(&answer).unwrap();
            assert_eq!(json.get("tasks").is_some(), all, "{json}");
            assert_eq!(json.get("task").is_some(), !all, "{json}");
            same(answer, json);
        }
    }
}

#[test]
fn a_refusal_names_its_faults_and_a_failure_has_none() {
    let fault = Fault {
        code: Refusal::NotADirectory,
        message: "a file".into(),
        fix: "another".into(),
    };
    let json = json!({"code": "not_a_directory", "message": "a file", "fix": "another"});
    let refused = |faults: Vec<Fault>| Answer::Refused(Refused::from(faults));
    same(
        refused(vec![fault.clone()]),
        json!({"error": "a file", "faults": [json]}),
    );
    same(
        refused(vec![fault.clone(), fault]),
        json!({"error": "2 faults: see each one's fix", "faults": [json, json]}),
    );
    let failed = Answer::Refused(Refused::from(String::from("no")));
    assert_eq!(failed.exit_code(), 1);
    same(failed, json!({"error": "no"}));
    assert_eq!(Answer::doctor(vec![drift()]).exit_code(), 0);
}

/// The code the JSON carries is the one the help's table lists.
#[test]
fn a_code_s_json_is_its_name_in_the_help() {
    fn named<T: agent_help::Table + serde::de::DeserializeOwned>() {
        for entry in T::ENTRIES {
            let code: T = serde_json::from_value(json!(entry.name)).unwrap();
            assert_eq!(code.entry().name, entry.name);
        }
    }
    named::<Refusal>();
    named::<Rule>();
}
