//! `agent-cli upgrade` and `add`: a tool made by `agent-cli new` brought to
//! this binary's skeleton, with one more capability for `add`. Each file the
//! skeleton writes is rewritten whole while it is still the skeleton's
//! ([`crate::generated`]); one the tool made its own is never written, only
//! named with what it lacks. Run again, it writes nothing more.

use crate::{
    Capability, Fault, File, Finding, Name, Pins, Plan, Refusal, Shape, Tree, VERSION,
    capabilities, drift, files, generated,
    generated::State,
    headed,
    record::{self, Record},
    sections_diff,
};

/// The first skeleton that heads its files: one made before is read by
/// comparing each file with what this skeleton writes.
const HEADED_SINCE: u32 = 3;

/// What a file of the skeleton is in the tool's repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Not there.
    Missing,
    /// The skeleton's, as this binary writes it.
    Current,
    /// The skeleton's, as an older skeleton or pin wrote it.
    Stale,
    /// Headed as the skeleton's, but edited.
    Edited,
    /// The tool's own.
    Own,
}

/// One file of the skeleton: what it is, and what this binary writes there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surveyed {
    pub kind: Kind,
    pub file: File,
}

/// A tool made by `agent-cli new`, as its repository records it.
pub(crate) struct Tool {
    /// Its name, checked by [`Name::parse`].
    pub(crate) name: String,
    pub(crate) record: Record,
    pub(crate) chosen: Vec<Capability>,
}

impl Tool {
    /// Its name, as the templates fill it.
    pub(crate) fn name(&self) -> Name<'_> {
        Name(&self.name)
    }

    /// What it chose beyond its capabilities, as its record says.
    pub(crate) fn shape(&self) -> Shape {
        Shape {
            release: self.record.release,
            in_repo: self.record.in_repo,
        }
    }
}

/// The tool `record` describes, its workspace's Cargo.toml `manifest`, or
/// every fault.
pub(crate) fn tool(record: Record, manifest: &str) -> Result<Tool, Vec<Fault>> {
    let mut faults = Vec::new();
    match record.skeleton {
        None => faults.push(Fault {
            code: Refusal::NoSkeleton,
            message: String::from(
                "agent-cli.toml records no `skeleton`: the tool was not made by `agent-cli new`",
            ),
            fix: String::from(
                "run `agent-cli doctor` for what it lacks, and make each change by hand",
            ),
        }),
        Some(skeleton) if skeleton > VERSION => faults.push(Fault {
            code: Refusal::NewerSkeleton,
            message: format!(
                "agent-cli.toml records skeleton {skeleton}; this agent-cli writes {VERSION}"
            ),
            fix: String::from(
                "install the newest agent-cli, `sunfmin/tap/agent-cli`, and run it again",
            ),
        }),
        Some(_) => {}
    }
    let name = record
        .name
        .as_deref()
        .or_else(|| first_member(manifest))
        .and_then(Name::parse)
        .map(|name| String::from(name.0));
    if name.is_none() {
        faults.push(Fault {
            code: Refusal::NoName,
            message: String::from(
                "agent-cli.toml names no tool, and Cargo.toml's first member is not `crates/<name>`",
            ),
            fix: String::from("add `name = \"<the tool's name>\"` to agent-cli.toml"),
        });
    }
    let chosen = capabilities(&record.with, &mut faults);
    match name {
        Some(name) if faults.is_empty() => Ok(Tool {
            name,
            record,
            chosen,
        }),
        _ => Err(faults),
    }
}

/// The first workspace member of `manifest`, `crates/<name>`, as its name.
pub(crate) fn first_member(manifest: &str) -> Option<&str> {
    let (_, members) = manifest.split_once("members = [")?;
    let (_, rest) = members.split_once("\"crates/")?;
    rest.split_once('"').map(|(name, _)| name)
}

/// What each file of the skeleton is in `tree`, for `tool` with `now` chosen,
/// and what this binary writes there pinned to `pins`, headed.
pub(crate) fn survey(
    tree: &impl Tree,
    tool: &Tool,
    now: &[Capability],
    pins: &Pins,
) -> Vec<Surveyed> {
    let current = headed(files(&tool.name(), now, tool.shape(), pins));
    let then = files(&tool.name(), &tool.chosen, tool.shape(), &pinned(tree));
    let unheaded = tool.record.skeleton.unwrap_or(VERSION) < HEADED_SINCE;
    let mut surveyed = Vec::new();
    for file in current {
        if file.seed {
            continue;
        }
        // What the tool's own choice wrote there, none for a file only the
        // capability added keeps.
        let old = then.iter().find(|old| old.path == file.path);
        let kind = match tree.read(&file.path) {
            None => Kind::Missing,
            Some(text) if text == file.contents => Kind::Current,
            Some(text) => match generated::state(&text) {
                (State::Skeleton, _) => Kind::Stale,
                (State::Edited, _) => Kind::Edited,
                (State::Own, body) if unheaded && old.is_some_and(|old| body == old.contents) => {
                    Kind::Stale
                }
                (State::Own, _) => Kind::Own,
            },
        };
        surveyed.push(Surveyed { kind, file });
    }
    surveyed
}

