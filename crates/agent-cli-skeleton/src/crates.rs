//! A tool's crates, read from their manifests and `src/`, without a build:
//! which is pure, which is the effect crate and which the binary's, what
//! each is named and what it depends on. Only the forms of a manifest cargo
//! and `agent-cli new` write are read, line by line.

use crate::Tree;

/// A crate of a tool's repository, or the workspace's root.
pub struct Crate {
    /// Its directory, ending in `/`; empty at the repository's root.
    pub dir: String,
    /// What its `Cargo.toml` holds.
    pub manifest: String,
    /// What its `src/main.rs` holds, if it has one.
    pub main: Option<String>,
    /// Whether it has a `src/lib.rs`.
    lib: bool,
}

/// The repository's root, then each crate of `crates/`, that has a manifest.
pub fn read(tree: &impl Tree) -> Vec<Crate> {
    let mut dirs = vec![String::new()];
    for krate in tree.entries("crates") {
        dirs.push(format!("crates/{krate}/"));
    }
    let mut crates = Vec::new();
    for dir in dirs {
        if let Some(manifest) = tree.read(&format!("{dir}Cargo.toml")) {
            crates.push(Crate {
                manifest,
                main: tree.read(&format!("{dir}src/main.rs")),
                lib: tree.read(&format!("{dir}src/lib.rs")).is_some(),
                dir,
            });
        }
    }
    crates
}

impl Crate {
    /// Its manifest's path.
    pub fn path(&self) -> String {
        format!("{}Cargo.toml", self.dir)
    }

    /// Its package's name, none for a workspace's root alone.
    pub fn package(&self) -> Option<String> {
        named(&self.manifest, "[package]")
    }

    /// Whether it is a pure crate, one Flux checks.
    pub fn pure(&self) -> bool {
        self.manifest.contains("[package.metadata.flux]")
    }

    /// Whether it is an effect library crate: a library with no binary, not
    /// pure.
    pub fn effect(&self) -> bool {
        !self.pure() && self.lib && self.main.is_none()
    }

    /// Whether it is a binary crate.
    pub fn binary(&self) -> bool {
        !self.pure() && self.main.is_some()
    }

    /// The store drivers, `rusqlite` and `postgres`, that the crate takes.
    pub fn drivers(&self) -> Vec<&'static str> {
        ["rusqlite", "postgres"]
            .into_iter()
            .filter(|driver| {
                self.manifest.lines().any(|line| {
                    line.trim_start()
                        .strip_prefix(driver)
                        .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']))
                })
            })
            .collect()
    }
}

/// The tool's name, as `crates` give it: its binary's, the first `[[bin]]`'s
/// or the package's that has `src/main.rs`, never a pure crate's, which has
/// neither; else the root's first member's, else the root package's.
pub fn tool_name(crates: &[Crate]) -> Option<String> {
    let root = crates.iter().find(|krate| krate.dir.is_empty());
    crates
        .iter()
        .find_map(|krate| named(&krate.manifest, "[[bin]]"))
        .or_else(|| {
            crates
                .iter()
                .find_map(|krate| krate.main.as_ref().and_then(|_| krate.package()))
        })
        .or_else(|| root.and_then(|root| first_member(&root.manifest).map(String::from)))
        .or_else(|| root.and_then(Crate::package))
}

/// The first workspace member of `manifest`, `crates/<name>`, as its name.
pub fn first_member(manifest: &str) -> Option<&str> {
    let (_, members) = manifest.split_once("members = [")?;
    let (_, rest) = members.split_once("\"crates/")?;
    rest.split_once('"').map(|(name, _)| name)
}

/// The `name` the first table headed `header` in `manifest` gives.
fn named(manifest: &str, header: &str) -> Option<String> {
    let (_, table) = manifest.split_once(header)?;
    // The header's own line is left empty; the table ends at the next one.
    for line in table.lines() {
        let line = line.trim_start();
        if line.starts_with('[') {
            return None;
        }
        if line.starts_with("name") {
            let (_, name) = line.split_once('"')?;
            return name.split_once('"').map(|(name, _)| String::from(name));
        }
    }
    None
}

/// Whether `manifest` takes agent-cli-runtime's feature `cluster`: in its
/// inline table, over as many lines as it spans, or in a table of its own,
/// `[dependencies.agent-cli-runtime]`. The runtime's own manifest, which
/// takes itself for its tests, does not: its repository's `tests/postgres.sh`
/// is the one `new` heads and writes, not a copy, and a header there would be
/// written twice into every tool.
pub fn clustered(manifest: &str) -> bool {
    if named(manifest, "[package]").as_deref() == Some("agent-cli-runtime") {
        return false;
    }
    let mut within = false;
    let mut open = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && !open {
            within = line.ends_with(".agent-cli-runtime]");
            continue;
        }
        let entry = line
            .strip_prefix("agent-cli-runtime")
            .is_some_and(|rest| rest.trim_start().starts_with(['=', '.']));
        if entry {
            open = line.contains('{') && !line.contains('}');
        } else if open {
            open = !line.contains('}');
        } else if !within {
            continue;
        }
        if line.contains("\"cluster\"") && !line.starts_with('#') {
            return true;
        }
    }
    false
}

/// Each dependency of `manifest`, in any of its dependency sections: its
/// name and its line.
pub fn dependencies(manifest: &str) -> Vec<(&str, &str)> {
    entries(manifest, |section| section.ends_with("dependencies]"))
}

/// Each entry of the sections of `manifest` that `section` takes: its name
/// and its line, trimmed.
pub fn entries(manifest: &str, section: impl Fn(&str) -> bool) -> Vec<(&str, &str)> {
    let mut within = false;
    let mut found = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            within = section(line);
        } else if within
            && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=')
        {
            found.push((name.split('.').next().unwrap_or_default().trim(), line));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    /// The runtime's `cluster` is taken in an inline table, on one line or
    /// several, or in a table of its own; a feature that names it, another
    /// dependency's, or the runtime's own manifest taking itself, is not.
    #[test]
    fn a_manifest_takes_the_cluster_in_any_form_of_its_dependency() {
        for taken in [
            "[workspace.dependencies]\nagent-cli-runtime = { git = \"x\", features = [\"cluster\"] }\n",
            "[dependencies]\nagent-cli-runtime = { workspace = true, features = [\n    \"db\",\n    \"cluster\",\n] }\n",
            "[dev-dependencies.agent-cli-runtime]\nworkspace = true\nfeatures = [\"cluster\"]\n",
        ] {
            assert!(super::clustered(taken), "{taken}");
        }
        for not in [
            "[dependencies]\nagent-cli-runtime.workspace = true\nother = { features = [\"cluster\"] }\n",
            "[dev-dependencies.agent-cli-runtime]\nworkspace = true\n[dependencies.other]\nfeatures = [\"cluster\"]\n",
            "[features]\nlocal = [\"agent-cli-runtime/cluster\"]\n",
            "[dependencies]\nagent-cli-runtime = { workspace = true }\n# features = [\"cluster\"]\n",
            include_str!("../../agent-cli-runtime/Cargo.toml"),
        ] {
            assert!(!super::clustered(not), "{not}");
        }
    }
}
