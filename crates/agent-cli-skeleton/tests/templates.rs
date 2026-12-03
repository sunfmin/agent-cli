//! A crate that depends on agent-cli by git has cargo parse every file named
//! `Cargo.toml` in the checkout; a template full of `{{name}}` is not TOML,
//! and cargo prints its errors in every build of that crate (agent-cli#27).

use std::path::Path;

fn manifests(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("the templates directory") {
        let path = entry.expect("a template").path();
        if path.is_dir() {
            manifests(&path, found);
        } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            found.push(path.display().to_string());
        }
    }
}

#[test]
fn no_template_is_named_like_a_cargo_manifest() {
    let mut found = Vec::new();
    manifests(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("templates"),
        &mut found,
    );
    assert!(
        found.is_empty(),
        "cargo reads these as manifests: {found:?}"
    );
}