/// What `tree`'s files are pinned to: its Cargo.toml's agent-cli commit and
/// Flux revision; this binary's where it names none.
fn pinned(tree: &impl Tree) -> Pins {
    let mut pins = Pins::current();
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    for line in manifest.lines() {
        let rev = line
            .split_once("rev = \"")
            .and_then(|(_, rev)| rev.split_once('"'))
            .map(|(rev, _)| String::from(rev));
        match rev {
            Some(rev) if line.starts_with("agent-help = ") => pins.agent_cli = rev,
            Some(rev) if line.starts_with("flux-core = ") => pins.flux = rev,
            _ => {}
        }
    }
    pins
}

/// What `agent-cli upgrade` writes in `tree`, with `add` chosen too for
/// `agent-cli add`: each file of the skeleton still the skeleton's that this
/// binary writes otherwise, then `agent-cli.toml`; and a finding for each
/// file the tool made its own that the change would touch. Its files are
/// pinned to `pins`.
pub fn align(tree: &impl Tree, add: Option<&str>, pins: &Pins) -> Result<Plan, Vec<Fault>> {
    let text = tree.read(record::PATH);
    let record = text.as_deref().map(record::parse).unwrap_or_default();
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let tool = tool(record, &manifest)?;
    let mut with = tool.record.with.clone();
    with.extend(add.map(String::from));
    let mut faults = Vec::new();
    let now = capabilities(&with, &mut faults);
    if !faults.is_empty() {
        return Err(faults);
    }
    let older = tool.record.skeleton.unwrap_or(VERSION) < VERSION;
    let new_names: Vec<&str> = now.iter().map(|(name, _)| *name).collect();
    let mut plan = Plan {
        files: Vec::new(),
        findings: Vec::new(),
    };
    let then_pins = pinned(tree);
    let mut generated = Vec::new();
    let surveyed = survey(tree, &tool, &now, pins);
    let mut workspace = drift::workspace(tree, &surveyed);
    workspace.extend(drift::dropped(tree, &tool, &surveyed));
    for Surveyed { kind, file } in surveyed {
        if !matches!(kind, Kind::Own | Kind::Edited) {
            generated.push(file.path.clone());
        }
        match kind {
            Kind::Current => {}
            Kind::Missing | Kind::Stale => plan.files.push(file),
            Kind::Edited | Kind::Own => {
                let diff = sections_diff(
                    &tool.name(),
                    &tool.chosen,
                    &now,
                    tool.shape(),
                    &then_pins,
                    &file.path,
                );
                let chosen = match new_names.as_slice() {
                    [] => String::from("no capability"),
                    names => record::written(names),
                };
                let finding = format!(
                    "{} is the tool's own: agent-cli does not write it, and skeleton {VERSION} with {chosen} may change it",
                    file.path,
                );
                let fix = match (&diff, add) {
                    (Some(_), Some(capability)) => format!(
                        "apply `diff`, what `--with {capability}` changes there in what `agent-cli new` writes, from the repository's root: `git apply`, or by hand where the file no longer matches its context"
                    ),
                    _ => format!(
                        "bring in by hand what `agent-cli new {}{} --dir <scratch>{}` writes there",
                        tool.name,
                        match new_names.as_slice() {
                            [] => String::new(),
                            names => format!(" --with {}", names.join(",")),
                        },
                        if tool.record.in_repo {
                            " --in-repo"
                        } else {
                            ""
                        }
                    ),
                };
                if older || diff.is_some() {
                    plan.findings.push(Finding { finding, fix, diff });
                }
            }
        }
    }
    for drift in drift::pins(tree, &generated, pins)
        .into_iter()
        .chain(workspace)
    {
        plan.findings.push(Finding {
            diff: None,
            finding: drift.finding,
            fix: drift.fix,
        });
    }
    let rewritten = record::rewrite(
        text.as_deref().unwrap_or_default(),
        &tool.name,
        VERSION,
        &new_names,
    );
    if text.as_deref() != Some(rewritten.as_str()) {
        plan.files.push(File {
            path: String::from(record::PATH),
            contents: rewritten,
            executable: false,
            seed: true,
        });
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::align;
    use crate::{File, Home, Pins, Target, Written, drift, generated, plan};

    /// A root manifest the tool made its own that lacks a dependency the
    /// skeleton's member manifests take from the workspace: `upgrade` writes
    /// the member, never the root, and names the line the root lacks;
    /// `doctor` names it on the tree upgrade left, and nothing once the root
    /// has it.
    #[test]
    fn a_workspace_dependency_the_tool_s_own_root_lacks_is_a_finding_naming_its_line() {
        let serve = [String::from("serve")];
        let made = plan(
            "demo",
            &serve,
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let mut root = String::new();
        let mut files: Vec<File> = made
            .files
            .into_iter()
            .filter(|file| file.path != "crates/demo-core/Cargo.toml")
            .map(|file| match file.path.as_str() {
                "Cargo.toml" => {
                    root = generated::state(&file.contents).1;
                    let contents = root.replace("schemars = \"1\"\n", "");
                    File { contents, ..file }
                }
                _ => file,
            })
            .collect();
        let expected = (
            "crates/demo-core/Cargo.toml takes `schemars` from the workspace, and Cargo.toml, the tool's own, has no `schemars` in [workspace.dependencies]",
            "add `schemars = \"1\"` under [workspace.dependencies] in Cargo.toml, as the skeleton's writes it",
        );
        let upgraded = align(&Written(&files), None, &Pins::current()).unwrap();
        let written: Vec<&str> = upgraded.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(written, ["crates/demo-core/Cargo.toml"]);
        let named: Vec<_> = upgraded
            .findings
            .iter()
            .map(|f| (f.finding.as_str(), f.fix.as_str()))
            .collect();
        assert!(named.contains(&expected), "{named:?}");
        files.extend(upgraded.files);
        let workspace = |files: &[File]| -> Vec<(String, String)> {
            drift::doctor(&Written(files), &Pins::current())
                .into_iter()
                .filter(|d| d.rule == drift::Rule::WorkspaceDependency)
                .map(|d| (d.finding, d.fix))
                .collect()
        };
        assert_eq!(
            workspace(&files),
            [(String::from(expected.0), String::from(expected.1))]
        );
        files
            .iter_mut()
            .filter(|f| f.path == "Cargo.toml")
            .for_each(|f| f.contents = root.clone());
        assert_eq!(workspace(&files), []);
    }

    /// A core manifest still the skeleton's that this skeleton writes with
    /// no `schemars` (only a tool with serve takes it), and a core source
    /// the tool made its own that still derives `schemars::JsonSchema`, as
    /// an older skeleton wrote it for every tool: `upgrade` writes the
    /// manifest and names the dependency, the manifest and the source;
    /// `doctor` names the same on the tree upgrade left, and nothing once
    /// the source no longer uses it.
    #[test]
    fn a_dependency_the_skeleton_s_manifest_drops_that_an_own_source_uses_is_a_finding() {
        let mut files = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap()
        .files;
        let (core, lib) = ("crates/demo-core/Cargo.toml", "crates/demo-core/src/lib.rs");
        let mut new_lib = String::new();
        // As skeleton 8 wrote them for a tool without serve: the manifest
        // the skeleton's, the source the tool's own.
        for file in files.iter_mut() {
            let body = generated::state(&file.contents).1;
            if file.path == core {
                let serde = "serde.workspace = true\n";
                let old = body.replace(serde, &format!("{serde}schemars.workspace = true\n"));
                file.contents = generated::headed(core, &old);
            } else if file.path == lib {
                let derive = "#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]\n";
                let schema = "#[cfg_attr(not(flux), derive(schemars::JsonSchema))]\n";
                file.contents = body.replace(derive, &format!("{derive}{schema}"));
                new_lib = body;
            }
        }
        let expected = (
            format!(
                "{core}, the skeleton's, takes no `schemars` as skeleton {} writes it, and {lib}, the tool's own, still uses it: the crate does not build",
                crate::VERSION
            ),
            format!(
                "drop each use of `schemars` from {lib}, as skeleton {} writes the crate's sources, or make {core} the tool's own (delete its header line) and keep `schemars.workspace = true` in it",
                crate::VERSION
            ),
        );
        let upgraded = align(&Written(&files), None, &Pins::current()).unwrap();
        assert!(upgraded.files.iter().any(|f| f.path == core));
        assert!(
            upgraded
                .findings
                .iter()
                .any(|f| (&f.finding, &f.fix) == (&expected.0, &expected.1)),
            "{:?}",
            upgraded.findings
        );
        for file in upgraded.files {
            files.retain(|had| had.path != file.path);
            files.push(file);
        }
        let dropped = |files: &[File]| -> Vec<(String, String, Vec<String>)> {
            drift::doctor(&Written(files), &Pins::current())
                .into_iter()
                .filter(|d| d.rule == drift::Rule::DroppedDependency)
                .map(|d| (d.finding, d.fix, d.files))
                .collect()
        };
        let both = vec![String::from(core), String::from(lib)];
        assert_eq!(dropped(&files), [(expected.0, expected.1, both)]);
        files
            .iter_mut()
            .filter(|f| f.path == lib)
            .for_each(|f| f.contents = new_lib.clone());
        assert_eq!(dropped(&files), []);
    }

    /// A tool of this skeleton whose file lost only its header made that
    /// file its own: `upgrade` does not write it back, whatever it holds.
    #[test]
    fn a_current_skeleton_s_file_without_its_header_is_the_tool_s_own() {
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| match file.path.as_str() {
                "gate.sh" => File {
                    contents: generated::state(&file.contents).1,
                    ..file
                },
                _ => file,
            })
            .collect();
        let plan = align(&Written(&files), None, &Pins::current()).unwrap();
        let written: Vec<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
        assert!(written.is_empty(), "{written:?}");
    }
}
