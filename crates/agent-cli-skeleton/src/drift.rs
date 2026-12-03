//! `agent-cli doctor` and `next`: where a tool's repository departs from
//! the current rules without declaring it, each drift with its fix, and the
//! same drift as the tasks factorium's idle work files. A tool made by
//! `agent-cli new` is read from its `agent-cli.toml`; one made by hand, from
//! its repository alone.

use crate::{
    Finding, Pins, Tree, VERSION,
    align::{self, Kind},
    generated,
    record::{self, Record},
};

/// Each rule `agent-cli doctor` checks, by the code its findings carry and a
/// `[[departure]]` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, agent_help::Help)]
pub enum Rule {
    /// The repository has no `agent-cli.toml`, the record of the tool's name, capabilities, release and departures.
    Record,
    /// A file of the skeleton is missing, or still as an older skeleton or pin wrote it: `agent-cli upgrade` rewrites it.
    Skeleton,
    /// A file headed as the skeleton's was edited under its header, so `agent-cli upgrade` neither rewrites it nor counts it the tool's own.
    Edited,
    /// A manifest the tool owns pins agent-help or agent-cli-runtime to a commit other than this agent-cli's.
    Pin,
    /// There is no `gate.sh`, the one definition of "may land".
    Gate,
    /// No crate enables Flux (`[package.metadata.flux]`), or there is no `verify.sh` to run it.
    Flux,
    /// `gate.sh` does not run one of the fits, slimfit, truefit and docfit.
    Fit,
    /// No manifest depends on agent-help: the help is not the manual.
    Help,
    /// There is no `README.md`.
    Readme,
    /// There is no `skills/<name>/SKILL.md`.
    Skill,
    /// The tool is released, and there is no `packaging/release.sh`.
    Release,
    /// A `[[departure]]` names no rule of this table, or its `adr` is no file of the repository: it declares nothing.
    Departure,
}

impl Rule {
    /// The code, as findings print it and a departure names it.
    pub fn code(self) -> &'static str {
        agent_help::Table::entry(&self).name
    }

    /// The rule whose code is `code`.
    fn named(code: &str) -> Option<Rule> {
        RULES.into_iter().find(|rule| rule.code() == code)
    }
}

/// Every rule, in the order `doctor` answers them.
const RULES: [Rule; 12] = [
    Rule::Record,
    Rule::Skeleton,
    Rule::Edited,
    Rule::Pin,
    Rule::Gate,
    Rule::Flux,
    Rule::Fit,
    Rule::Help,
    Rule::Readme,
    Rule::Skill,
    Rule::Release,
    Rule::Departure,
];

/// The fits every gate runs.
const FITS: [&str; 3] = ["slimfit", "truefit", "docfit"];

/// One drift: the rule, what departs from it, the fix, and the files the fix
/// changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drift {
    pub rule: Rule,
    pub finding: String,
    pub fix: String,
    pub files: Vec<String>,
}

impl Drift {
    fn new(rule: Rule, finding: String, fix: String, files: &[&str]) -> Drift {
        let files = files.iter().map(|file| String::from(*file)).collect();
        Drift {
            rule,
            finding,
            fix,
            files,
        }
    }
}

