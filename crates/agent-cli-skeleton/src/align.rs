//! `agent-cli upgrade` and `add`: a tool made by `agent-cli new` brought to
//! this binary's skeleton, with one more capability for `add`. Each file the
//! skeleton writes is rewritten whole while it is still the skeleton's
//! ([`crate::generated`]); one the tool made its own, a seed among them, is
//! never written, only named with what it lacks, and, where this skeleton
//! changes it, with that change as a diff. Run again, it writes nothing more.

use crate::{
    Capability, Fault, File, Finding, History, Name, Pins, Plan, Refusal, Shape, Tree, VERSION,
    capabilities, diff, drift, files, generated,
    generated::State,
    headed,
    record::{self, Record},
    sections_diff, written_at,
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
    /// Unheaded, where only what the tool's manifest takes keeps the file:
    /// a copy of agent-cli's made by hand, never the tool's own.
    Copied,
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
    /// Whether a manifest of it takes agent-cli-runtime's `cluster`.
    pub(crate) cluster: bool,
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
            cluster: self.cluster,
        }
    }
}

/// The tool `record` describes in `tree`, or every fault.
pub(crate) fn tool(record: Record, tree: &impl Tree) -> Result<Tool, Vec<Fault>> {
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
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
        .or_else(|| first_member(&manifest))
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
            cluster: drift::manifests(tree)
                .iter()
                .any(|(_, manifest)| drift::clustered(manifest)),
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
/// and what this binary writes there pinned to `pins`, headed. A headed file
/// is read against what the tool's older skeleton wrote too, its template as
/// `history` holds it at the commit the tool pins.
pub(crate) fn survey(
    tree: &impl Tree,
    tool: &Tool,
    now: &[Capability],
    pins: &Pins,
    history: &impl History,
) -> Vec<Surveyed> {
    let current = headed(files(&tool.name(), now, tool.shape(), pins));
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let then = files(&tool.name(), &tool.chosen, tool.shape(), &pinned(&manifest));
    let unheaded = tool.record.skeleton.unwrap_or(VERSION) < HEADED_SINCE;
    // What its choice keeps without the cluster its manifest takes: a file
    // only that cluster keeps is agent-cli's, never the tool's own.
    let chosen = files(
        &tool.name(),
        &tool.chosen,
        Shape {
            cluster: false,
            ..tool.shape()
        },
        pins,
    );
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
            Some(text) => {
                let (state, body) = generated::state(&text);
                // What the tool's pins wrote there, as the skeleton's.
                let then = old.is_some_and(|old| body == old.contents);
                let headed = !matches!(state, State::Own);
                let intact = matches!(state, State::Skeleton);
                // The header is no content, its number nor its hash: a
                // headed file whose rest is what this skeleton writes is
                // current, and at the pins the tool holds, the skeleton's
                // still, as a pin set by hand leaves it; so is one whose rest
                // is what the tool's older skeleton wrote at those pins.
                if !headed {
                    if !chosen.iter().any(|kept| kept.path == file.path) && old.is_some() {
                        Kind::Copied
                    } else if unheaded && then {
                        Kind::Stale
                    } else {
                        Kind::Own
                    }
                } else if body == generated::state(&file.contents).1 {
                    Kind::Current
                } else if intact
                    || then
                    || written_before(tool, &manifest, history, &file.path)
                        .is_some_and(|old| body == old)
                {
                    Kind::Stale
                } else {
                    Kind::Edited
                }
            }
        };
        surveyed.push(Surveyed { kind, file });
    }
    surveyed
}

/// What `tool`'s older skeleton wrote at `path`, at the pins its workspace's
/// Cargo.toml `manifest` holds, its template as `history` holds it from the
/// commit that manifest pins agent-help to back, at the newest commit of
/// that skeleton: none for a tool at this skeleton, one that pins no
/// commit, or where `history` lacks the template.
fn written_before(
    tool: &Tool,
    manifest: &str,
    history: &impl History,
    path: &str,
) -> Option<String> {
    let skeleton = tool.record.skeleton.unwrap_or(VERSION);
    rev(manifest, "agent-help")?;
    if skeleton >= VERSION {
        return None;
    }
    written_at(
        &tool.name(),
        &tool.chosen,
        tool.shape(),
        &pinned(manifest),
        skeleton,
        history,
        path,
    )
}

