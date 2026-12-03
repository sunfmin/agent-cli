//! No template is a file cargo takes for a manifest: cargo reads every
//! `Cargo.toml` in a git dependency's checkout to find its packages, so a
//! template named `Cargo.toml` prints errors in every tool that depends on
//! agent-help by git.

use std::{fs, path::Path};

#[test]
fn no_template_is_named_cargo_toml() {
    let mut manifests = Vec::new();
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("templates")];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).expect("templates/ is readable") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
                manifests.push(path);
            }
        }
    }
    assert!(
        manifests.is_empty(),
        "templates named Cargo.toml, which cargo reads as manifests in a git dependency; name them Cargo.toml.tmpl: {manifests:?}"
    );
}