/// Every drift of the repository `tree`, by the rules' order, but each rule
/// a valid `[[departure]]` declares.
pub fn doctor(tree: &impl Tree) -> Vec<Drift> {
    let text = tree.read(record::PATH);
    let record = text.as_deref().map(record::parse).unwrap_or(Record {
        release: true,
        ..Record::default()
    });
    let manifest = tree.read("Cargo.toml").unwrap_or_default();
    let name = record
        .name
        .clone()
        .or_else(|| align::first_member(&manifest).map(String::from))
        .or_else(|| package(&manifest))
        .unwrap_or_else(|| String::from("<name>"));
    let mut drifts = Vec::new();
    if text.is_none() {
        drifts.push(Drift::new(
            Rule::Record,
            String::from("no agent-cli.toml records the tool's choices and departures"),
            format!(
                "write agent-cli.toml: `name = \"{name}\"`, `with = [<capabilities>]`, `release = true` or `false`, and a `[[departure]]` with `rule` and `adr` for each rule the tool keeps otherwise, as `agent-cli help alignment` says"
            ),
            &[record::PATH],
        ));
    }
    let departed = departures(tree, &record, &mut drifts);
    let generated = skeleton(tree, &record, &manifest, &mut drifts);
    drifts.extend(pins(tree, &generated));
    let gate = tree.read("gate.sh");
    if gate.is_none() {
        drifts.push(Drift::new(
            Rule::Gate,
            String::from("there is no gate.sh"),
            String::from("write gate.sh as `agent-cli help gate` says"),
            &["gate.sh"],
        ));
    }
    let manifests = manifests(tree);
    let flux = manifests
        .iter()
        .any(|(_, text)| text.contains("[package.metadata.flux]"));
    if !flux || tree.read("verify.sh").is_none() {
        drifts.push(Drift::new(
            Rule::Flux,
            String::from("no pure crate is checked by Flux through verify.sh"),
            String::from(
                "enable Flux on each pure crate and run it from gate.sh with verify.sh, as `agent-cli help flux` says",
            ),
            &["verify.sh"],
        ));
    }
    for fit in FITS {
        if gate.as_deref().is_some_and(|gate| !gate.contains(fit)) {
            drifts.push(Drift::new(
                Rule::Fit,
                format!("gate.sh does not run {fit}"),
                format!("add {fit} to gate.sh with its own init, as `{fit} --help` says"),
                &["gate.sh"],
            ));
        }
    }
    if !manifests
        .iter()
        .any(|(_, text)| text.contains("agent-help"))
    {
        drifts.push(Drift::new(
            Rule::Help,
            String::from("no crate depends on agent-help"),
            String::from(
                "move the help onto agent-help, in a commit of its own, as `agent-cli help manual` says",
            ),
            &["Cargo.toml"],
        ));
    }
    if tree.read("README.md").is_none() {
        drifts.push(Drift::new(
            Rule::Readme,
            String::from("there is no README.md"),
            String::from("write README.md as `agent-cli help manual` says"),
            &["README.md"],
        ));
    }
    let skilled = tree
        .entries("skills")
        .iter()
        .any(|skill| tree.read(&format!("skills/{skill}/SKILL.md")).is_some());
    if !skilled {
        let skill = format!("skills/{name}/SKILL.md");
        drifts.push(Drift::new(
            Rule::Skill,
            format!("there is no {skill}"),
            format!("write {skill} as `agent-cli help manual` says"),
            &[&skill],
        ));
    }
    if record.release && tree.read("packaging/release.sh").is_none() {
        drifts.push(Drift::new(
            Rule::Release,
            String::from("the release (packaging/release.sh, the CI workflow) is not written yet"),
            String::from(
                "write it as `agent-cli help release` says, or record `release = false` in agent-cli.toml",
            ),
            &["packaging/release.sh"],
        ));
    }
    drifts.retain(|drift| !departed.contains(&drift.rule));
    drifts.sort_by_key(|drift| RULES.iter().position(|rule| *rule == drift.rule));
    drifts
}

/// The name of the package `manifest` declares first.
fn package(manifest: &str) -> Option<String> {
    let (_, package) = manifest.split_once("[package]")?;
    let line = package
        .lines()
        .find(|line| line.trim_start().starts_with("name"))?;
    let (_, name) = line.split_once('"')?;
    name.split_once('"').map(|(name, _)| String::from(name))
}

/// The rules `record` departs from validly; a drift for each departure that
/// declares nothing.
fn departures(tree: &impl Tree, record: &Record, drifts: &mut Vec<Drift>) -> Vec<Rule> {
    let mut departed = Vec::new();
    for departure in &record.departures {
        let rule = Rule::named(&departure.rule).filter(|rule| *rule != Rule::Departure);
        let adr = !departure.adr.is_empty() && tree.read(&departure.adr).is_some();
        match rule {
            Some(rule) if adr => departed.push(rule),
            Some(_) => drifts.push(Drift::new(
                Rule::Departure,
                format!(
                    "the departure from `{}` names `{}`, which is no file here",
                    departure.rule, departure.adr
                ),
                String::from(
                    "set its `adr` to the decision record's path, as docs/adr/<number>-<title>.md",
                ),
                &[record::PATH],
            )),
            None => drifts.push(Drift::new(
                Rule::Departure,
                format!("a departure names `{}`, which is no rule", departure.rule),
                String::from(
                    "name a rule `agent-cli doctor --help` lists, or delete the departure",
                ),
                &[record::PATH],
            )),
        }
    }
    departed
}