/// What a tool's files are pinned to: its Cargo.toml's, `manifest`'s,
/// agent-cli commit and Flux revision; this binary's where it names none.
fn pinned(manifest: &str) -> Pins {
    let current = Pins::current();
    Pins {
        agent_cli: rev(manifest, "agent-help").unwrap_or(current.agent_cli),
        flux: rev(manifest, "flux-core").unwrap_or(current.flux),
        ..current
    }
}

/// The revision `manifest` pins the dependency `name` to, if it names one.
fn rev(manifest: &str, name: &str) -> Option<String> {
    let dependency = format!("{name} = ");
    for line in manifest.lines() {
        if !line.starts_with(&dependency) {
            continue;
        }
        let rev = line
            .split_once("rev = \"")
            .and_then(|(_, rev)| rev.split_once('"'));
        if let Some((rev, _)) = rev {
            return Some(String::from(rev));
        }
    }
    None
}

/// What `agent-cli upgrade` writes in `tree`, with `add` chosen too for
/// `agent-cli add`: each file of the skeleton still the skeleton's that this
/// binary writes otherwise, then `agent-cli.toml`; and a finding for each
/// file the tool made its own that the change would touch. Its files are
/// pinned to `pins`. For a tool at an older skeleton, the finding comes with
/// a diff from what that skeleton wrote there, its templates as `history`
/// holds them at the commit the tool pins, to what this one writes, and
/// none where the two write the same; without them, with none.
pub fn align(
    tree: &impl Tree,
    add: Option<&str>,
    pins: &Pins,
    history: &impl History,
) -> Result<Plan, Vec<Fault>> {
    let text = tree.read(record::PATH);
    let record = text.as_deref().map(record::parse).unwrap_or_default();
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let tool = tool(record, tree)?;
    let mut with = tool.record.with.clone();
    with.extend(add.map(String::from));
    let mut faults = Vec::new();
    let now = capabilities(&with, &mut faults);
    if !faults.is_empty() {
        return Err(faults);
    }
    let skeleton = tool.record.skeleton.unwrap_or(VERSION);
    let older = skeleton < VERSION;
    let new_names: Vec<&str> = now.iter().map(|(name, _)| *name).collect();
    let mut plan = Plan {
        files: Vec::new(),
        findings: Vec::new(),
    };
    let then_pins = pinned(&manifest);
    // What this skeleton writes, at the pins the tool holds: a pin that moved
    // is a finding of its own (`drift::pins`).
    let at_then_pins = files(&tool.name(), &now, tool.shape(), &then_pins);
    let mut generated = Vec::new();
    let mut surveyed = survey(tree, &tool, &now, pins, history);
    let mut workspace = drift::workspace(tree, &surveyed);
    workspace.extend(drift::dropped(tree, &tool, &surveyed));
    // A seed is the tool's own from the start, its record rewritten below:
    // never written, a finding only where this skeleton changes what the
    // older one wrote there.
    for file in files(&tool.name(), &now, tool.shape(), pins) {
        if file.seed && file.path != record::PATH && tree.read(&file.path).is_some() {
            surveyed.push(Surveyed {
                kind: Kind::Own,
                file,
            });
        }
    }
    for Surveyed { kind, file } in surveyed {
        if !matches!(kind, Kind::Own | Kind::Edited) {
            generated.push(file.path.clone());
        }
        match kind {
            Kind::Current => {}
            Kind::Missing | Kind::Stale | Kind::Copied => plan.files.push(file),
            Kind::Edited | Kind::Own => {
                // What the older skeleton wrote there, where `history` has
                // its template.
                let then = written_before(&tool, &manifest, history, &file.path);
                let diff = match &then {
                    Some(then) => at_then_pins
                        .iter()
                        .find(|now| now.path == file.path)
                        .and_then(|now| diff::between(&file.path, then, &now.contents)),
                    // A seed is diffed only against what the older
                    // skeleton wrote there.
                    None if file.seed => None,
                    None => sections_diff(
                        &tool.name(),
                        &tool.chosen,
                        &now,
                        tool.shape(),
                        &then_pins,
                        &file.path,
                    ),
                };
                // One edited under its header is `doctor`'s `edited` here
                // too, whatever this skeleton changes in it.
                if kind == Kind::Edited {
                    let edited = drift::edited(&file.path);
                    plan.findings.push(Finding {
                        finding: edited.finding,
                        fix: edited.fix,
                        diff,
                    });
                    continue;
                }
                // At an older skeleton whose templates are not at hand, any
                // file but a seed may have changed.
                if diff.is_none() && (file.seed || !(older && then.is_none())) {
                    continue;
                }
                let chosen = match new_names.as_slice() {
                    [] => String::from("no capability"),
                    names => record::written(names),
                };
                let changes = match diff {
                    Some(_) => "changes it as `diff` shows",
                    None => "may change it",
                };
                let finding = format!(
                    "{} is the tool's own: agent-cli does not write it, and skeleton {VERSION} with {chosen} {changes}",
                    file.path,
                );
                let apply = "from the repository's root: `git apply`, or by hand where the file no longer matches its context";
                let fix = match (&diff, &then, add) {
                    (Some(_), Some(_), _) => format!(
                        "apply `diff`, what skeleton {VERSION} writes there against what skeleton {skeleton} wrote, {apply}"
                    ),
                    (Some(_), None, Some(capability)) => format!(
                        "apply `diff`, what `--with {capability}` changes there in what `agent-cli new` writes, {apply}"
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
                plan.findings.push(Finding { finding, fix, diff });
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
    // The record moves to this skeleton only with a file it writes: a raise
    // that writes nothing different for the tool leaves the tool as it is.
    let recorded = if plan.files.is_empty() {
        skeleton
    } else {
        VERSION
    };
    let rewritten = record::rewrite(
        text.as_deref().unwrap_or_default(),
        &tool.name,
        recorded,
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
    use crate::{File, History, Home, Lacking, Pins, Target, Written, drift, generated, plan};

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
        let upgraded = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap();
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
            drift::doctor(&Written(files), &Pins::current(), &Lacking)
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

    /// agent-cli's history at one commit: the templates this binary embeds,
    /// but the root manifest's, which wrote `schemars` for every tool.
    struct Older(String);

    /// The line the older root manifest wrote that this skeleton writes only
    /// with serve, and the line it wrote it before.
    const SCHEMARS: &str = "schemars = \"1\"\n";
    const BEFORE: &str = "serde = { version = \"1\"";

    impl History for Older {
        fn read(&self, commit: &str, path: &str) -> Option<String> {
            if commit != self.0 {
                return None;
            }
            if path == crate::VERSION_FILE {
                return Some(version_file(crate::VERSION - 1));
            }
            let (_, template, text, _) = crate::TEMPLATES
                .iter()
                .find(|(_, template, ..)| *template == path)?;
            match *template {
                "crates/agent-cli-skeleton/templates/Cargo.toml.tmpl" => {
                    Some(text.replacen(BEFORE, &format!("{SCHEMARS}{BEFORE}"), 1))
                }
                _ => Some(String::from(*text)),
            }
        }

        fn changes(&self, commit: &str, _: &str) -> Vec<String> {
            only(commit, &self.0)
        }
    }

    /// [`crate::VERSION_FILE`] as a commit of skeleton `skeleton` holds it.
    fn version_file(skeleton: u32) -> String {
        format!("pub const VERSION: u32 = {skeleton};\n")
    }

    /// The changes of a history of one commit, `held`, from `commit` back.
    fn only(commit: &str, held: &str) -> Vec<String> {
        if commit == held {
            vec![String::from(held)]
        } else {
            Vec::new()
        }
    }

    /// agent-cli's history over a skeleton raise: `.0`, a commit of the
    /// skeleton before this one, as [`Older`] holds it; then `.1`, of this
    /// skeleton, the templates this binary embeds, each changed there.
    struct Raised(String, String);

    impl History for Raised {
        fn read(&self, commit: &str, path: &str) -> Option<String> {
            if commit != self.1 {
                return Older(self.0.clone()).read(commit, path);
            }
            if path == crate::VERSION_FILE {
                return Some(version_file(crate::VERSION));
            }
            crate::TEMPLATES
                .iter()
                .find(|(_, template, ..)| *template == path)
                .map(|(_, _, text, _)| String::from(*text))
        }

        fn changes(&self, commit: &str, _: &str) -> Vec<String> {
            if commit == self.1 {
                vec![self.1.clone(), self.0.clone()]
            } else {
                only(commit, &self.0)
            }
        }
    }

    /// A tool of an older skeleton, whose own root manifest differs from
    /// this skeleton's in one dependency line, gets one finding for it, with
    /// the diff that drops the line; its own core, which this skeleton
    /// writes as the older one did, gets none. Without the older templates,
    /// each own file is a finding without a diff, as before.
    #[test]
    fn an_own_file_of_an_older_skeleton_is_a_finding_only_where_this_one_changes_it() {
        let pins = Pins::current();
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let older = format!("skeleton = {}", crate::VERSION - 1);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let body = generated::state(&file.contents).1;
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file
                        .contents
                        .replace(&format!("skeleton = {}", crate::VERSION), &older),
                    "Cargo.toml" => body.replacen(BEFORE, &format!("{SCHEMARS}{BEFORE}"), 1),
                    "crates/demo-core/src/lib.rs" => body,
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let upgraded = align(
            &Written(&files),
            None,
            &pins,
            &Older(pins.agent_cli.clone()),
        )
        .unwrap();
        let own: Vec<_> = upgraded
            .findings
            .iter()
            .filter(|f| f.finding.contains("is the tool's own"))
            .collect();
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].finding.starts_with("Cargo.toml "), "{own:?}");
        let diff = own[0].diff.as_deref().unwrap();
        let changed: Vec<&str> = diff
            .lines()
            .skip(2)
            .filter(|line| line.starts_with(['-', '+']))
            .collect();
        assert_eq!(changed, ["-schemars = \"1\""], "{diff}");
        assert!(
            diff.starts_with("--- a/Cargo.toml\n+++ b/Cargo.toml\n@@ "),
            "{diff}"
        );
        let lacking = align(&Written(&files), None, &pins, &Lacking).unwrap();
        let own: Vec<_> = lacking
            .findings
            .iter()
            .filter(|f| f.finding.contains("is the tool's own"))
            .map(|f| (f.finding.split(' ').next().unwrap(), f.diff.is_some()))
            .collect();
        assert_eq!(
            own,
            [
                ("Cargo.toml", false),
                ("crates/demo-core/src/lib.rs", false)
            ]
        );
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
        let upgraded = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap();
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
            drift::doctor(&Written(files), &Pins::current(), &Lacking)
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
        let plan = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap();
        let written: Vec<&str> = plan.files.iter().map(|f| f.path.as_str()).collect();
        assert!(written.is_empty(), "{written:?}");
    }

    /// A tool without postgres made at the skeleton before this one, where
    /// this one changed only a postgres template: every file of its
    /// skeleton holds what this one writes but the header's number. `doctor`
    /// answers no `skeleton` finding, and `upgrade` writes nothing, its
    /// record's number among it.
    #[test]
    fn a_raise_that_changes_nothing_the_tool_has_is_no_finding_and_no_write() {
        let pins = Pins::current();
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let (now, before) = (crate::VERSION, crate::VERSION - 1);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = file
                    .contents
                    .replace(
                        &format!("{}{now}, ", generated::MARK),
                        &format!("{}{before}, ", generated::MARK),
                    )
                    .replace(
                        &format!("skeleton = {now}\n"),
                        &format!("skeleton = {before}\n"),
                    );
                File { contents, ..file }
            })
            .collect();
        let headed = files
            .iter()
            .filter(|f| {
                f.contents
                    .contains(&format!("{}{before}, ", generated::MARK))
            })
            .count();
        assert!(headed > 3, "{headed}");
        let skeleton: Vec<_> = drift::doctor(&Written(&files), &pins, &Lacking)
            .into_iter()
            .filter(|d| d.rule == drift::Rule::Skeleton)
            .collect();
        assert_eq!(skeleton, [], "{skeleton:?}");
        let upgraded = align(&Written(&files), None, &pins, &Lacking).unwrap();
        let written: Vec<&str> = upgraded.files.iter().map(|f| f.path.as_str()).collect();
        assert!(written.is_empty(), "{written:?}");
    }

    /// `agent-cli add postgres` to a tool of this skeleton whose gate.sh
    /// lost its header: the gate, the tool's own, is a finding with the diff
    /// the capability's sections make; the seeds whose templates have a
    /// postgres section (the CI workflow, the README) are no finding, since
    /// a seed is diffed only against what an older skeleton wrote there.
    #[test]
    fn an_added_capability_s_sections_are_a_diff_for_an_own_file_never_for_a_seed() {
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
        let added = align(
            &Written(&files),
            Some("postgres"),
            &Pins::current(),
            &Lacking,
        )
        .unwrap();
        let own: Vec<_> = added
            .findings
            .iter()
            .filter(|f| f.finding.contains("is the tool's own"))
            .collect();
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].finding.starts_with("gate.sh "), "{own:?}");
        let diff = own[0].diff.as_deref().unwrap();
        assert!(
            diff.lines()
                .any(|line| line.starts_with('+') && line.contains("postgres")),
            "{diff}"
        );
    }

    /// The release's compilers in the CI workflow's template, which skeleton
    /// 14 added and 13 lacked.
    fn without_compilers(template: &str) -> String {
        let start = template.find("      # {{#release}}\n").unwrap();
        let end = "      # {{/release}}\n";
        let end = start + template[start..].find(end).unwrap() + end.len();
        format!("{}{}", &template[..start], &template[end..])
    }

    /// agent-cli's history at one commit: the templates this binary embeds,
    /// but the CI workflow's, as skeleton 13 wrote it.
    struct Thirteen(String);

    impl History for Thirteen {
        fn read(&self, commit: &str, path: &str) -> Option<String> {
            if commit == self.0 && path == crate::VERSION_FILE {
                return Some(version_file(crate::VERSION - 1));
            }
            let (_, template, text, _) = crate::TEMPLATES
                .iter()
                .find(|(_, template, ..)| *template == path)?;
            match *template {
                _ if commit != self.0 => None,
                "crates/agent-cli-skeleton/templates/gate.yml" => Some(without_compilers(text)),
                _ => Some(String::from(*text)),
            }
        }

        fn changes(&self, commit: &str, _: &str) -> Vec<String> {
            only(commit, &self.0)
        }
    }

    /// A released tool at an older skeleton whose CI workflow, a seed, is as
    /// that skeleton wrote it: `upgrade` writes no seed, nor the record,
    /// and answers one
    /// finding for the workflow, with the diff that adds the release's
    /// compilers; the other seeds, which the two skeletons write the same,
    /// are no finding. Without the older templates, no seed is a finding.
    #[test]
    fn a_seed_the_skeleton_changed_is_a_finding_with_its_diff_never_written() {
        let pins = Pins::current();
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let history = Thirteen(pins.agent_cli.clone());
        // What skeleton 13 wrote there for a released tool with no capability.
        let shape = crate::Shape {
            release: true,
            in_repo: false,
            cluster: false,
        };
        let workflow = crate::written_at(
            &crate::Name("demo"),
            &[],
            shape,
            &pins,
            crate::VERSION - 1,
            &history,
            crate::WORKFLOW,
        )
        .unwrap();
        let older = format!("skeleton = {}", crate::VERSION - 1);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file
                        .contents
                        .replace(&format!("skeleton = {}", crate::VERSION), &older),
                    crate::WORKFLOW => workflow.clone(),
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let seeds: Vec<&str> = files
            .iter()
            .filter(|f| f.seed)
            .map(|f| f.path.as_str())
            .collect();
        assert!(seeds.contains(&crate::WORKFLOW), "{seeds:?}");
        assert!(seeds.contains(&".gitignore"), "{seeds:?}");
        let upgraded = align(&Written(&files), None, &pins, &history).unwrap();
        // Nothing else written, the record keeps its number too.
        let written: Vec<&str> = upgraded.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(written, [] as [&str; 0]);
        let own: Vec<_> = upgraded
            .findings
            .iter()
            .filter(|f| f.finding.contains("is the tool's own"))
            .collect();
        assert_eq!(own.len(), 1, "{own:?}");
        let workflow = own[0];
        assert!(
            workflow.finding.starts_with(".github/workflows/gate.yml "),
            "{workflow:?}"
        );
        let diff = workflow.diff.as_deref().unwrap();
        let added: Vec<&str> = diff
            .lines()
            .skip(2)
            .filter(|line| line.starts_with(['-', '+']))
            .collect();
        assert!(added.iter().all(|line| line.starts_with('+')), "{diff}");
        assert!(
            added.contains(&"+      - uses: jdx/mise-action@v2"),
            "{diff}"
        );
        assert!(
            added.contains(&"+      - name: The release's compilers"),
            "{diff}"
        );
        let lacking = align(&Written(&files), None, &pins, &Lacking).unwrap();
        assert!(
            !lacking
                .findings
                .iter()
                .any(|f| f.finding.contains("is the tool's own")),
            "{:?}",
            lacking.findings
        );
    }

    /// A tool made at `pins`, its root Cargo.toml under a header whose hash
    /// names no content it holds, as a hand-set pin leaves it.
    fn stale_hash(pins: &Pins) -> Vec<File> {
        let made = plan("demo", &[], true, "demo", Target::Missing, &Home::Own, pins).unwrap();
        made.files
            .into_iter()
            .map(|file| match file.path.as_str() {
                "Cargo.toml" => {
                    let (header, rest) = file.contents.split_once('\n').unwrap();
                    let (named, _) = header.rsplit_once(", ").unwrap();
                    let contents = format!("{named}, 0123456789abcdef\n{rest}");
                    assert_eq!(generated::state(&contents).0, generated::State::Edited);
                    File { contents, ..file }
                }
                _ => file,
            })
            .collect()
    }

    /// What `doctor` says of the root Cargo.toml: each finding naming it.
    fn root_findings(files: &[File], pins: &Pins) -> Vec<drift::Drift> {
        drift::doctor(&Written(files), pins, &Lacking)
            .into_iter()
            .filter(|d| d.files.iter().any(|f| f == "Cargo.toml"))
            .collect()
    }

    /// A root Cargo.toml that is the skeleton's at an older agent-cli
    /// commit, under a header whose hash is stale: it is still the
    /// skeleton's, so `upgrade` rewrites it at the current pins, header and
    /// all, with no hand-edit pin finding, and `doctor` then answers none.
    #[test]
    fn the_skeleton_s_manifest_at_older_pins_under_a_stale_hash_is_upgraded() {
        let pins = Pins::current();
        let older = Pins {
            agent_cli: String::from("0000000000000000000000000000000000000001"),
            ..Pins::current()
        };
        let mut files = stale_hash(&older);
        let before = root_findings(&files, &pins);
        assert!(
            before.iter().all(|d| d.rule == drift::Rule::Skeleton),
            "{before:?}"
        );
        let upgraded = align(&Written(&files), None, &pins, &Lacking).unwrap();
        assert!(upgraded.findings.is_empty(), "{:?}", upgraded.findings);
        let root = upgraded.files.iter().find(|f| f.path == "Cargo.toml");
        let expected = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let expected = expected.files.iter().find(|f| f.path == "Cargo.toml");
        assert_eq!(root, expected);
        for file in upgraded.files {
            files.retain(|f| f.path != file.path);
            files.push(file);
        }
        assert_eq!(root_findings(&files, &pins), []);
    }

    /// A root Cargo.toml whose rest is what this skeleton writes at the
    /// current pins, under a stale hash, is current for both: `doctor`
    /// calls it neither edited nor stale, and `upgrade` writes nothing.
    #[test]
    fn the_skeleton_s_current_manifest_under_a_stale_hash_is_current_for_both() {
        let pins = Pins::current();
        let files = stale_hash(&pins);
        assert_eq!(root_findings(&files, &pins), []);
        let upgraded = align(&Written(&files), None, &pins, &Lacking).unwrap();
        let written: Vec<&str> = upgraded.files.iter().map(|f| f.path.as_str()).collect();
        assert!(written.is_empty(), "{written:?}");
        assert!(upgraded.findings.is_empty(), "{:?}", upgraded.findings);
    }

    /// A root Cargo.toml as the skeleton before this one wrote it at one
    /// agent-cli commit, its `rev` then set by hand to another commit of
    /// that skeleton, whose root template this one changes: still the
    /// skeleton's, where the older templates are at hand. `upgrade` rewrites
    /// it as this skeleton writes it, with no `edited` nor
    /// `workspace_dependency` finding; `doctor` calls it `skeleton`, not
    /// `edited`. Without them, it stays edited.
    #[test]
    fn the_older_skeleton_s_manifest_with_a_pin_set_by_hand_is_the_skeleton_s() {
        let pins = Pins::current();
        let (made_at, set_to) = (MADE_AT, SET_TO);
        let mut files = hand_pinned();
        let history = Older(String::from(set_to));
        assert_eq!(root_rules(&files, &history), ["skeleton"]);
        let lacking = Older(String::from(made_at));
        assert!(root_rules(&files, &lacking).contains(&"edited"));
        agree(&files, &lacking);
        let upgraded = align(&Written(&files), None, &pins, &history).unwrap();
        let rules = ["was edited", "takes `", "is the tool's own"];
        assert!(
            !upgraded
                .findings
                .iter()
                .any(|f| rules.iter().any(|rule| f.finding.contains(rule))),
            "{:?}",
            upgraded.findings
        );
        let expected = root_as_new(&pins);
        assert_eq!(
            upgraded.files.iter().find(|f| f.path == "Cargo.toml"),
            Some(&expected)
        );
        for file in upgraded.files {
            files.retain(|f| f.path != file.path);
            files.push(file);
        }
        assert_eq!(root_rules(&files, &history), [] as [&str; 0]);
    }

    /// The agent-cli commits a tool's root Cargo.toml was written at, by
    /// the skeleton before this one, and then pinned to by hand.
    const MADE_AT: &str = "0000000000000000000000000000000000000001";
    const SET_TO: &str = "0000000000000000000000000000000000000002";

    /// A tool whose root Cargo.toml the skeleton before this one wrote at
    /// [`MADE_AT`], its root template differing from this skeleton's, then
    /// its `rev` set by hand to [`SET_TO`], as `doctor`'s `pin` fix once
    /// said.
    fn hand_pinned() -> Vec<File> {
        let (made_at, set_to) = (MADE_AT, SET_TO);
        let older_pins = Pins {
            agent_cli: String::from(made_at),
            ..Pins::current()
        };
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &older_pins,
        )
        .unwrap();
        let before = crate::VERSION - 1;
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file.contents.replace(
                        &format!("skeleton = {}\n", crate::VERSION),
                        &format!("skeleton = {before}\n"),
                    ),
                    // As the older skeleton wrote it, headed, then its pin
                    // set by hand.
                    "Cargo.toml" => {
                        let body = generated::state(&file.contents).1;
                        let older = body.replacen(BEFORE, &format!("{SCHEMARS}{BEFORE}"), 1);
                        generated::headed("Cargo.toml", &older)
                            .replace(
                                &format!("{}{}, ", generated::MARK, crate::VERSION),
                                &format!("{}{before}, ", generated::MARK),
                            )
                            .replace(made_at, set_to)
                    }
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let root = files.iter().find(|f| f.path == "Cargo.toml").unwrap();
        assert_eq!(generated::state(&root.contents).0, generated::State::Edited);
        files
    }

    /// The root Cargo.toml `new` writes at `pins`.
    fn root_as_new(pins: &Pins) -> File {
        plan("demo", &[], true, "demo", Target::Missing, &Home::Own, pins)
            .unwrap()
            .files
            .into_iter()
            .find(|f| f.path == "Cargo.toml")
            .unwrap()
    }

    /// The rules `doctor` answers for the root Cargo.toml, `history` at
    /// hand.
    fn root_rules(files: &[File], history: &impl History) -> Vec<&'static str> {
        drift::doctor(&Written(files), &Pins::current(), history)
            .into_iter()
            .filter(|d| d.files.iter().any(|f| f == "Cargo.toml"))
            .map(|d| d.rule.code())
            .collect()
    }

    /// `upgrade --dry-run` and `doctor` agree on each file `doctor` calls
    /// `edited`: `upgrade` writes it or answers a finding for it.
    fn agree(files: &[File], history: &impl History) {
        let pins = Pins::current();
        let upgraded = align(&Written(files), None, &pins, history).unwrap();
        for edited in drift::doctor(&Written(files), &pins, history)
            .into_iter()
            .filter(|d| d.rule == drift::Rule::Edited)
        {
            let path = &edited.files[0];
            let named = upgraded.files.iter().any(|f| &f.path == path)
                || upgraded
                    .findings
                    .iter()
                    .any(|f| f.finding.starts_with(&format!("{path} ")));
            assert!(named, "{path}: {:?}", upgraded.findings);
        }
    }

    /// A root Cargo.toml the skeleton before this one wrote, its `rev` then
    /// set by hand to a commit of this skeleton, which changes the root's
    /// template: the skeleton's still, read from the older skeleton's last
    /// commit, not from the one it is pinned to. `doctor` answers
    /// `skeleton` for it, never `edited`; `upgrade` rewrites it as this
    /// skeleton writes it, and `doctor` then answers nothing for it.
    #[test]
    fn a_pin_set_by_hand_past_a_skeleton_raise_leaves_the_manifest_the_skeleton_s() {
        let pins = Pins::current();
        let mut files = hand_pinned();
        let history = Raised(String::from(MADE_AT), String::from(SET_TO));
        assert_eq!(root_rules(&files, &history), ["skeleton"]);
        agree(&files, &history);
        let upgraded = align(&Written(&files), None, &pins, &history).unwrap();
        assert!(upgraded.findings.is_empty(), "{:?}", upgraded.findings);
        assert_eq!(
            upgraded.files.iter().find(|f| f.path == "Cargo.toml"),
            Some(&root_as_new(&pins))
        );
        for file in upgraded.files {
            files.retain(|f| f.path != file.path);
            files.push(file);
        }
        assert_eq!(root_rules(&files, &history), [] as [&str; 0]);
    }

    /// A headed root Cargo.toml `doctor` calls `edited`, wherever no
    /// history says otherwise: `upgrade` answers the same finding for it,
    /// never drops it, and `doctor` gives no `pin` fix that would edit it
    /// by hand once more.
    #[test]
    fn upgrade_answers_each_file_doctor_calls_edited() {
        let files = hand_pinned();
        let older = Older(String::from(MADE_AT));
        assert_eq!(root_rules(&files, &older), ["edited"]);
        agree(&files, &older);
        assert_eq!(root_rules(&files, &Lacking), ["edited"]);
        agree(&files, &Lacking);
        // At this skeleton, a gate edited under its header.
        let pins = Pins::current();
        let made = plan(
            "demo",
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        );
        let files: Vec<File> = made
            .unwrap()
            .files
            .into_iter()
            .map(|file| match file.path.as_str() {
                "gate.sh" => File {
                    contents: format!("{}slimfit check\n", file.contents),
                    ..file
                },
                _ => file,
            })
            .collect();
        let edited: Vec<_> = drift::doctor(&Written(&files), &pins, &Lacking)
            .into_iter()
            .filter(|d| d.rule == drift::Rule::Edited)
            .map(|d| d.files)
            .collect();
        assert_eq!(edited, [["gate.sh"]]);
        agree(&files, &Lacking);
    }
}
