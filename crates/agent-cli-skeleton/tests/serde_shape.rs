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