/// The drift of the files of the skeleton of a tool `agent-cli new` made;
/// the paths of those still the skeleton's.
fn skeleton(
    tree: &impl Tree,
    record: &Record,
    manifest: &str,
    drifts: &mut Vec<Drift>,
) -> Vec<String> {
    let mut generated = Vec::new();
    let Some(skeleton) = record.skeleton else {
        return generated;
    };
    let tool = match align::tool(record.clone(), manifest) {
        Ok(tool) => tool,
        Err(faults) => {
            for fault in faults {
                drifts.push(Drift::new(
                    Rule::Skeleton,
                    fault.message,
                    fault.fix,
                    &[record::PATH],
                ));
            }
            return generated;
        }
    };
    if skeleton < VERSION {
        drifts.push(Drift::new(
            Rule::Skeleton,
            format!("agent-cli.toml records skeleton {skeleton}, not {VERSION}"),
            String::from("run `agent-cli upgrade`"),
            &[record::PATH],
        ));
    }
    for surveyed in align::survey(tree, &tool, &tool.chosen) {
        let path = surveyed.file.path.as_str();
        if !matches!(surveyed.kind, Kind::Own | Kind::Edited) {
            generated.push(String::from(path));
        }
        match surveyed.kind {
            Kind::Current | Kind::Own => {}
            Kind::Missing | Kind::Stale => drifts.push(Drift::new(
                Rule::Skeleton,
                match surveyed.kind {
                    Kind::Missing => format!("{path} of the skeleton is missing"),
                    _ => format!("{path} is as an older skeleton wrote it"),
                },
                String::from("run `agent-cli upgrade`"),
                &[path],
            )),
            Kind::Edited => drifts.push(Drift::new(
                Rule::Edited,
                format!("{path} was edited under its `{}` header", generated::MARK.trim_end()),
                String::from(
                    "delete its header line to make it the tool's own, or undo the edit to keep it the skeleton's",
                ),
                &[path],
            )),
        }
    }
    generated
}

/// The root manifest and each of `crates/`, by path.
fn manifests(tree: &impl Tree) -> Vec<(String, String)> {
    let mut paths = vec![String::from("Cargo.toml")];
    for krate in tree.entries("crates") {
        paths.push(format!("crates/{krate}/Cargo.toml"));
    }
    paths
        .into_iter()
        .filter_map(|path| tree.read(&path).map(|text| (path, text)))
        .collect()
}

/// A drift for each manifest the tool owns, none of `generated`, that pins
/// agent-help or agent-cli-runtime to a commit other than this binary's.
pub(crate) fn pins(tree: &impl Tree, generated: &[String]) -> Vec<Drift> {
    let current = Pins::current().agent_cli;
    let mut drifts = Vec::new();
    for (path, text) in manifests(tree) {
        if generated.contains(&path) {
            continue;
        }
        let stale = text.lines().any(|line| {
            line.contains("git = \"https://github.com/sunfmin/agent-cli\"")
                && line
                    .split_once("rev = \"")
                    .and_then(|(_, rev)| rev.split_once('"'))
                    .is_some_and(|(rev, _)| rev != current)
        });
        if stale {
            drifts.push(Drift::new(
                Rule::Pin,
                format!("{path} pins agent-cli's crates to another commit than {current}"),
                format!("set `rev = \"{current}\"` on each, then fix what the build says"),
                &[&path],
            ));
        }
    }
    drifts
}

/// What a tool `new` writes still lacks: the drift of the files it plans.
pub(crate) fn of_new(tree: &impl Tree) -> Vec<Finding> {
    doctor(tree)
        .into_iter()
        .map(|drift| Finding {
            finding: drift.finding,
            fix: drift.fix,
        })
        .collect()
}

/// A task of `next`, in the form factorium's idle work files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// `drift-<rule>`: factorium keeps one open issue per kind.
    pub kind: String,
    pub summary: String,
    pub files: Vec<String>,
    /// Each finding the task clears.
    pub evidence: Vec<String>,
    pub steps: String,
    pub accept: String,
}

/// `drifts` as tasks, one per drift that lands alone: the skeleton's files
/// are rewritten by one `agent-cli upgrade`, so their drift is one task.
pub fn tasks(drifts: &[Drift]) -> Vec<Task> {
    let mut tasks: Vec<Task> = Vec::new();
    for drift in drifts {
        let code = drift.rule.code();
        let merged = tasks
            .iter_mut()
            .find(|task| drift.rule == Rule::Skeleton && task.kind == kind(Rule::Skeleton));
        match merged {
            Some(task) => {
                task.files.extend(drift.files.iter().cloned());
                task.evidence.push(drift.finding.clone());
                task.summary = format!(
                    "{} findings: the skeleton is older than {VERSION}",
                    task.evidence.len()
                );
            }
            None => tasks.push(Task {
                kind: kind(drift.rule),
                summary: drift.finding.clone(),
                files: drift.files.clone(),
                evidence: vec![drift.finding.clone()],
                steps: format!("{}; then run the gate and commit", drift.fix),
                accept: format!("`agent-cli doctor` answers no `{code}` finding of these files"),
            }),
        }
    }
    tasks
}

/// A rule's task kind.
fn kind(rule: Rule) -> String {
    format!("drift-{}", rule.code())
}

#[cfg(test)]
mod tests {
    use super::{Rule, doctor, tasks};
    use crate::{File, Written};

