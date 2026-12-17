//! The reader of another command's answer: its kind, its version and its
//! fields, each refused with its code.

use agent_cli_runtime::{
    Refusal,
    input::{Format, Stamped, parse},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// A producing command's answer, as its pure crate declares it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct Moved {
    issue: u32,
    to: String,
}

impl Format for Moved {
    const KIND: &'static str = "tracker.moved";
    const VERSION: u32 = 2;
}

/// The same answer, its type forgetting `deny_unknown_fields`.
#[derive(Debug, Serialize, Deserialize)]
struct Lax {
    issue: u32,
}

impl Format for Lax {
    const KIND: &'static str = "tracker.lax";
    const VERSION: u32 = 1;
}

fn code<T: std::fmt::Debug>(read: Result<T, Refusal>) -> &'static str {
    read.expect_err("refused").code()
}

#[test]
fn a_producing_command_s_answer_is_read_back_as_its_type() {
    let moved = Moved {
        issue: 7,
        to: String::from("done"),
    };
    let printed = serde_json::to_string(&Stamped(moved.clone())).unwrap();
    let value: serde_json::Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(
        value,
        json!({"kind": "tracker.moved", "version": 2, "issue": 7, "to": "done"})
    );
    assert_eq!(parse::<Moved>(printed.as_bytes()), Ok(moved.clone()));
    // An answer type holds it stamped, and reads it back so.
    let stamped: Stamped<Moved> = serde_json::from_str(&printed).unwrap();
    assert_eq!(stamped.0, moved);
}

/// An answer that is no JSON object: it has no fields to stamp.
#[derive(Debug, Serialize, Deserialize)]
struct Bare(u32);

impl Format for Bare {
    const KIND: &'static str = "tracker.bare";
    const VERSION: u32 = 1;
}

#[test]
fn an_answer_that_is_no_json_object_is_not_printed_but_named() {
    let printed = serde_json::to_string(&Stamped(Bare(7)));
    assert_eq!(
        printed.expect_err("refused").to_string(),
        "tracker.bare is not a JSON object"
    );
}

#[test]
fn an_unknown_kind_version_or_field_is_refused_with_its_code() {
    let read = |value: serde_json::Value| parse::<Moved>(value.to_string().as_bytes());
    let fields = |kind: serde_json::Value, version: serde_json::Value| json!({"kind": kind, "version": version, "issue": 7, "to": "done"});
    assert_eq!(
        code(read(fields(json!("other.moved"), json!(2)))),
        "unknown_kind"
    );
    assert_eq!(
        code(read(json!({"version": 2, "issue": 7, "to": "done"}))),
        "unknown_kind"
    );
    assert_eq!(
        code(read(fields(json!("tracker.moved"), json!(3)))),
        "unknown_version"
    );
    assert_eq!(
        code(read(fields(json!("tracker.moved"), json!("2")))),
        "unknown_version"
    );
    let mut extra = fields(json!("tracker.moved"), json!(2));
    extra["by"] = json!("someone");
    let refused = read(extra).unwrap_err();
    assert_eq!(
        refused,
        Refusal::UnknownField {
            kind: String::from("tracker.moved"),
            field: String::from("by"),
        }
    );
    assert!(refused.fix().contains("tracker.moved"), "{}", refused.fix());
    // A type without `deny_unknown_fields` is held to it all the same.
    let lax = json!({"kind": "tracker.lax", "version": 1, "issue": 7, "by": "someone"});
    assert_eq!(
        code(parse::<Lax>(lax.to_string().as_bytes())),
        "unknown_field"
    );
}

#[test]
fn what_is_not_one_answer_is_refused_as_bad_input() {
    for text in [
        "",
        "{",
        "[1]",
        "{} {}",
        r#"{"kind": "tracker.moved", "version": 2, "issue": "7", "to": "done"}"#,
    ] {
        assert_eq!(code(parse::<Moved>(text.as_bytes())), "bad_input", "{text}");
    }
    let missing = agent_cli_runtime::input::read::<Moved>("/no/such/answer.json");
    assert_eq!(code(missing), "bad_input");
}

#[test]
fn a_stamped_answer_s_schema_is_its_type_s_with_its_kind_and_version_fixed() {
    use schemars::JsonSchema;
    assert_eq!(Stamped::<Moved>::schema_name(), "Stamped_Moved");
    let schema = schemars::schema_for!(Stamped<Moved>).to_value();
    assert_eq!(
        (
            &schema["properties"]["kind"],
            &schema["properties"]["version"]
        ),
        (&json!({"const": "tracker.moved"}), &json!({"const": 2}))
    );
    assert_eq!(schema["properties"]["to"], json!({"type": "string"}));
    let mut required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field.as_str().unwrap())
        .collect();
    required.sort_unstable();
    assert_eq!(required, ["issue", "kind", "to", "version"]);
}
