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

/// The tool's binary crate, of the crates with `src/main.rs` that are not
/// pure: the one; of several, the one whose package's name is the prefix of
/// every pure crate's (`x` of `x-core`); when none or more than one is, the
/// error lists them all, by package (else directory), for none to be named.
pub fn binary(crates: &[Crate]) -> Result<Option<&Crate>, Vec<String>> {
    let binaries: Vec<&Crate> = crates.iter().filter(|krate| krate.binary()).collect();
    if binaries.len() < 2 {
        return Ok(binaries.first().copied());
    }
    let pure: Vec<String> = crates
        .iter()
        .filter_map(|krate| krate.pure().then(|| krate.package()).flatten())
        .collect();
    let prefixing: Vec<&Crate> = binaries
        .iter()
        .copied()
        .filter(|krate| {
            krate.package().is_some_and(|binary| {
                !pure.is_empty()
                    && pure
                        .iter()
                        .all(|name| name.starts_with(&format!("{binary}-")))
            })
        })
        .collect();
    match prefixing[..] {
        [one] => Ok(Some(one)),
        _ => Err(binaries
            .iter()
            .map(|krate| krate.package().unwrap_or_else(|| krate.dir.clone()))
            .collect()),
    }
}

/// The tool's name, as `crates` give it: the first `[[bin]]`'s, else the
/// package's of its `binary` crate, never a pure crate's; else the root's
/// first member's, else the root package's. When `binary` names none of
/// several, the error lists them.
pub fn tool_name(crates: &[Crate]) -> Result<Option<String>, Vec<String>> {
    if let Some(bin) = crates
        .iter()
        .find_map(|krate| named(&krate.manifest, "[[bin]]"))
    {
        return Ok(Some(bin));
    }
    let root = crates.iter().find(|krate| krate.dir.is_empty());
    Ok(binary(crates)?
        .and_then(Crate::package)
        .or_else(|| root.and_then(|root| first_member(&root.manifest).map(String::from)))
        .or_else(|| root.and_then(Crate::package)))
}

/// The first workspace member of `manifest`, `crates/<name>`, as its name.
pub fn first_member(manifest: &str) -> Option<&str> {
    let (_, members) = manifest.split_once("members = [")?;
    let (_, rest) = members.split_once("\"crates/")?;
    rest.split_once('"').map(|(name, _)| name)
}

/// The `name` the first table headed `header` in `manifest` gives.
fn named(manifest: &str, header: &str) -> Option<String> {
    field(manifest, header, "name")
}

/// The package's `description` in `manifest`: for a tool made by hand, the
/// one home of its one sentence (`agent-cli help release`).
pub fn description(manifest: &str) -> Option<String> {
    field(manifest, "[package]", "description")
}

/// The one-line string `key` of the table under `header` in `manifest`.
fn field(manifest: &str, header: &str, key: &str) -> Option<String> {
    let (_, table) = manifest.split_once(header)?;
    // The header's own line is left empty; the table ends at the next one.
    for line in table.lines() {
        let line = line.trim_start();
        if line.starts_with('[') {
            return None;
        }
        if line
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
        {
            let (_, value) = line.split_once('"')?;
            return value.split_once('"').map(|(value, _)| String::from(value));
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

/// Each dependency `manifest` takes from the workspace, in any of its
/// dependency sections: `<dep>.workspace = true`, an inline table, or a table
/// of its own, `[dependencies.<dep>]`. An inline table that goes on past its
/// first line counts, whatever it holds: a line of the root too many is a
/// warning, one too few a tree that does not build.
pub fn inherited(manifest: &str) -> Vec<String> {
    let mut taken = Vec::new();
    for (name, line) in dependencies(manifest) {
        if line.contains("workspace") || (line.contains('{') && !line.contains('}')) {
            taken.push(String::from(name.trim_matches('"')));
        }
    }
    for header in manifest.lines().map(str::trim) {
        if header.starts_with('[')
            && let Some((_, name)) = header.split_once("dependencies.")
            && entries(manifest, |section| section == header)
                .iter()
                .any(|(key, _)| *key == "workspace")
        {
            taken.push(String::from(name.trim_matches(['"', ']'])));
        }
    }
    taken
}

/// The root manifest `root`, as the skeleton's template writes it, giving in
/// `[workspace.dependencies]` only what `taken` names: each other line is
/// left out, with the comment right above it.
pub fn giving(root: &str, taken: &[String]) -> String {
    let mut given = String::new();
    let mut comment = String::new();
    let mut within = false;
    for line in root.split_inclusive('\n') {
        if within && line.starts_with('#') {
            comment.push_str(line);
            continue;
        }
        let entry = line.split_once(" = ").filter(|_| within);
        if line.starts_with('[') {
            within = line.trim_end() == "[workspace.dependencies]";
        }
        if entry.is_none_or(|(name, _)| taken.iter().any(|taken| taken == name)) {
            given.push_str(&comment);
            given.push_str(line);
        }
        comment.clear();
    }
    given.push_str(&comment);
    given
}

#[cfg(test)]
mod tests {
    /// A dependency is taken from the workspace in each form cargo reads; one
    /// with a source of its own, or only named in a comment or a feature, is
    /// not.
    #[test]
    fn a_manifest_takes_from_the_workspace_in_any_form() {
        for taken in [
            "[dependencies]\nschemars.workspace = true\n",
            "[dev-dependencies]\nschemars = { workspace = true, features = [\n    \"x\",\n] }\n",
            "[dependencies]\nschemars = {\n    workspace = true,\n}\n",
            "[target.'cfg(unix)'.dependencies]\nschemars = { workspace = true }\n",
            "[build-dependencies.schemars]\nfeatures = [\"x\"]\nworkspace = true\n",
        ] {
            let names = super::inherited(taken);
            assert!(names.iter().any(|name| name == "schemars"), "{taken}");
        }
        for not in [
            "[dependencies]\nschemars = \"1\"\n# schemars.workspace = true\n",
            "[dependencies]\nschemars = { version = \"1\" }\n",
            "[dependencies.schemars]\nversion = \"1\"\n[lints]\nworkspace = true\n",
            "[features]\nx = [\"schemars/workspace\"]\n",
        ] {
            assert!(super::inherited(not).is_empty(), "{not}");
        }
    }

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