    /// A repository of `files`, each `(path, contents)`.
    fn tree(files: &[(&str, &str)]) -> Vec<File> {
        files
            .iter()
            .map(|(path, contents)| File {
                path: String::from(*path),
                contents: String::from(*contents),
                executable: false,
                seed: false,
            })
            .collect()
    }

    fn rules(files: &[File]) -> Vec<&'static str> {
        doctor(&Written(files))
            .iter()
            .map(|drift| drift.rule.code())
            .collect()
    }

    const HAND_MADE: [(&str, &str); 3] = [
        ("Cargo.toml", "[package]\nname = \"tool\"\n"),
        ("gate.sh", "#!/bin/sh\ncargo test\nslimfit check\n"),
        ("README.md", "# tool\n"),
    ];

    #[test]
    fn a_tool_made_by_hand_is_read_from_its_repository() {
        assert_eq!(
            rules(&tree(&HAND_MADE)),
            ["record", "flux", "fit", "fit", "help", "skill", "release"]
        );
        let drifts = doctor(&Written(&tree(&HAND_MADE)));
        assert_eq!(drifts[5].files, ["skills/tool/SKILL.md"]);
        let mut flux_only = HAND_MADE.to_vec();
        flux_only.push(("crates/tool-core/Cargo.toml", "[package.metadata.flux]\n"));
        assert!(
            rules(&tree(&flux_only)).contains(&"flux"),
            "Flux without verify.sh"
        );
        let mut files = HAND_MADE.to_vec();
        files.push(("skills/tool/SKILL.md", "x"));
        files.push(("packaging/release.sh", "x"));
        files.push(("verify.sh", "x"));
        files.push((
            "crates/tool-core/Cargo.toml",
            "agent-help = { git = \"https://github.com/sunfmin/agent-cli\", rev = \"old\" }\n[package.metadata.flux]\n",
        ));
        files.push(("agent-cli.toml", "name = \"tool\"\nwith = []\n"));
        let drifts = doctor(&Written(&tree(&files)));
        assert_eq!(
            drifts
                .iter()
                .map(|drift| (drift.rule, drift.files.join(",")))
                .collect::<Vec<_>>(),
            [
                (Rule::Pin, String::from("crates/tool-core/Cargo.toml")),
                (Rule::Fit, String::from("gate.sh")),
                (Rule::Fit, String::from("gate.sh")),
            ]
        );
    }

    #[test]
    fn a_departure_declared_with_its_decision_is_no_drift_and_any_other_is() {
        let departing = |record: &str, adr: bool| {
            let mut files = HAND_MADE.to_vec();
            files.push(("agent-cli.toml", record));
            if adr {
                files.push(("docs/adr/0001-no-flux.md", "x"));
            }
            rules(&tree(&files))
        };
        let record = "release = false\n[[departure]]\nrule = \"flux\"\nadr = \"docs/adr/0001-no-flux.md\"\n[[departure]]\nrule = \"fit\"\nadr = \"docs/adr/0001-no-flux.md\"\n";
        assert_eq!(departing(record, true), ["help", "skill"]);
        assert_eq!(
            departing(record, false),
            [
                "flux",
                "fit",
                "fit",
                "help",
                "skill",
                "departure",
                "departure"
            ]
        );
        assert_eq!(
            departing(
                "release = false\n[[departure]]\nrule = \"nope\"\nadr = \"README.md\"\n",
                true
            ),
            ["flux", "fit", "fit", "help", "skill", "departure"]
        );
    }

    #[test]
    fn the_skeleton_s_drift_is_one_task_and_each_other_one_its_own() {
        let mut files = HAND_MADE.to_vec();
        files.push((
            "agent-cli.toml",
            "name = \"tool\"\nskeleton = 1\nwith = []\n",
        ));
        let drifts = doctor(&Written(&tree(&files)));
        let tasks = tasks(&drifts);
        let kinds: Vec<&str> = tasks.iter().map(|task| task.kind.as_str()).collect();
        assert_eq!(
            kinds,
            [
                "drift-skeleton",
                "drift-flux",
                "drift-fit",
                "drift-fit",
                "drift-help",
                "drift-skill",
                "drift-release"
            ]
        );
        let skeleton = drifts.iter().filter(|d| d.rule == Rule::Skeleton).count();
        assert_eq!(tasks[0].evidence.len(), skeleton);
        assert_eq!(tasks[0].files.len(), skeleton);
        assert!(
            skeleton > 10,
            "the record, then each file missing: {drifts:?}"
        );
        assert!(tasks[0].steps.starts_with("run `agent-cli upgrade`"));
        assert_eq!(
            tasks[2].accept,
            "`agent-cli doctor` answers no `fit` finding of these files"
        );
    }
}
