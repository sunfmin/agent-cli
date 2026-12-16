//! `agent-cli upgrade` and `add`: a tool made by `agent-cli new` brought to
//! this binary's skeleton, with one more capability for `add`. Each file the
//! skeleton writes is rewritten whole while it is still the skeleton's
//! ([`crate::generated`]); one the tool made its own, a seed among them, is
//! never written, only named with what it lacks, and, where this skeleton
//! changes it, with that change as a diff. Run again, it writes nothing more.

use crate::{
    Capability, Fault, File, Finding, History, Name, Pins, Plan, Refusal, Shape, Tree, VERSION,
    capabilities, crates, diff, drift, files, generated,
    generated::State,
    headed,
    record::{self, Record, Release},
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
    pub(crate) name: Name,
    pub(crate) record: Record,
    pub(crate) chosen: Vec<Capability>,
    /// Whether a manifest of it takes agent-cli-runtime's `cluster`.
    pub(crate) cluster: bool,
}

impl Tool {
    /// Its name, as the templates fill it.
    pub(crate) fn name(&self) -> &Name {
        &self.name
    }

    /// The `agent-cli new` that writes it, `with` chosen, into a scratch
    /// directory; its `--desc` a placeholder, as `--when` is, when it has no
    /// sentence, never the empty one `vet` refuses.
    pub(crate) fn new_command(&self, with: &[&str]) -> String {
        format!(
            "agent-cli new {} --desc \"{}\" --when \"…\"{} --dir <scratch>{}",
            self.name.text,
            match self.name.desc.as_str() {
                "" => "…",
                desc => desc,
            },
            match with {
                [] => String::new(),
                names => format!(" --with {}", names.join(",")),
            },
            if self.record.in_repo {
                " --in-repo"
            } else {
                ""
            }
        )
    }

    /// What it chose beyond its capabilities, as its record says.
    pub(crate) fn shape(&self) -> Shape {
        Shape {
            release: self.record.release != Release::Never,
            in_repo: self.record.in_repo,
            cluster: self.cluster,
        }
    }
}

/// The tool `record` describes in `tree`, made by `agent-cli new`, or every
/// fault.
pub(crate) fn tool(record: Record, tree: &impl Tree) -> Result<Tool, Vec<Fault>> {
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
    described(record, tree, faults)
}

/// The tool `record` describes in `tree`, made by `new` or by hand, or every
/// fault, `faults` found before among them.
pub(crate) fn described(
    record: Record,
    tree: &impl Tree,
    mut faults: Vec<Fault>,
) -> Result<Tool, Vec<Fault>> {
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let read = crates::read(tree);
    // Its one sentence: the record's, else, made by hand, its binary
    // crate's `description`, that sentence's home then.
    let desc = record
        .desc
        .clone()
        .or_else(|| {
            crates::binary(&read)
                .ok()
                .flatten()
                .and_then(|krate| crates::description(&krate.manifest))
        })
        .unwrap_or_default();
    let name = record
        .name
        .as_deref()
        .or_else(|| crates::first_member(&manifest))
        .and_then(|name| Name::parse(name, &desc, None));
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
            cluster: read.iter().any(|krate| crates::clustered(&krate.manifest)),
        }),
        _ => Err(faults),
    }
}

/// What each file of the skeleton is in `tree`, for `tool` with `now` chosen,
/// and what this binary writes there pinned to `pins`, headed. A headed file
/// is read against what the tool's older skeleton wrote too, its template as
/// `history` holds it at the commit the tool pins. The root manifest gives
/// only the workspace dependencies a member takes, once each member still the
/// skeleton's is written: cargo warns of any other, in a file that is not the
/// tool's to edit.
pub(crate) fn survey(
    tree: &impl Tree,
    tool: &Tool,
    now: &[Capability],
    pins: &Pins,
    history: &impl History,
) -> Vec<Surveyed> {
    let mut current = headed(files(tool.name(), now, tool.shape(), pins));
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let then = files(tool.name(), &tool.chosen, tool.shape(), &pinned(&manifest));
    let unheaded = tool.record.skeleton.unwrap_or(VERSION) < HEADED_SINCE;
    // What its choice keeps without the cluster its manifest takes: a file
    // only that cluster keeps is agent-cli's, never the tool's own.
    let chosen = files(
        tool.name(),
        &tool.chosen,
        Shape {
            cluster: false,
            ..tool.shape()
        },
        pins,
    );
    let mut surveyed: Vec<Surveyed> = Vec::new();
    // The root last, read once what each member will be is known.
    current.sort_by_key(|file| file.path == ROOT);
    let mut taken = Vec::new();
    for mut file in current {
        if file.seed {
            continue;
        }
        // `upgrade` writes nothing for a tool made by hand: its root is what
        // `new` writes, whole.
        let is_root = file.path == ROOT && tool.record.skeleton.is_some();
        if is_root {
            taken = inherited(tree, &surveyed);
            let body = generated::state(&file.contents).1;
            file.contents = generated::headed(ROOT, &crates::giving(&body, &taken));
        }
        // What the tool's own choice wrote there, none for a file only the
        // capability added keeps.
        let old = then.iter().find(|old| old.path == file.path);
        let kind = match tree.read(&file.path) {
            None => Kind::Missing,
            Some(text) if text == file.contents => Kind::Current,
            Some(text) => {
                let (state, body) = generated::state(&text);
                // A root is as the skeleton wrote it with every dependency,
                // or with those taken alone.
                let wrote =
                    |old: &str| body == old || (is_root && body == crates::giving(old, &taken));
                // What the tool's pins wrote there, as the skeleton's.
                let then = old.is_some_and(|old| wrote(&old.contents));
                let headed = !matches!(state, State::Own);
                let intact = matches!(state, State::Skeleton);
                // The header is no content, its number nor its hash: a
                // headed file whose rest is what this skeleton writes is
                // current, and at the pins the tool holds, the skeleton's
                // still, as a pin set by hand leaves it; so is one whose rest
                // is what the tool's older skeleton wrote at those pins. Only
                // the header's words count: those of the skeletons before 24
                // are stale, rewritten in today's (ADR 0014).
                if !headed {
                    if !chosen.iter().any(|kept| kept.path == file.path) && old.is_some() {
                        Kind::Copied
                    } else if unheaded && then {
                        Kind::Stale
                    } else {
                        Kind::Own
                    }
                } else if body == generated::state(&file.contents).1 {
                    if generated::outdated(&text) {
                        Kind::Stale
                    } else {
                        Kind::Current
                    }
                } else if intact
                    || then
                    || written_before(tool, &manifest, history, &file.path)
                        .is_some_and(|old| wrote(&old))
                {
                    Kind::Stale
                } else {
                    Kind::Edited
                }
            }
        };
        surveyed.push(Surveyed { kind, file });
    }
    // The root first again, as the skeleton lists it.
    surveyed.sort_by_key(|surveyed| surveyed.file.path != ROOT);
    surveyed
}

