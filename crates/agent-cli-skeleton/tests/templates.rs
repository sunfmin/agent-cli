//! Cargo reads every `Cargo.toml` in a git dependency's checkout to find the
//! package, so a template named `Cargo.toml` makes every cargo command in a
//! tool that takes agent-help from git print `error:`.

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

/// Each template's files, by path under `templates/`.
fn templates(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read templates") {
        let path = entry.expect("read templates").path();
        if path.is_dir() {
            templates(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// A section opened by a line ending in `{{#names}}` or `{{^names}}` is
/// closed by one ending in `{{/names}}`, the same names, each a capability:
/// a section left open or misnamed would drop code no test of one sample
/// shows.
#[test]
fn every_section_names_capabilities_and_closes() {
    let capabilities = ["db", "serve", "jobs", "stream"];
    let mut found = Vec::new();
    templates(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("templates"),
        &mut found,
    );
    for path in found {
        let text = std::fs::read_to_string(&path).expect("a template is text");
        let mut open: Vec<String> = Vec::new();
        for (number, line) in text.lines().enumerate() {
            let at = format!("{}:{}", path.display(), number + 1);
            let Some((_, marker)) = line.trim_end().rsplit_once("{{") else {
                continue;
            };
            let Some(marker) = marker.strip_suffix("}}") else {
                continue;
            };
            let (kind, names) = marker.split_at(marker.chars().next().map_or(0, char::len_utf8));
            match kind {
                "#" | "^" => {
                    for name in names.split('|') {
                        assert!(
                            capabilities.contains(&name),
                            "{at}: `{name}` is no capability"
                        );
                    }
                    open.push(names.to_owned());
                }
                "/" => assert_eq!(
                    open.pop().as_deref(),
                    Some(names),
                    "{at}: closes what is not open"
                ),
                _ => {}
            }
        }
        assert!(open.is_empty(), "{}: {open:?} never closed", path.display());
    }
}
