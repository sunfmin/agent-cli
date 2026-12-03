//! Cargo reads every `Cargo.toml` in a git dependency's checkout to find the
//! package, so a template named `Cargo.toml` makes every cargo command in a
//! tool that takes agent-help from git print `error:` (agent-cli#25).

use std::path::Path;

fn manifests(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("read templates") {
        let path = entry.expect("read templates").path();
        if path.is_dir() {
            manifests(&path, found);
        } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            found.push(path.display().to_string());
        }
    }
}

#[test]
fn no_template_is_named_cargo_toml() {
    let mut found = Vec::new();
    manifests(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("templates"),
        &mut found,
    );
    assert!(
        found.is_empty(),
        "cargo reads these as manifests in a git checkout; name them Cargo.toml.tmpl: {found:?}"
    );
}
