//! `agent-cli upgrade` and `add`: a tool made by `agent-cli new` brought to
//! this binary's skeleton, with one more capability for `add`. Each file the
//! skeleton writes is rewritten whole while it is still the skeleton's
//! ([`crate::generated`]); one the tool made its own is never written, only
//! named with what it lacks. Run again, it writes nothing more.

use crate::{
    Capability, Fault, File, Finding, Name, Pins, Plan, Refusal, TEMPLATES, Tree, VERSION,
    capabilities, drift, files, generated,
    generated::State,
    headed,
    record::{self, Record},
    sections,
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
    let release = tool.record.release;
    let current = headed(files(&tool.name(), now, release, pins));
    let then = files(&tool.name(), &tool.chosen, release, &pinned(tree));
    let unheaded = tool.record.skeleton.unwrap_or(VERSION) < HEADED_SINCE;
    let mut surveyed = Vec::new();
    for (file, old) in current.into_iter().zip(then) {
        if file.seed {
            continue;
        }
        let kind = match tree.read(&file.path) {
            None => Kind::Missing,
            Some(text) if text == file.contents => Kind::Current,
            Some(text) => match generated::state(&text) {
                (State::Skeleton, _) => Kind::Stale,
                (State::Edited, _) => Kind::Edited,
                (State::Own, body) if unheaded && body == old.contents => Kind::Stale,
                (State::Own, _) => Kind::Own,
            },
        };
        surveyed.push(Surveyed { kind, file });
    }
    surveyed
}

/// What `tree`'s files are pinned to: its Cargo.toml's agent-cli commit and
/// Flux revision, its gate.sh's nightly; this binary's where it names none.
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
    let gate = tree.read("gate.sh").unwrap_or_default();
    if let Some(toolchain) = gate
        .lines()
        .find_map(|line| line.strip_prefix("RUSTUP_TOOLCHAIN="))
    {
        pins.toolchain = String::from(toolchain);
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
    let mut generated = Vec::new();
    for Surveyed { kind, file } in survey(tree, &tool, &now, pins) {
        if !matches!(kind, Kind::Own | Kind::Edited) {
            generated.push(file.path.clone());
        }
        match kind {
            Kind::Current => {}
            Kind::Missing | Kind::Stale => plan.files.push(file),
            Kind::Edited | Kind::Own => {
                if older || touches(&file.path, &tool, &now) {
                    plan.findings.push(Finding {
                        finding: format!(
                            "{} is the tool's own: agent-cli does not write it, and skeleton {VERSION} with {} may change it",
                            file.path,
                            record::written(&new_names)
                        ),
                        fix: format!(
                            "bring in by hand what `agent-cli new {} --with {} --dir <scratch>` writes there",
                            tool.name,
                            new_names.join(",")
                        ),
                    });
                }
            }
        }
    }
    for pin in drift::pins(tree, &generated, pins) {
        plan.findings.push(Finding {
            finding: pin.finding,
            fix: pin.fix,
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

/// Whether choosing `now` over what `tool` chose changes the template of
/// `path`.
fn touches(path: &str, tool: &Tool, now: &[Capability]) -> bool {
    let values = [("{{name}}", tool.name.as_str())];
    let then = |name: &str| tool.chosen.iter().any(|(chosen, _)| *chosen == name);
    let after = |name: &str| now.iter().any(|(chosen, _)| *chosen == name);
    TEMPLATES.iter().any(|(template_path, template, _)| {
        crate::fill(template_path, &values) == path
            && sections(template, &then) != sections(template, &after)
    })
}

#[cfg(test)]
mod tests {
    use super::{Tool, align, touches};
    use crate::{File, Pins, Target, Written, generated, plan, record::Record};

    /// A tool of this skeleton whose file lost only its header made that
    /// file its own: `upgrade` does not write it back, whatever it holds.
    #[test]
    fn a_current_skeleton_s_file_without_its_header_is_the_tool_s_own() {
        let made = plan("demo", &[], true, "demo", Target::Missing, &Pins::current()).unwrap();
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

    /// A capability added touches only the files whose templates it
    /// changes: not one the tool's chosen capabilities already shape the
    /// same way, nor one with no section at all.
    #[test]
    fn adding_a_capability_touches_only_the_files_it_changes() {
        let tool = Tool {
            name: String::from("demo"),
            record: Record::default(),
            chosen: vec![("serve", "serve")],
        };
        let now = [("db", "database"), ("serve", "serve")];
        // gate.sh has a section of serve alone, which serve keeps either way.
        assert!(!touches("gate.sh", &tool, &now));
        assert!(!touches("verify.sh", &tool, &now));
        assert!(touches("crates/demo-core/Cargo.toml", &tool, &now));
    }
}