/// The workspace's root manifest.
pub(crate) const ROOT: &str = "Cargo.toml";

/// Each dependency a member takes from the workspace once `upgrade` ran:
/// each manifest of `surveyed` still the skeleton's as this binary writes it,
/// and every other crate's as `tree` holds it.
fn inherited(tree: &impl Tree, surveyed: &[Surveyed]) -> Vec<String> {
    let mut taken = Vec::new();
    let mut written = Vec::new();
    for Surveyed { kind, file } in surveyed {
        if file.path.ends_with("/Cargo.toml") && !matches!(kind, Kind::Own | Kind::Edited) {
            taken.extend(crates::inherited(&file.contents));
            written.push(file.path.as_str());
        }
    }
    for krate in crates::read(tree) {
        if !written.contains(&krate.path().as_str()) {
            taken.extend(crates::inherited(&krate.manifest));
        }
    }
    taken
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
        tool.name(),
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
    let (plan, _) = raise(tree, add, pins, history)?;
    Ok(plan)
}

/// Each file of the tool's own in `tree` that lacks what this skeleton
/// changes there, by its path, with the finding `upgrade` answers for it:
/// what `doctor` reads of `upgrade` (`drift::untaken`). None for a tool
/// `upgrade` refuses.
pub(crate) fn lacking(tree: &impl Tree, pins: &Pins, history: &impl History) -> Vec<Lack> {
    match raise(tree, None, pins, history) {
        Ok((_, lacks)) => lacks,
        Err(_) => Vec::new(),
    }
}

/// A file of the tool's own, by its path, and `upgrade`'s finding of what
/// this skeleton changes there that it lacks.
pub(crate) type Lack = (String, Finding);

/// [`align`]'s plan, and beside it each of its findings of a file of the
/// tool's own that lacks what the raise changes there, by the file's path.
fn raise(
    tree: &impl Tree,
    add: Option<&str>,
    pins: &Pins,
    history: &impl History,
) -> Result<(Plan, Vec<Lack>), Vec<Fault>> {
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
    let new_names: Vec<&str> = now.iter().map(|(name, _)| *name).collect();
    let mut plan = Plan {
        files: Vec::new(),
        findings: Vec::new(),
    };
    let then_pins = pinned(&manifest);
    // What this skeleton writes, at the pins the tool holds: a pin that moved
    // is a finding of its own (`drift::pins`).
    let at_then_pins = files(tool.name(), &now, tool.shape(), &then_pins);
    let mut generated = Vec::new();
    // Whether a file of the tool's own took what this skeleton changes
    // there: a change the raise made to the tool, as a file it writes is.
    let mut took = false;
    let mut lacks = Vec::new();
    let mut surveyed = survey(tree, &tool, &now, pins, history);
    let mut workspace = drift::workspace(tree, &surveyed);
    workspace.extend(drift::dropped(tree, &tool, &surveyed));
    // A seed is the tool's own from the start, its record rewritten below:
    // never written, a finding only where this skeleton changes what the
    // older one wrote there.
    for file in files(tool.name(), &now, tool.shape(), pins) {
        if file.seed && file.path != record::PATH && tree.read(&file.path).is_some() {
            surveyed.push(Surveyed {
                kind: Kind::Own,
                file,
            });
        }
    }
    // Whether a file of the tool's own still lacks what this skeleton
    // changes there against the older one, or one waits for the `desc`: the
    // record keeps the older skeleton then, the diff's base on the next run.
    let (surveyed, mut held) = undescribed(&tool, &now, pins, surveyed, &mut generated, &mut plan);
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
                let written = at_then_pins.iter().find(|now| now.path == file.path);
                let diff = match &then {
                    Some(then) => {
                        written.and_then(|now| diff::between(&file.path, then, &now.contents))
                    }
                    // A seed is diffed only against what the older
                    // skeleton wrote there.
                    None if file.seed => None,
                    None => sections_diff(
                        tool.name(),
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
                    let edited = drift::edited(&file.path, drift::UPGRADE_BACK);
                    plan.findings.push(Finding {
                        finding: edited.finding,
                        fix: edited.fix,
                        diff,
                    });
                    continue;
                }
                let change = Change {
                    file: &file,
                    then,
                    written,
                    diff,
                };
                match owned(tree, &tool, add, change, skeleton, &new_names) {
                    Owned::Same => {}
                    Owned::Took => took = true,
                    Owned::Lacks(finding, holds) => {
                        held |= holds;
                        lacks.push((file.path.clone(), finding.clone()));
                        plan.findings.push(finding);
                    }
                }
            }
        }
    }
    for drift in drift::pins(&crates::read(tree), &generated, pins)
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
    // A file of the tool's own that took what it changes there is such a
    // file. Nor while a file of the tool's own lacks what this skeleton
    // changes there: read from the record, the older skeleton stays that
    // diff's base.
    let recorded = if (plan.files.is_empty() && !took) || held {
        skeleton
    } else {
        VERSION
    };
    let rewritten = record::rewrite(
        text.as_deref().unwrap_or_default(),
        &tool.name.text,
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
    Ok((plan, lacks))
}

/// `surveyed` but the files of the skeleton that quote the tool's `desc`
/// while `agent-cli.toml` has none, and whether one of them is not current:
/// each named in `plan`, as `generated` where it is the skeleton's, never
/// written nor diffed. One the tool's own is its sentence's home.
fn undescribed(
    tool: &Tool,
    now: &[Capability],
    pins: &Pins,
    surveyed: Vec<Surveyed>,
    generated: &mut Vec<String>,
    plan: &mut Plan,
) -> (Vec<Surveyed>, bool) {
    let quoting = match tool.record.desc.as_deref() {
        None | Some("") => crate::quoting_desc(tool.name(), now, tool.shape(), pins),
        Some(_) => Vec::new(),
    };
    let (mut rest, mut held) = (Vec::new(), false);
    for Surveyed { kind, file } in surveyed {
        if kind == Kind::Own || !quoting.contains(&file.path) {
            rest.push(Surveyed { kind, file });
            continue;
        }
        if kind != Kind::Edited {
            generated.push(file.path.clone());
        }
        held |= kind != Kind::Current;
        let path = &file.path;
        plan.findings.push(Finding {
            finding: format!("agent-cli.toml has no `desc`, which the skeleton copies into {path}: upgrade leaves {path} as it is"),
            fix: String::from("add `desc = \"<what it does for an agent>\"` to agent-cli.toml under `name` (`agent-cli help release`), then run `agent-cli upgrade` again"),
            diff: None,
        });
    }
    (rest, held)
}

