//! `agent-cli help handle` says how the skeleton's `Request`, `Answer` and
//! `Refusal` are serialized, so an agent need not read the template for it:
//! each serde attribute it names is the one the core template puts on that
//! type.

use std::path::Path;

/// Each type of the core template, with the serde attribute it carries.
const SHAPES: &[(&str, &str)] = &[
    (
        "Request",
        r#"#[serde(tag = "command", rename_all = "snake_case")]"#,
    ),
    ("Answer", "#[serde(untagged)]"),
    ("Refusal", r#"#[serde(rename_all = "snake_case")]"#),
];

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

#[test]
fn the_help_names_each_type_s_serde_attribute_as_the_template_has_it() {
    let template = read("templates/core/src/lib.rs");
    let help = read("../agent-cli-rules/src/help/handle.md");
    for (name, attribute) in SHAPES {
        let declaration = format!("pub enum {name} {{");
        let at = template
            .find(&declaration)
            .unwrap_or_else(|| panic!("the core template declares `{declaration}`"));
        // The attributes stand just above the declaration, after its doc.
        let above: Vec<&str> = template[..at].lines().rev().take(6).collect();
        assert!(
            above.contains(attribute),
            "the core template's {name} carries {attribute}; if it changed, change agent-cli help handle with it"
        );
        assert!(
            help.contains(&format!("`{attribute}`")),
            "agent-cli help handle names {name}'s {attribute}, as the core template has it"
        );
    }
}

/// A command with verbs and fields common to every verb, declared as
/// `agent-cli help handle` says: the fields beside the verb enum, flattened.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
enum Request {
    Store {
        #[serde(flatten)]
        verb: StoreVerb,
        dir: Option<String>,
    },
}

#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
enum StoreVerb {
    Push { dry_run: bool },
}

#[test]
fn the_help_s_verbs_with_common_fields_print_as_one_object_as_serde_writes_it() {
    let help = read("../agent-cli-rules/src/help/handle.md");
    let declaration = "`Store { #[serde(flatten)] verb: StoreVerb, dir: Option<String> }`";
    let example = r#"`{"command": "store", "verb": "push", "dry_run": false, "dir": null}`"#;
    assert!(
        help.contains(declaration) && help.contains(example),
        "agent-cli help handle shows {declaration} as {example}; if either changed, change this test's types with it"
    );
    let json: serde_json::Value = serde_json::from_str(example.trim_matches('`')).unwrap();
    let request = Request::Store {
        verb: StoreVerb::Push { dry_run: false },
        dir: None,
    };
    assert_eq!(serde_json::to_value(&request).unwrap(), json);
    assert_eq!(serde_json::from_value::<Request>(json).unwrap(), request);
    // The help's word that Flux checks `flatten` in a core crate rests on the
    // template's own: its `Purge` flattens `Confirm` in.
    let template = read("templates/core/src/lib.rs");
    assert!(
        template.contains("#[serde(flatten)]\n        confirm: Confirm,"),
        "the core template's Purge flattens Confirm in, which agent-cli help handle cites"
    );
}