/// What [`align`] reads of a file of the tool's own: what the older
/// skeleton wrote there, if `history` has it, what this one writes at the
/// tool's pins, and the diff of the two.
struct Change<'a> {
    file: &'a File,
    then: Option<String>,
    written: Option<&'a File>,
    diff: Option<String>,
}

/// What a file of the tool's own makes of a raise.
enum Owned {
    /// The raise changes nothing there.
    Same,
    /// It took what the raise changes there, as written or recorded.
    Took,
    /// A finding; whether the file lacks a diff it could hold as written,
    /// which keeps the record at the older skeleton.
    Lacks(Finding, bool),
}

/// What the file of `change`, the tool's own at `skeleton`, makes of this
/// skeleton with `add` chosen too, the capabilities now `new_names`.
fn owned(
    tree: &impl Tree,
    tool: &Tool,
    add: Option<&str>,
    change: Change,
    skeleton: u32,
    new_names: &[&str],
) -> Owned {
    let Change {
        file,
        then,
        written,
        diff,
    } = change;
    let older = skeleton < VERSION;
    // At an older skeleton whose templates are not at hand, any
    // file but a seed may have changed.
    if diff.is_none() && (file.seed || !(older && then.is_none())) {
        return Owned::Same;
    }
    // One that holds what the diff changes took it, and so did
    // one recorded as taking this skeleton's change in its own
    // words: no finding. A capability's change is never recorded.
    let recorded = add.is_none()
        && (tool.record.taken.iter())
            .any(|taken| taken.file == file.path && taken.skeleton >= Some(VERSION));
    let holds = match (&diff, &then, written) {
        (Some(_), Some(then), Some(written)) => Some(diff::taken(
            then,
            &written.contents,
            &tree.read(&file.path).unwrap_or_default(),
        )),
        _ => None,
    };
    if recorded || holds == Some(true) {
        return Owned::Took;
    }
    let chosen = match new_names {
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
    let mut fix = match (&diff, &then, add) {
        (Some(_), Some(_), _) => format!(
            "apply `diff`, what skeleton {VERSION} writes there against what skeleton {skeleton} wrote, {apply}"
        ),
        (Some(_), None, Some(capability)) => format!(
            "apply `diff`, what `--with {capability}` changes there in what `agent-cli new` writes, {apply}"
        ),
        _ => format!(
            "bring in by hand what `{}` writes there",
            tool.new_command(new_names)
        ),
    };
    let takes = |diff: &String| {
        diff.lines()
            .any(|line| line.starts_with('+') && line.contains("workspace = true"))
    };
    if file.path.ends_with("/Cargo.toml") && diff.as_ref().is_some_and(takes) {
        fix.push_str("; then run `agent-cli upgrade`: a Cargo.toml still the skeleton's gives only the dependencies a member takes");
    }
    if add.is_none() {
        fix.push_str(&format!("; where the file took it but does not hold it as `diff` writes it, applied by hand beside context of its own or in its own words, record that in agent-cli.toml: `[[taken]]` with `file = \"{}\"` and `skeleton = {VERSION}`", file.path));
    }
    Owned::Lacks(Finding { finding, fix, diff }, holds.is_some())
}

#[cfg(test)]
mod tests {
    use super::align;
    use crate::{
        File, History, Home, Lacking, Pins, Refusal, Target, Written, drift, generated, plan,
    };

    /// A root manifest the tool made its own that lacks a dependency the
    /// skeleton's member manifests take from the workspace: `upgrade` writes
    /// the member, never the root, and names the line the root lacks;
    /// `doctor` names it on the tree upgrade left, and nothing once the root
    /// has it.
    #[test]
    fn a_workspace_dependency_the_tool_s_own_root_lacks_is_a_finding_naming_its_line() {
        let serve = [String::from("serve")];
        let made = plan(
            crate::DEMO,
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

    /// The tree `files` is once `written` is written over it.
    fn over(mut files: Vec<File>, written: Vec<File>) -> Vec<File> {
        for file in written {
            files.retain(|f| f.path != file.path);
            files.push(file);
        }
        files
    }

    /// A root manifest still the skeleton's gives only what a member takes
    /// from the workspace: for a tool whose own core takes no `schemars`,
    /// `upgrade` writes the root without it and its comment, at this binary's
    /// pins, whether its older pin was written or set by hand; `doctor` then
    /// answers nothing for it, and a second `upgrade` writes nothing. Once the
    /// core takes it again, `upgrade` writes the root as `new` does.
    #[test]
    fn the_skeleton_s_root_gives_only_what_a_member_takes() {
        let pins = Pins::current();
        let older = Pins {
            agent_cli: String::from(MADE_AT),
            ..Pins::current()
        };
        let made = |pins: &Pins| {
            let db = [String::from("db")];
            plan(
                crate::DEMO,
                &db,
                true,
                "demo",
                Target::Missing,
                &Home::Own,
                pins,
            )
            .unwrap()
            .files
        };
        fn at<'f>(files: &'f mut [File], path: &str) -> &'f mut String {
            let file = files.iter_mut().find(|f| f.path == path);
            &mut file.unwrap().contents
        }
        let root = |files: &[File]| at(&mut files.to_vec(), "Cargo.toml").clone();
        let core = "crates/demo-core/Cargo.toml";
        let taking = "schemars.workspace = true\n";
        let mut untaken = made(&older);
        let manifest = at(&mut untaken, core);
        *manifest = generated::state(manifest).1.replace(taking, "");
        // Its own too: it derives no schema.
        *at(&mut untaken, "crates/demo-core/src/lib.rs") = String::from("pub struct Entry;\n");
        let upgraded = |files: &[File]| {
            let plan = align(&Written(files), None, &pins, &Lacking).unwrap();
            assert!(plan.findings.is_empty(), "{:?}", plan.findings);
            over(files.to_vec(), plan.files)
        };
        let now = upgraded(&untaken);
        let full = root(&made(&pins));
        let (before, rest) = full.split_once("# The JSON Schema of each").unwrap();
        let (_, after) = rest.split_once(SCHEMARS).unwrap();
        let body = generated::state(&format!("{before}{after}")).1;
        assert_eq!(root(&now), generated::headed("Cargo.toml", &body));
        assert_eq!(root_findings(&now, &pins), []);
        assert_eq!(upgraded(&now), now);
        // A pin set by hand, on the root with the line and on the one
        // without: the skeleton's still.
        for files in [&untaken, &now] {
            let mut set = files.clone();
            let pinned = at(&mut set, "Cargo.toml");
            *pinned = pinned
                .replace(MADE_AT, SET_TO)
                .replace(&pins.agent_cli, SET_TO);
            assert_eq!(generated::state(pinned).0, generated::State::Edited);
            assert_eq!(root(&upgraded(&set)), root(&now));
        }
        let mut again = now;
        at(&mut again, core).push_str(&format!("\n[dev-dependencies]\n{taking}"));
        let found = root_findings(&again, &pins);
        let said: Vec<_> = found.iter().map(|d| d.finding.as_str()).collect();
        assert_eq!(
            said,
            [
                "Cargo.toml is as an older skeleton wrote it, or for members that took other dependencies from the workspace"
            ]
        );
        assert_eq!(root(&upgraded(&again)), full);
    }

    /// `add` on a tool whose own core manifest its capability changes: a diff
    /// that takes a dependency, which the root gives only once it is taken,
    /// has a fix that says to run `upgrade` after it, which writes the line.
    /// One that only adds a feature to a dependency already taken does not.
    #[test]
    fn a_diff_that_takes_from_the_workspace_is_followed_by_upgrade() {
        let pins = Pins::current();
        let core = "crates/demo-core/Cargo.toml";
        // The files `add` writes to a tool made with `with`, and the diff and
        // fix of its own core manifest.
        let added = |with: &[String], capability| {
            let target = Target::Missing;
            let made = plan(crate::DEMO, with, true, "demo", target, &Home::Own, &pins);
            let mut files = made.unwrap().files;
            files
                .iter_mut()
                .filter(|f| f.path == core)
                .for_each(|f| f.contents = generated::state(&f.contents).1);
            let added = align(&Written(&files), Some(capability), &pins, &Lacking).unwrap();
            let mut own = added.findings.into_iter();
            let own = own.find(|f| f.finding.starts_with(core)).unwrap();
            (added.files, own.diff.unwrap(), own.fix)
        };
        let upgrade = "then run `agent-cli upgrade`";
        let (files, _, fix) = added(&[], "serve");
        let root = files.iter().find(|f| f.path == "Cargo.toml").unwrap();
        assert!(!root.contents.contains("schemars"), "{}", root.contents);
        assert!(fix.contains(upgrade), "{fix}");
        // Its context holds the dependency the feature is added to.
        let (_, diff, fix) = added(&[String::from("db")], "jobs");
        assert!(
            diff.contains("\n agent-cli-runtime = { workspace = true"),
            "{diff}"
        );
        assert!(diff.contains("\n+    \"job-command\",\n"), "{diff}");
        assert!(!fix.contains(upgrade), "{fix}");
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
            crate::DEMO,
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
            crate::DEMO,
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
    /// `agent-cli add postgres` to it: the gate, the tool's own, is a finding
    /// with the diff the capability's sections make; the seeds whose
    /// templates have a postgres section (the CI workflow, the README) are
    /// no finding, since a seed is diffed only against what an older
    /// skeleton wrote there.
    #[test]
    fn a_current_skeleton_s_file_without_its_header_is_the_tool_s_own() {
        let made = plan(
            crate::DEMO,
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
        assert!(written.is_empty(), "upgrade wrote {written:?}");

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
        assert_eq!(own.len(), 1, "add postgres: {own:?}");
        assert!(
            own[0].finding.starts_with("gate.sh "),
            "add postgres: {own:?}"
        );
        let diff = own[0].diff.as_deref().unwrap();
        assert!(
            diff.lines()
                .any(|line| line.starts_with('+') && line.contains("postgres")),
            "add postgres: {diff}"
        );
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
            crate::DEMO,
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

    /// A tool made at a skeleton before 24, each file headed `generated by
    /// agent-cli, do not edit`: `doctor` calls each headed file stale and
    /// `upgrade` rewrites it with today's header, then writes nothing more. One
    /// edited under the old header it leaves, naming it with both ways out;
    /// one whose header was deleted it never writes.
    #[test]
    fn the_old_header_is_rewritten_while_its_hash_holds() {
        let pins = Pins::current();
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let old = |contents: &str| {
            if generated::state(contents).0 == generated::State::Own {
                return contents.to_owned();
            }
            let line = contents
                .lines()
                .find(|line| line.contains(generated::MARK))
                .unwrap();
            let (_, hash) = line.split_once(", ").unwrap();
            let hash = &hash[..16];
            let comment = &line[..line.find(generated::MARK).unwrap()];
            contents.replacen(
                line,
                &format!(
                    "{comment}generated by agent-cli, do not edit: skeleton {}, {hash}",
                    crate::VERSION - 1
                ),
                1,
            )
        };
        let files: Vec<File> = made
            .files
            .iter()
            .cloned()
            .map(|file| File {
                contents: old(&file.contents),
                ..file
            })
            .collect();
        let headed: Vec<&str> = files
            .iter()
            .filter(|f| generated::outdated(&f.contents))
            .map(|f| f.path.as_str())
            .collect();
        assert!(headed.len() > 3, "{headed:?}");
        for file in &files {
            if headed.contains(&file.path.as_str()) {
                assert_eq!(
                    generated::state(&file.contents).0,
                    generated::State::Skeleton,
                    "{}",
                    file.path
                );
            }
        }
        let stale: Vec<_> = drift::doctor(&Written(&files), &pins, &Lacking)
            .into_iter()
            .filter(|d| d.rule == drift::Rule::Skeleton)
            .flat_map(|d| d.files)
            .collect();
        for path in &headed {
            assert!(stale.iter().any(|f| f == path), "{path}: {stale:?}");
        }
        let upgraded = align(&Written(&files), None, &pins, &Lacking).unwrap();
        for path in &headed {
            let file = upgraded.files.iter().find(|f| f.path == *path).unwrap();
            let now = made.files.iter().find(|f| f.path == *path).unwrap();
            assert_eq!(file.contents, now.contents, "{path}");
            assert!(!file.contents.contains("do not edit"), "{path}");
        }
        let mut after = files.clone();
        for file in &upgraded.files {
            match after.iter_mut().find(|f| f.path == file.path) {
                Some(f) => f.contents = file.contents.clone(),
                None => after.push(file.clone()),
            }
        }
        let again = align(&Written(&after), None, &pins, &Lacking).unwrap();
        assert!(again.files.is_empty(), "{:?}", again.files);

        // One edited under its old header is left, named with both ways out.
        let gate = headed.iter().find(|p| **p == "gate.sh").unwrap();
        let mut edited = files.clone();
        edited
            .iter_mut()
            .find(|f| f.path == *gate)
            .unwrap()
            .contents
            .push_str("echo mine\n");
        let upgraded = align(&Written(&edited), None, &pins, &Lacking).unwrap();
        assert!(upgraded.files.iter().all(|f| f.path != *gate));
        let left = upgraded
            .findings
            .iter()
            .find(|f| f.finding.starts_with("gate.sh was edited"))
            .unwrap();
        assert!(
            left.fix
                .contains("delete its header line to keep the edits"),
            "{}",
            left.fix
        );
        assert!(left.fix.contains("agent-cli upgrade"), "{}", left.fix);
        let named = drift::doctor(&Written(&edited), &pins, &Lacking)
            .into_iter()
            .find(|d| d.rule == drift::Rule::Edited)
            .unwrap();
        assert_eq!(named.files, [String::from("gate.sh")]);
        assert!(
            named.fix.contains("take the skeleton's back"),
            "{}",
            named.fix
        );

        // One whose header line was deleted is never written.
        let mut own = files.clone();
        let verify = own.iter_mut().find(|f| f.path == "verify.sh").unwrap();
        verify.contents = generated::state(&verify.contents).1;
        let upgraded = align(&Written(&own), None, &pins, &Lacking).unwrap();
        assert!(upgraded.files.iter().all(|f| f.path != "verify.sh"));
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
            crate::DEMO,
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
            &crate::Name::parse("demo", "", None).unwrap(),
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

    /// agent-cli's history over a skeleton raise that changed the CI
    /// workflow: `.0`, a commit of the skeleton before this one, as
    /// [`Thirteen`] holds it; then `.1`, of this skeleton.
    struct WorkflowRaised(String, String);

    impl History for WorkflowRaised {
        fn read(&self, commit: &str, path: &str) -> Option<String> {
            if commit != self.1 {
                return Thirteen(self.0.clone()).read(commit, path);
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

    /// A tool at an older skeleton and pin whose CI workflow, a seed, is as
    /// that skeleton wrote it: `upgrade` rewrites its files at this binary's
    /// pin, but keeps the record at the older skeleton while the seed's
    /// finding stands, so run again on what it wrote, the pin moved, it
    /// still names the workflow with the same diff. Once the workflow holds
    /// what the diff adds, an edit of the tool's own beside it, the seed is
    /// no finding and the record moves to this skeleton; then nothing is
    /// written.
    #[test]
    fn a_seed_s_finding_stands_after_upgrade_and_the_pin_move_until_it_takes_the_diff() {
        let pins = Pins::current();
        let made_at = Pins {
            agent_cli: String::from("1111111111111111111111111111111111111111"),
            ..pins.clone()
        };
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &made_at,
        )
        .unwrap();
        let history = WorkflowRaised(made_at.agent_cli.clone(), pins.agent_cli.clone());
        let shape = crate::Shape {
            release: true,
            in_repo: false,
            cluster: false,
        };
        let older_workflow = crate::written_at(
            &crate::Name::parse("demo", "", None).unwrap(),
            &[],
            shape,
            &made_at,
            crate::VERSION - 1,
            &history,
            crate::WORKFLOW,
        )
        .unwrap();
        let older = format!("skeleton = {}", crate::VERSION - 1);
        let mut files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file
                        .contents
                        .replace(&format!("skeleton = {}", crate::VERSION), &older),
                    crate::WORKFLOW => older_workflow.clone(),
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let workflow_finding = |files: &[File]| {
            let upgraded = align(&Written(files), None, &pins, &history).unwrap();
            let own: Vec<_> = upgraded
                .findings
                .iter()
                .filter(|f| f.finding.contains("is the tool's own"))
                .cloned()
                .collect();
            (upgraded.files, own)
        };
        let (written, own) = workflow_finding(&files);
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].finding.starts_with(".github/workflows/gate.yml "));
        let diff = own[0].diff.clone().unwrap();
        // The pin moves with the files written; the record keeps its number.
        assert!(
            written.iter().any(|f| f.path == "Cargo.toml"),
            "{written:?}"
        );
        let record = written.iter().find(|f| f.path == "agent-cli.toml");
        assert!(
            record.is_none_or(|f| f.contents.contains(&older)),
            "{record:?}"
        );
        for file in written {
            match files.iter_mut().find(|f| f.path == file.path) {
                Some(at) => *at = file,
                None => files.push(file),
            }
        }
        let (written, own) = workflow_finding(&files);
        assert_eq!(written, [] as [File; 0]);
        assert_eq!(own.len(), 1, "{own:?}");
        assert_eq!(own[0].diff.as_deref(), Some(diff.as_str()));
        // The diff taken, with a line of the tool's own beside it.
        let now = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let taken = now
            .files
            .iter()
            .find(|f| f.path == crate::WORKFLOW)
            .unwrap();
        let taken = format!("{}# the tool's own\n", taken.contents);
        for file in &mut files {
            if file.path == crate::WORKFLOW {
                file.contents = taken.clone();
            }
        }
        let (written, own) = workflow_finding(&files);
        assert_eq!(own, []);
        // The tool took the raise: the record moves to it, then nothing.
        let paths: Vec<&str> = written.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["agent-cli.toml"]);
        let moved = format!("skeleton = {}\n", crate::VERSION);
        assert!(written[0].contents.contains(&moved), "{written:?}");
        files.retain(|f| f.path != "agent-cli.toml");
        files.extend(written);
        assert_eq!(workflow_finding(&files), (Vec::new(), Vec::new()));
    }

    /// A tool at an older skeleton whose CI workflow, a seed, took what this
    /// skeleton changes there in its own words, a line worded otherwise:
    /// `upgrade` names it, its fix naming `[[taken]]`, and keeps the record
    /// at the older skeleton; a `[[taken]]` of another file, or of the older
    /// skeleton's change, takes nothing. Recorded as this skeleton's change
    /// taken, the workflow is no finding, the record moves to this skeleton
    /// keeping the `[[taken]]`, and run again it writes and finds nothing.
    #[test]
    fn a_seed_that_took_the_diff_in_its_own_words_is_no_finding_once_recorded_taken() {
        let pins = Pins::current();
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let history = Thirteen(pins.agent_cli.clone());
        let (now, before) = (crate::VERSION, crate::VERSION - 1);
        let own_words = |text: &str| {
            text.replace(
                "      - name: The release's compilers\n",
                "      - name: Compilers, for the release\n",
            )
        };
        let mut files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file.contents.replace(
                        &format!("skeleton = {now}\n"),
                        &format!("skeleton = {before}\n"),
                    ),
                    crate::WORKFLOW => {
                        let worded = own_words(&file.contents);
                        assert_ne!(worded, file.contents);
                        worded
                    }
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let record = |files: &mut [File], taken: &str| {
            let at = files
                .iter_mut()
                .find(|f| f.path == "agent-cli.toml")
                .unwrap();
            let kept = at.contents.split("[[taken]]").next().unwrap().to_owned();
            at.contents = format!("{kept}{taken}");
        };
        let upgrade = |files: &[File]| {
            let upgraded = align(&Written(files), None, &pins, &history).unwrap();
            let own: Vec<_> = upgraded
                .findings
                .into_iter()
                .filter(|f| f.finding.contains("is the tool's own"))
                .collect();
            (upgraded.files, own)
        };
        let (written, own) = upgrade(&files);
        assert_eq!(written, [] as [File; 0]);
        assert_eq!(own.len(), 1, "{own:?}");
        assert!(own[0].finding.starts_with(".github/workflows/gate.yml "));
        let entry = format!(
            "`[[taken]]` with `file = \"{}\"` and `skeleton = {now}`",
            crate::WORKFLOW
        );
        assert!(own[0].fix.contains(&entry), "{}", own[0].fix);
        for other in [
            format!(
                "[[taken]]\nfile = \"{}\"\nskeleton = {before}\n",
                crate::WORKFLOW
            ),
            format!("[[taken]]\nfile = \"README.md\"\nskeleton = {now}\n"),
        ] {
            record(&mut files, &other);
            let (written, own) = upgrade(&files);
            assert_eq!((written.len(), own.len()), (0, 1), "{other}: {own:?}");
        }
        let taken = format!(
            "[[taken]]\nfile = \"{}\"\nskeleton = {now}\n",
            crate::WORKFLOW
        );
        record(&mut files, &taken);
        let (written, own) = upgrade(&files);
        assert_eq!(own, []);
        let paths: Vec<&str> = written.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["agent-cli.toml"]);
        let moved = &written[0].contents;
        assert!(moved.contains(&format!("skeleton = {now}\n")), "{moved}");
        assert!(moved.ends_with(&taken), "{moved}");
        files.retain(|f| f.path != "agent-cli.toml");
        files.extend(written);
        assert_eq!(upgrade(&files), (Vec::new(), Vec::new()));
    }

    /// agent-cli's history at one commit: the templates this binary embeds,
    /// but the one at `.1`, as the older skeleton wrote it without the line
    /// `.2`.
    struct Without(String, &'static str, &'static str);

    impl History for Without {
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
            if *template == self.1 {
                return Some(text.replacen(self.2, "", 1));
            }
            Some(String::from(*text))
        }

        fn changes(&self, commit: &str, _: &str) -> Vec<String> {
            only(commit, &self.0)
        }
    }

    /// A released tool at an older skeleton whose `packaging/release.sh` is
    /// its own, as that skeleton wrote it, lacking a line this one writes
    /// (lightbox at 24 before 25's desc checks): `doctor` answers an
    /// `untaken` finding naming it with `upgrade`'s fix, and `next` a task
    /// for it; once `[[taken]]` records it, or the file holds the diff, both
    /// answer none for it.
    #[test]
    fn doctor_and_next_answer_an_own_file_lacking_a_newer_skeleton_s_change() {
        let pins = Pins::current();
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let line = "#                             the desc and the skill are as vet says; then\n";
        let history = Without(pins.agent_cli.clone(), "packaging/release.sh", line);
        let (now, before) = (crate::VERSION, crate::VERSION - 1);
        let release = "packaging/release.sh";
        let applied = made.files.iter().find(|f| f.path == release).unwrap();
        let applied = generated::state(&applied.contents).1;
        let mut files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    "agent-cli.toml" => file.contents.replace(
                        &format!("skeleton = {now}\n"),
                        &format!("skeleton = {before}\n"),
                    ),
                    path if path == release => {
                        let own = generated::state(&file.contents).1;
                        assert!(own.contains(line));
                        own.replacen(line, "", 1)
                    }
                    _ => file.contents,
                };
                File { contents, ..file }
            })
            .collect();
        let untaken = |files: &[File]| -> Vec<drift::Drift> {
            drift::doctor(&Written(files), &pins, &history)
                .into_iter()
                .filter(|d| d.rule == drift::Rule::Untaken)
                .collect()
        };
        let found = untaken(&files);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].files, [release]);
        assert!(
            found[0]
                .finding
                .starts_with("packaging/release.sh is the tool's own")
        );
        let entry = format!("`[[taken]]` with `file = \"{release}\"` and `skeleton = {now}`");
        assert!(found[0].fix.contains(&entry), "{}", found[0].fix);
        assert!(found[0].fix.contains("`agent-cli upgrade --dry-run`"));
        let tasks = drift::tasks(&found);
        let kinds: Vec<_> = tasks
            .iter()
            .map(|t| (t.kind.as_str(), t.files.clone()))
            .collect();
        assert_eq!(kinds, [("drift-untaken", vec![String::from(release)])]);
        // Without the older template there is no diff, and no finding.
        let lacking = drift::doctor(&Written(&files), &pins, &Lacking);
        assert!(lacking.iter().all(|d| d.rule != drift::Rule::Untaken));

        let mut recorded = files.clone();
        let record = recorded
            .iter_mut()
            .find(|f| f.path == "agent-cli.toml")
            .unwrap();
        record.contents.push_str(&format!(
            "\n[[taken]]\nfile = \"{release}\"\nskeleton = {now}\n"
        ));
        assert_eq!(untaken(&recorded), []);

        let own = files.iter_mut().find(|f| f.path == release).unwrap();
        own.contents = applied;
        assert_eq!(untaken(&files), []);
    }

    /// A released tool at an older skeleton whose `factorium.toml` is its
    /// own, the line above `[cut]` its own words: lacking the line this
    /// skeleton adds to `[cut]`, or holding it verbatim beside that other
    /// context, `upgrade` and `doctor` answer a finding whose fix says to
    /// record a change applied by hand there in `[[taken]]`; recorded,
    /// neither does.
    #[test]
    fn a_change_applied_beside_other_context_is_a_finding_saying_to_record_it() {
        let pins = Pins::current();
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let wait = "wait = \"packaging/release.sh publish $FACTORIUM_VERSION\"\n";
        let template = "crates/agent-cli-skeleton/templates/factorium.toml";
        let history = Without(pins.agent_cli.clone(), template, wait);
        let (now, before) = (crate::VERSION, crate::VERSION - 1);
        let whole = made.files.iter().find(|f| f.path == "factorium.toml");
        let whole = generated::state(&whole.unwrap().contents).1;
        let applied = whole.replacen("\n[cut]\n", "\n# The tool's own words.\n[cut]\n", 1);
        assert_ne!(applied, whole);
        let lacking = applied.replacen(wait, "", 1);
        assert_ne!(lacking, applied);
        let entry = format!("[[taken]]\nfile = \"factorium.toml\"\nskeleton = {now}\n");
        // The fixes `upgrade` and `doctor` answer for the file holding `own`.
        let fixes = |own: &str, entry: &str| -> Vec<String> {
            let mut files = made.files.clone();
            for file in &mut files {
                match file.path.as_str() {
                    "factorium.toml" => file.contents = String::from(own),
                    "agent-cli.toml" => {
                        let (is, was) = (
                            format!("skeleton = {now}\n"),
                            format!("skeleton = {before}\n"),
                        );
                        file.contents = format!("{}\n{entry}", file.contents.replace(&is, &was));
                    }
                    _ => {}
                }
            }
            let upgraded = align(&Written(&files), None, &pins, &history).unwrap();
            let upgrade = (upgraded.findings.into_iter())
                .filter(|f| f.finding.starts_with("factorium.toml is the tool's own"))
                .map(|f| f.fix);
            let doctor = drift::doctor(&Written(&files), &pins, &history)
                .into_iter()
                .filter(|d| d.rule == drift::Rule::Untaken)
                .map(|d| d.fix);
            upgrade.chain(doctor).collect()
        };
        for own in [&lacking, &applied] {
            let found = fixes(own, "");
            assert_eq!(found.len(), 2, "{found:?}");
            for fix in found {
                assert!(
                    fix.contains("by hand beside context of its own")
                        && fix.contains("`[[taken]]` with `file = \"factorium.toml\"`"),
                    "{fix}"
                );
            }
        }
        assert_eq!(fixes(&applied, &entry), [] as [String; 0]);
    }

    /// A tool made at `pins`, its root Cargo.toml under a header whose hash
    /// names no content it holds, as a hand-set pin leaves it.
    fn stale_hash(pins: &Pins) -> Vec<File> {
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            pins,
        )
        .unwrap();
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
            crate::DEMO,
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
            crate::DEMO,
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
        plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            pins,
        )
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
    /// set by hand to another commit, of that skeleton or of this one,
    /// which changes the root's template: the skeleton's still, read from
    /// the older skeleton's last commit, not from the one it is pinned to.
    /// `doctor` answers `skeleton` for it, never `edited`; `upgrade`
    /// rewrites it as this skeleton writes it, with no `edited`,
    /// `workspace_dependency` or own-file finding, and `doctor` then answers
    /// nothing for it.
    #[test]
    fn a_manifest_with_a_pin_set_by_hand_stays_the_skeleton_s() {
        rewritten_as_this_skeleton_s(&Older(String::from(SET_TO)));
        rewritten_as_this_skeleton_s(&Raised(String::from(MADE_AT), String::from(SET_TO)));
    }

    fn rewritten_as_this_skeleton_s(history: &impl History) {
        let pins = Pins::current();
        let mut files = hand_pinned();
        assert_eq!(root_rules(&files, history), ["skeleton"]);
        agree(&files, history);
        let upgraded = align(&Written(&files), None, &pins, history).unwrap();
        let rules = ["was edited", "takes `", "is the tool's own"];
        assert!(
            !upgraded
                .findings
                .iter()
                .any(|f| rules.iter().any(|rule| f.finding.contains(rule))),
            "{:?}",
            upgraded.findings
        );
        assert_eq!(
            upgraded.files.iter().find(|f| f.path == "Cargo.toml"),
            Some(&root_as_new(&pins))
        );
        for file in upgraded.files {
            files.retain(|f| f.path != file.path);
            files.push(file);
        }
        assert_eq!(root_rules(&files, history), [] as [&str; 0]);
    }

    /// A headed root Cargo.toml `doctor` calls `edited`, wherever no
    /// history says otherwise: `upgrade` answers the same finding for it,
    /// never drops it, and `doctor` gives no `pin` fix that would edit it
    /// by hand once more.
    /// A `--desc` the files cannot quote as it is, or a `--when` over more
    /// than one line, is refused, naming each.
    #[test]
    fn new_refuses_a_desc_it_cannot_quote_and_a_when_of_two_lines() {
        let asked = crate::Asked {
            desc: "Keeps \"demo\" entries",
            when: "Use when\nit keeps entries",
            ..crate::DEMO
        };
        let faults = plan(
            asked,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap_err();
        let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
        assert_eq!(codes, [Refusal::BadDesc, Refusal::BadWhen], "{faults:?}");
        // A backslash alone is refused as a quote is.
        let asked = crate::Asked {
            desc: "Keeps C:\\demo entries",
            ..crate::DEMO
        };
        let faults = plan(
            asked,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap_err();
        let codes: Vec<Refusal> = faults.iter().map(|fault| fault.code).collect();
        assert_eq!(codes, [Refusal::BadDesc], "{faults:?}");
    }

    /// `new` writes the tool's own words where they belong, none of the
    /// skeleton's: `--desc` in `agent-cli.toml`, copied into the binary's
    /// manifest, and `--when` as its skill's description; `upgrade` then
    /// keeps the copy, read from the record.
    #[test]
    fn new_writes_the_desc_and_the_skill_s_when_and_upgrade_keeps_them() {
        let pins = Pins::current();
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &pins,
        )
        .unwrap();
        let read = |path: &str| {
            made.files
                .iter()
                .find(|file| file.path == path)
                .map(|file| file.contents.clone())
                .unwrap_or_else(|| panic!("no {path}"))
        };
        let desc = format!("\"{}\"", crate::DEMO.desc);
        assert!(read("agent-cli.toml").contains(&format!("\ndesc = {desc}\n")));
        assert!(read("crates/demo/Cargo.toml").contains(&format!("\ndescription = {desc}\n")));
        let skill = read("skills/demo/SKILL.md");
        assert!(
            skill.contains(&format!("\ndescription: {}\n", crate::DEMO.when)),
            "{skill}"
        );
        for file in &made.files {
            for stock in ["Say here what it is for", "binary: parses a command"] {
                assert!(!file.contents.contains(stock), "{}: {stock}", file.path);
            }
        }
        let upgraded = align(&Written(&made.files), None, &pins, &Lacking).unwrap();
        for file in upgraded
            .files
            .iter()
            .filter(|f| f.path.ends_with("Cargo.toml"))
        {
            assert!(
                !file.contents.contains("description = \"\""),
                "{}",
                file.path
            );
        }
        assert!(
            !upgraded
                .files
                .iter()
                .any(|f| f.path == "crates/demo/Cargo.toml"),
            "{:?}",
            upgraded.files.iter().map(|f| &f.path).collect::<Vec<_>>()
        );
    }

    /// A tool of the skeleton before this one whose `agent-cli.toml` has
    /// no `desc`, its binary's manifest holding that skeleton's stock
    /// `description`: `upgrade` names the missing `desc` and its fix, and
    /// neither writes nor offers `description = ""`; once the `desc` is
    /// added, it writes that `desc` there.
    #[test]
    fn upgrade_names_a_missing_desc_and_never_blanks_the_description() {
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let (desc, stock) = (
            format!("description = \"{}\"", crate::DEMO.desc),
            "description = \"The demo binary: parses a command into a Request, carries it to handle, prints its Answer\"",
        );
        let desc_line = format!("desc = \"{}\"\n", crate::DEMO.desc);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    crate::record::PATH => file.contents.replace(&desc_line, "").replace(
                        &format!("skeleton = {}\n", crate::VERSION),
                        &format!("skeleton = {}\n", crate::VERSION - 1),
                    ),
                    // As the skeleton before wrote it, hashed under its header.
                    "crates/demo/Cargo.toml" => generated::headed(
                        &file.path,
                        &generated::state(&file.contents).1.replace(&desc, stock),
                    ),
                    _ => file.contents.clone(),
                };
                File { contents, ..file }
            })
            .collect();
        let upgraded = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap();
        let blank = "description = \"\"";
        for finding in &upgraded.findings {
            assert!(
                !finding.diff.as_deref().unwrap_or_default().contains(blank),
                "{finding:?}"
            );
        }
        for file in &upgraded.files {
            assert!(!file.contents.contains(blank), "{}", file.path);
        }
        let named: Vec<_> = upgraded
            .findings
            .iter()
            .filter(|f| f.finding.contains("crates/demo/Cargo.toml"))
            .map(|f| (f.finding.as_str(), f.fix.as_str()))
            .collect();
        assert_eq!(
            named,
            [(
                "agent-cli.toml has no `desc`, which the skeleton copies into crates/demo/Cargo.toml: upgrade leaves crates/demo/Cargo.toml as it is",
                "add `desc = \"<what it does for an agent>\"` to agent-cli.toml under `name` (`agent-cli help release`), then run `agent-cli upgrade` again",
            )]
        );
        let described: Vec<File> = files
            .into_iter()
            .map(|file| match file.path.as_str() {
                crate::record::PATH => File {
                    contents: file.contents.replace(
                        "name = \"demo\"\n",
                        &format!("name = \"demo\"\n{desc_line}"),
                    ),
                    ..file
                },
                _ => file,
            })
            .collect();
        let upgraded = align(&Written(&described), None, &Pins::current(), &Lacking).unwrap();
        let written = upgraded
            .files
            .iter()
            .map(|f| f.contents.as_str())
            .chain(upgraded.findings.iter().filter_map(|f| f.diff.as_deref()));
        assert!(
            written
                .into_iter()
                .any(|text| text.contains(&format!("+{desc}"))
                    || text.contains(&format!("\n{desc}\n"))),
            "{:?}",
            upgraded.findings
        );
    }

    /// A tool whose binary's manifest is its own, unheaded, keeps its
    /// sentence there and no `desc` in `agent-cli.toml`: `upgrade` asks for
    /// no `desc`, and offers no `description = ""`.
    #[test]
    fn upgrade_asks_no_desc_of_a_tool_whose_binary_manifest_is_its_own() {
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let desc_line = format!("desc = \"{}\"\n", crate::DEMO.desc);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| {
                let contents = match file.path.as_str() {
                    crate::record::PATH => file.contents.replace(&desc_line, ""),
                    "crates/demo/Cargo.toml" => generated::state(&file.contents).1,
                    _ => file.contents.clone(),
                };
                File { contents, ..file }
            })
            .collect();
        let upgraded = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap();
        for finding in &upgraded.findings {
            assert!(!finding.finding.contains("no `desc`"), "{finding:?}");
            assert!(
                !finding
                    .diff
                    .as_deref()
                    .unwrap_or_default()
                    .contains("description = \"\""),
                "{finding:?}"
            );
        }
        for file in &upgraded.files {
            assert!(
                !file.contents.contains("description = \"\""),
                "{}",
                file.path
            );
        }
    }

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
            crate::DEMO,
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

    /// A tool whose record names a skeleton newer than this agent-cli's is
    /// refused `newer_skeleton`, naming both numbers, never upgraded down.
    #[test]
    fn a_tool_of_a_newer_skeleton_is_refused_naming_both() {
        let made = plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            Target::Missing,
            &Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let (now, newer) = (crate::VERSION, crate::VERSION + 1);
        let files: Vec<File> = made
            .files
            .into_iter()
            .map(|file| match file.path.as_str() {
                crate::record::PATH => File {
                    contents: file.contents.replace(
                        &format!("skeleton = {now}\n"),
                        &format!("skeleton = {newer}\n"),
                    ),
                    ..file
                },
                _ => file,
            })
            .collect();
        let faults = align(&Written(&files), None, &Pins::current(), &Lacking).unwrap_err();
        let faults: Vec<_> = faults
            .iter()
            .map(|f| (f.code, f.message.as_str()))
            .collect();
        let message =
            format!("agent-cli.toml records skeleton {newer}; this agent-cli writes {now}");
        assert_eq!(faults, [(crate::Refusal::NewerSkeleton, message.as_str())]);
    }
}
