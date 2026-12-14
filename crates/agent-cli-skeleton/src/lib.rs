//! How a new tool's files look: the skeleton `agent-cli new` writes, each
//! file an embedded template under `templates/` (verify.sh is this repo's
//! own), filled with the tool's name and what it is pinned to, and holding
//! the code of each capability it chose. Pure: the effect crate reads the
//! target directory and writes what [`plan`] answers.
//!
//! A template holds every capability's code in sections, each kept or
//! dropped whole: a line ending in `{{#db}}` opens one kept when the tool
//! chose `db`, `{{^db}}` one kept when it did not, and `{{/db}}` closes it.
//! A section may name several, `{{#stream|jobs}}`, kept when it chose any;
//! sections nest, and the marker lines are never written. A section named
//! `release` is kept when the tool is released, and one named `in_repo` when
//! it is written into a subdirectory of an existing repository.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

pub mod align;
pub mod command;
mod crates;
mod diff;
pub mod drift;
pub mod generated;
mod lexed;
pub mod record;

use serde::{Deserialize, Serialize};

/// The skeleton's version, recorded in each new tool's `agent-cli.toml`:
/// raised whenever a template changes what a new tool gets.
pub const VERSION: u32 = 25;

/// The oldest truefit whose `truefit check` the skeleton's `gate.sh` runs:
/// the release that brought it. The gate refuses an older one, naming the
/// upgrade, and `new` names it as a finding; raising it raises [`VERSION`].
pub const TRUEFIT: &str = "0.1.44";

/// The lines of the skeleton's `gate.sh` that refuse a truefit older than
/// [`TRUEFIT`], naming the upgrade, filled: the guard its `truefit check`
/// follows, and the one a gate made by hand pastes before its own
/// (`agent-cli help gate`).
pub fn truefit_guard() -> String {
    let gate = include_str!("../templates/gate.sh");
    let Some((_, from)) = gate.split_once("\ntruefit_said=") else {
        return String::new();
    };
    let Some((guard, _)) = from.split_once("\ntruefit check\n") else {
        return String::new();
    };
    format!("truefit_said={guard}").replace("{{truefit}}", TRUEFIT)
}

/// The longest name a tool may have.
pub const MAX_NAME: usize = 40;

/// The agent-cli commit this binary was built from: a new tool's agent-help
/// is pinned to it.
pub const AGENT_CLI_COMMIT: &str = env!("AGENT_CLI_COMMIT");

/// How a file of the skeleton is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// The skeleton's while its header holds: `upgrade` rewrites it.
    Skeleton,
    /// The same, executable.
    Executable,
    /// Executable, and written only for a tool that keeps the sections
    /// of the name: `release`, or a capability.
    Only(&'static str),
    /// The skeleton's, not executable, written only for a tool that keeps
    /// the sections of the name.
    Kept(&'static str),
    /// Executable, written for a tool whose tests start a throwaway
    /// Postgres cluster: one with `postgres`, or whose manifest takes
    /// agent-cli-runtime's `cluster` without it, for which, unheaded, it is
    /// a copy of agent-cli's, never the tool's own.
    Cluster,
    /// A seed written only for a tool that is a repository of its own:
    /// one written into an existing repository has that repository's.
    Own,
    /// A seed: `new` writes it unheaded, the tool's own from the start,
    /// which the tool, a fit or rolesmith goes on editing; `upgrade` never
    /// writes it.
    Seed,
}

/// Each file of the skeleton: where it goes (a template itself), its
/// template's file from agent-cli's root, where an older commit holds it
/// too, what that file holds, and how it is written. A template
/// that is a manifest is `Cargo.toml.tmpl`: cargo, fetching this repo as a
/// git dependency, parses every file named `Cargo.toml` in it
/// (../../tests/manifests.sh holds that none is a template).
macro_rules! templates {
    ($(($path:literal, $template:literal, $mode:ident $(($only:literal))?)),* $(,)?) => {
        [$(($path, $template, include_str!(concat!("../../../", $template)), Mode::$mode $(($only))?)),*]
    };
}

const TEMPLATES: [(&str, &str, &str, Mode); 22] = templates![
    (
        ".gitignore",
        "crates/agent-cli-skeleton/templates/gitignore",
        Seed
    ),
    (
        "Cargo.toml",
        "crates/agent-cli-skeleton/templates/Cargo.toml.tmpl",
        Skeleton
    ),
    (
        "agent-cli.toml",
        "crates/agent-cli-skeleton/templates/agent-cli.toml",
        Seed
    ),
    (
        "gate.sh",
        "crates/agent-cli-skeleton/templates/gate.sh",
        Executable
    ),
    // This repo's own, not a template.
    ("verify.sh", "verify.sh", Executable),
    // The repository's own, for a tool written into one: `new` answers what
    // to add to them as findings ([`in_repo`]).
    (
        "factorium.toml",
        "crates/agent-cli-skeleton/templates/factorium.toml",
        Own
    ),
    (
        "slimfit.toml",
        "crates/agent-cli-skeleton/templates/slimfit.toml",
        Own
    ),
    (
        "truefit.toml",
        "crates/agent-cli-skeleton/templates/truefit.toml",
        Seed
    ),
    (
        ".github/workflows/gate.yml",
        "crates/agent-cli-skeleton/templates/gate.yml",
        Own
    ),
    // Written before `docfit init`, which registers them under `readme` and
    // `skill`: the gate is green on the tree `new` stages.
    (
        "README.md",
        "crates/agent-cli-skeleton/templates/README.md",
        Seed
    ),
    (
        "skills/{{name}}/SKILL.md",
        "crates/agent-cli-skeleton/templates/skill/SKILL.md",
        Seed
    ),
    // This repo's own, not a template: it reads the tool's name from
    // agent-cli.toml. Kept only by a tool that is released.
    (
        "packaging/release.sh",
        "packaging/release.sh",
        Only("release")
    ),
    // This repo's own, not a template: it finds, starts and stops the
    // throwaway Postgres cluster the tests and the gate run on, the one
    // agent-cli-runtime's `cluster` starts.
    ("tests/postgres.sh", "tests/postgres.sh", Cluster),
    // How many of the tests that start a cluster nextest runs at once.
    (
        ".config/nextest.toml",
        "crates/agent-cli-skeleton/templates/nextest.toml",
        Kept("postgres")
    ),
    (
        "crates/{{name}}-core/Cargo.toml",
        "crates/agent-cli-skeleton/templates/core/Cargo.toml.tmpl",
        Skeleton
    ),
    (
        "crates/{{name}}-core/src/lib.rs",
        "crates/agent-cli-skeleton/templates/core/src/lib.rs",
        Skeleton
    ),
    (
        "crates/{{name}}-service/Cargo.toml",
        "crates/agent-cli-skeleton/templates/service/Cargo.toml.tmpl",
        Skeleton
    ),
    (
        "crates/{{name}}-service/src/lib.rs",
        "crates/agent-cli-skeleton/templates/service/src/lib.rs",
        Skeleton
    ),
    (
        "crates/{{name}}/Cargo.toml",
        "crates/agent-cli-skeleton/templates/binary/Cargo.toml.tmpl",
        Skeleton
    ),
    (
        "crates/{{name}}/src/lib.rs",
        "crates/agent-cli-skeleton/templates/binary/src/lib.rs",
        Skeleton
    ),
    (
        "crates/{{name}}/src/main.rs",
        "crates/agent-cli-skeleton/templates/binary/src/main.rs",
        Skeleton
    ),
    (
        "crates/{{name}}/tests/binary.rs",
        "crates/agent-cli-skeleton/templates/binary/tests/binary.rs",
        Skeleton
    ),
];

/// The skill `new` writes, its tool named `<tool>`, as the manual shows it.
pub fn skill() -> String {
    include_str!("../templates/skill/SKILL.md")
        .replace("{{when}}", "<--when>")
        .replace("{{name}}", "<tool>")
}

/// Why `agent-cli new` refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The name is not one a tool can have: lowercase ASCII letters, digits and single `-` between them, starting with a letter, at most {const:MAX_NAME} characters, since it names the binary and its crates.
    BadName,
    /// `--with` names a capability there is not: the capabilities are `db`, `postgres`, `serve`, `jobs`, `stream`, `session`, `operators` and `support`.
    UnknownCapability,
    /// `--with` names both stores, `db` and `postgres`, or `add` adds one to a tool that has the other: a tool has one store, its migration steps written in one SQL dialect. Choose `db`, SQLite, for data on the machine the tool runs on, or `postgres` for many servers sharing one database.
    TwoStores,
    /// The target directory exists and holds something: `new` writes only into a directory that is missing or empty, so it never overwrites anything.
    NotEmpty,
    /// The target is a file, not a directory.
    NotADirectory,
    /// `add` and `upgrade` found no `agent-cli.toml` recording a `skeleton`: they rewrite only what `agent-cli new` wrote, and `agent-cli doctor` answers what a tool made by hand lacks.
    NoSkeleton,
    /// `agent-cli.toml` records a skeleton newer than this agent-cli's, {const:SKELETON}: upgrade agent-cli first.
    NewerSkeleton,
    /// Neither `agent-cli.toml`'s `name` nor the workspace's first member, `crates/<name>`, names the tool.
    NoName,
    /// `--in-repo`, and the target directory is in no git repository: `--in-repo` writes into a subdirectory of an existing one.
    NotInRepo,
    /// `--desc` is not one line free of `"` and `\`: `agent-cli.toml`, the binary's `Cargo.toml` and the formula each quote it as it is.
    BadDesc,
    /// `--when` is not one line: it is the skill's `description`, on its frontmatter's line.
    BadWhen,
}

/// One reason `new` was refused: its code, what was wrong, and the fix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub code: Refusal,
    pub message: String,
    pub fix: String,
}

/// Something the new tool lacks that this skeleton does not write yet, and
/// how to add it: for a file the tool made its own, with what a capability
/// changes in it, as a unified diff.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub finding: String,
    pub fix: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// A file to write: its path inside the tool's directory, its contents,
/// whether it is executable, and whether it is a seed, the tool's own from
/// the start, which `upgrade` never writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub contents: String,
    pub executable: bool,
    pub seed: bool,
}

/// What `new` writes, and what the tool lacks after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub files: Vec<File>,
    pub findings: Vec<Finding>,
}

/// The tool's repository, as the effect crate reads it: paths are relative
/// to its root and use `/`.
pub trait Tree {
    /// The file at `path`, if it is one and holds UTF-8.
    fn read(&self, path: &str) -> Option<String>;
    /// The names of what the directory `dir` holds, none if it is no
    /// directory.
    fn entries(&self, dir: &str) -> Vec<String>;
}

/// agent-cli's own repository, as far as this machine holds it: what an
/// older skeleton's templates were, found from the commit a tool is pinned
/// to by the skeleton each commit writes ([`skeleton_template`]).
pub trait History {
    /// The file at `path` from agent-cli's root as `commit` holds it: none
    /// when this machine lacks the commit, or the commit lacks the file.
    fn read(&self, commit: &str, path: &str) -> Option<String>;
    /// The commits that changed the file at `path`, from `commit` back
    /// along its first parents, newest first: none when this machine lacks
    /// the commit.
    fn changes(&self, commit: &str, path: &str) -> Vec<String>;
}

/// A machine that holds none of agent-cli's history: no older skeleton's
/// template is at hand.
pub struct Lacking;

impl History for Lacking {
    fn read(&self, _: &str, _: &str) -> Option<String> {
        None
    }

    fn changes(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }
}

/// The file of agent-cli's tree that holds the skeleton's [`VERSION`].
pub const VERSION_FILE: &str = "crates/agent-cli-skeleton/src/lib.rs";

/// The skeleton `text`, [`VERSION_FILE`] at a commit, writes.
fn skeleton_of(text: &str) -> Option<u32> {
    text.lines()
        .find_map(|line| line.strip_prefix("pub const VERSION: u32 = "))
        .and_then(|rest| rest.strip_suffix(';'))
        .and_then(|number| number.parse().ok())
}

/// The template at `path` as skeleton `skeleton` last wrote it, as `history`
/// holds it from `from` back: at the newest commit that changed it whose
/// skeleton is no newer than `skeleton`. A pin set by hand may name a commit
/// of a newer skeleton, whose template is not what the tool's skeleton
/// wrote. None when `history` holds no such commit.
fn skeleton_template(
    history: &impl History,
    from: &str,
    skeleton: u32,
    path: &str,
) -> Option<String> {
    history
        .changes(from, path)
        .into_iter()
        .find(|commit| {
            history
                .read(commit, VERSION_FILE)
                .and_then(|text| skeleton_of(&text))
                .is_some_and(|at| at <= skeleton)
        })
        .and_then(|commit| history.read(&commit, path))
}

/// What a tool's files are pinned to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pins {
    /// The agent-cli commit its agent-help and agent-cli-runtime are at.
    pub agent_cli: String,
    /// The Flux revision of its spec crates: the one the installed
    /// flux-toolchain was built from, which its `verify.sh` requires.
    pub flux: String,
    /// The Rust nightly the installed flux-toolchain names, which its
    /// `gate.sh` runs on, read by `./verify.sh --toolchain` when it runs,
    /// so no file holds it: read to compare a gate's own with, none when
    /// not read.
    pub toolchain: Option<String>,
    /// The commit of Homebrew's `sunfmin/tap` its CI installs the fits
    /// from, as this host has the tap: read when `new` runs, none when it
    /// was not read.
    pub tap: Option<String>,
}

impl Pins {
    /// What this binary pins a tool to: the commit it was built from, this
    /// workspace's Flux; no tap, no nightly. The effect crate pins Flux at
    /// the installed toolchain's revision where brew names one.
    pub fn current() -> Pins {
        Pins {
            agent_cli: String::from(AGENT_CLI_COMMIT),
            flux: String::from(env!("AGENT_CLI_FLUX_REV")),
            toolchain: None,
            tap: None,
        }
    }
}

/// The CI workflow's path, where its `TAP_REV` is set.
pub const WORKFLOW: &str = ".github/workflows/gate.yml";

/// What the CI workflow's `TAP_REV` says when the tap was not read.
const NO_TAP: &str = "<the sunfmin/tap commit>";

/// Where `new` puts the tool, as the effect crate found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Home {
    /// The directory becomes a repository of its own.
    Own,
    /// `--in-repo`: the directory is this path, `/`-separated, from the
    /// root of the git repository that holds it.
    InRepo(String),
    /// `--in-repo`, and the directory is in no git repository.
    NoRepo,
}

/// What a tool chose beyond its capabilities, which keeps sections and
/// files: whether it is released, and whether it lives in a subdirectory of
/// an existing repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    release: bool,
    in_repo: bool,
    /// Whether a manifest of the tool takes agent-cli-runtime's `cluster`.
    cluster: bool,
}

/// What the effect crate found where the tool is to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// Nothing is there.
    Missing,
    /// An empty directory.
    Empty,
    /// A directory holding something.
    NotEmpty,
    /// A file.
    File,
}

/// Each capability a tool may choose beyond the core, in the order
/// `agent-cli.toml` lists them: its name, as `--with` writes it, and the
/// topic of agent-cli's manual that says how to make it the tool's own.
const CAPABILITIES: [Capability; 8] = [
    ("db", "database"),
    ("postgres", "database"),
    ("serve", "serve"),
    ("jobs", "jobs"),
    ("stream", "streams"),
    ("session", "sessions"),
    ("operators", "operators"),
    ("support", "support"),
];

/// The skill's `description` skeletons before 25 wrote, `new` taking no
/// `--when`: a skill a tool keeps as its own is read against it.
const OLDER_WHEN: &str = "Use when a task needs `{{name}}`. Say here what it is for, and when an agent should reach for it.";

/// A capability's name and topic.
type Capability = (&'static str, &'static str);

/// A tool's name: the only way to make one checks it. Flux holds its length
/// within 1 and [`MAX_NAME`].
#[flux_rs::refined_by(len: int)]
#[flux_rs::invariant(1 <= len && len <= MAX_NAME)]
struct Name {
    text: String,
    #[field(usize[len])]
    len: usize,
    /// The one sentence the installers show for it, `agent-cli.toml`'s
    /// `desc`, its one home: the binary's manifest gives a copy. Of a tool
    /// made by hand, whose record holds none, that manifest's `description`;
    /// empty when neither holds one.
    desc: String,
    /// The `description` of its skill, `skills/<name>/SKILL.md`, which
    /// `new` writes from `--when`: the skill is its one home after, so
    /// what an older skeleton wrote there, [`OLDER_WHEN`], when not given.
    when: String,
}

impl Name {
    /// `name`, if a tool can have it, with its one sentence, `desc`, and,
    /// given, its skill's `description`, `when`.
    fn parse(name: &str, desc: &str, when: Option<&str>) -> Option<Name> {
        let mut previous = b'-';
        let mut length: usize = 0;
        for byte in name.bytes() {
            let fits = match byte {
                b'a'..=b'z' => true,
                b'0'..=b'9' | b'-' => length > 0 && !(byte == b'-' && previous == b'-'),
                _ => false,
            };
            if !fits {
                return None;
            }
            previous = byte;
            length = length.saturating_add(1);
        }
        match (length, previous) {
            (len @ 1..=MAX_NAME, b'a'..=b'z' | b'0'..=b'9') => Some(Name {
                text: name.to_owned(),
                len,
                desc: desc.to_owned(),
                when: when.unwrap_or(OLDER_WHEN).to_owned(),
            }),
            _ => None,
        }
    }

    /// The name as a Rust identifier: `my-tool` is `my_tool`.
    fn snake(&self) -> String {
        let mut snake = String::with_capacity(self.len);
        for c in self.text.chars() {
            snake.push(if c == '-' { '_' } else { c });
        }
        snake
    }
}

/// What `agent-cli new` is asked to name the tool and say of it: its
/// `<name>`, `--desc` and `--when`.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub name: &'a str,
    pub desc: &'a str,
    pub when: &'a str,
}

/// The tool the tests make: `demo`, said as a new tool says itself.
#[cfg(test)]
pub(crate) const DEMO: Asked = Asked {
    name: "demo",
    desc: "Keeps a demo's entries for an agent",
    when: "Use when a task keeps a demo's entries",
};

/// What `agent-cli new <name> --desc <desc> --when <when> --with <with>`,
/// `asked`, writes into `dir`, found as `target` at `home`, pinned to
/// `pins`: the files and the findings, or every fault at once. A tool in an
/// existing repository is never released.
pub fn plan(
    asked: Asked,
    with: &[String],
    release: bool,
    dir: &str,
    target: Target,
    home: &Home,
    pins: &Pins,
) -> Result<Plan, Vec<Fault>> {
    let Asked { name, desc, when } = asked;
    let mut faults = Vec::new();
    let tool = Name::parse(name, desc, Some(when));
    if tool.is_none() {
        faults.push(Fault {
            code: Refusal::BadName,
            message: format!("`{name}` is not a tool's name"),
            fix: String::from(
                "name it with lowercase letters, digits and single `-`, starting with a letter, such as `plans` or `dep-graph`",
            ),
        });
    }
    if desc
        .chars()
        .any(|c| c == '"' || c == '\\' || c.is_control())
    {
        faults.push(Fault {
            code: Refusal::BadDesc,
            message: format!("--desc `{desc}` is not one line free of `\"` and `\\`"),
            fix: String::from(
                "say what the tool does for an agent in one line, without double quotes or backslashes",
            ),
        });
    }
    if when.chars().any(char::is_control) {
        faults.push(Fault {
            code: Refusal::BadWhen,
            message: String::from("--when is not one line"),
            fix: String::from("give the skill's description as one line, `Use when …`"),
        });
    }
    let chosen = capabilities(with, &mut faults);
    match target {
        Target::Missing | Target::Empty => {}
        Target::NotEmpty => faults.push(Fault {
            code: Refusal::NotEmpty,
            message: format!("{dir} exists and is not empty"),
            fix: String::from(
                "give --dir a directory that is missing or empty, or move what is in it away",
            ),
        }),
        Target::File => faults.push(Fault {
            code: Refusal::NotADirectory,
            message: format!("{dir} is a file"),
            fix: String::from("give --dir a directory that is missing or empty"),
        }),
    }
    if *home == Home::NoRepo {
        faults.push(Fault {
            code: Refusal::NotInRepo,
            message: format!("--in-repo, and {dir} is in no git repository"),
            fix: String::from(
                "give --dir a directory inside the repository it belongs in, or leave out --in-repo to make it a repository of its own",
            ),
        });
    }
    let shape = Shape {
        release: release && *home == Home::Own,
        in_repo: *home != Home::Own,
        cluster: false,
    };
    match tool {
        Some(tool) if faults.is_empty() => {
            let files = headed(files(&tool, &chosen, shape, pins));
            let mut findings = drift::of_new(&Written(&files), pins);
            if pins.tap.is_none() && files.iter().any(|file| file.path == WORKFLOW) {
                findings.push(Finding {
                    diff: None,
                    finding: format!("{WORKFLOW} pins the fits to no tap commit: `TAP_REV` is `{NO_TAP}`"),
                    fix: format!(
                        "set `TAP_REV` in {WORKFLOW} to the `HEAD` that `brew tap-info --json sunfmin/tap` answers, after `brew tap sunfmin/tap`"
                    ),
                });
            }
            findings.extend(patterns(&chosen));
            if let Home::InRepo(at) = home {
                findings.extend(in_repo(&tool, at));
            }
            Ok(Plan { files, findings })
        }
        _ => Err(faults),
    }
}

/// The capabilities `with` names, in their order, `db` added for `jobs`,
/// `session`, `operators` or `support` without `postgres`, `serve` for
/// `session`, `operators` or `support`, and `session` and `operators` for
/// `support`; a fault for each name that is none, and one when it names
/// both stores.
fn capabilities(with: &[String], faults: &mut Vec<Fault>) -> Vec<Capability> {
    for name in with {
        if !CAPABILITIES
            .iter()
            .any(|(capability, _)| *capability == name)
        {
            faults.push(Fault {
                code: Refusal::UnknownCapability,
                message: format!("--with names `{name}`, which is no capability"),
                fix: String::from(
                    "choose from db, postgres, serve, jobs, stream, session, operators and support, comma-separated",
                ),
            });
        }
    }
    let postgres = names(with, "postgres");
    if names(with, "db") && postgres {
        faults.push(Fault {
            code: Refusal::TwoStores,
            message: String::from(
                "the tool would have both stores, `db` and `postgres`: it has one or the other",
            ),
            fix: String::from(
                "keep `db`, SQLite, for data on the machine the tool runs on, or `postgres` for many servers sharing one database, not both",
            ),
        });
    }
    let mut chosen = Vec::new();
    for capability in CAPABILITIES {
        // `jobs`, `session`, `operators` and `support` bring a store, `db`,
        // unless it has `postgres`; `session`, `operators` and `support`
        // bring `serve`; `support` brings `session` and `operators`, its
        // users and those who answer them.
        let supported = names(with, "support");
        let served = names(with, "session") || names(with, "operators") || supported;
        let stored = names(with, "jobs") || served;
        let brought = (capability.0 == "db" && stored && !postgres)
            || (capability.0 == "serve" && served)
            || (matches!(capability.0, "session" | "operators") && supported);
        if names(with, capability.0) || brought {
            chosen.push(capability);
        }
    }
    chosen
}

/// Whether `with` names `capability`.
fn names(with: &[String], capability: &str) -> bool {
    with.iter().any(|name| name == capability)
}

/// Every file of the skeleton, filled for `tool` pinned to `pins`, each as
/// its template writes it, unheaded.
fn files(tool: &Name, chosen: &[Capability], shape: Shape, pins: &Pins) -> Vec<File> {
    let on = keeps(chosen, shape);
    let mut files = Vec::new();
    for (path, template, mode) in filled(tool, chosen, shape, pins) {
        files.push(File {
            path,
            contents: sections(&template, &on),
            executable: matches!(mode, Mode::Executable | Mode::Only(_) | Mode::Cluster),
            seed: matches!(mode, Mode::Seed | Mode::Own),
        });
    }
    files
}

/// Each template of the skeleton the tool has, filled for `tool` choosing
/// `chosen`, pinned to `pins`, its sections still in it: where it goes, the
/// template, and how it is written.
fn filled(
    tool: &Name,
    chosen: &[Capability],
    shape: Shape,
    pins: &Pins,
) -> Vec<(String, String, Mode)> {
    let values = values(tool, chosen, shape, pins, VERSION);
    let mut filled = Vec::new();
    for (path, _, template, mode) in TEMPLATES {
        if has(chosen, shape, mode) {
            filled.push((fill(path, &values), fill(template, &values), mode));
        }
    }
    filled
}

/// Where the files of the skeleton a tool choosing `chosen`, of `shape`, has
/// quote its `desc`, `agent-cli.toml` the record aside: `upgrade` writes none
/// of them while the record lacks it.
fn quoting_desc(tool: &Name, chosen: &[Capability], shape: Shape, pins: &Pins) -> Vec<String> {
    let values = values(tool, chosen, shape, pins, VERSION);
    let mut quoting = Vec::new();
    for (path, _, template, mode) in TEMPLATES {
        if path != record::PATH && template.contains("{{desc}}") && has(chosen, shape, mode) {
            quoting.push(fill(path, &values));
        }
    }
    quoting
}

/// Whether a tool choosing `chosen`, of `shape`, has a file written as
/// `mode`.
fn has(chosen: &[Capability], shape: Shape, mode: Mode) -> bool {
    let on = keeps(chosen, shape);
    match mode {
        Mode::Only(name) | Mode::Kept(name) => on(name),
        Mode::Cluster => on(POSTGRES) || shape.cluster,
        Mode::Own => !shape.in_repo,
        Mode::Skeleton | Mode::Executable | Mode::Seed => true,
    }
}

/// Each placeholder of a template and its value, for `tool` choosing
/// `chosen`, of `shape`, pinned to `pins`, at skeleton `skeleton`.
fn values(
    tool: &Name,
    chosen: &[Capability],
    shape: Shape,
    pins: &Pins,
    skeleton: u32,
) -> [(&'static str, String); 12] {
    let names: Vec<&str> = chosen.iter().map(|(capability, _)| *capability).collect();
    let with = record::written(&names);
    let with = with.trim_start_matches('[').trim_end_matches(']');
    let release = if shape.release { "true" } else { "false" };
    [
        // First: what an older skeleton wrote there names the tool.
        ("{{when}}", tool.when.clone()),
        ("{{desc}}", tool.desc.clone()),
        ("{{name}}", tool.text.clone()),
        ("{{crate}}", tool.snake()),
        ("{{env}}", agent_cli_runtime_pure::env_name(&tool.text, "")),
        ("{{with}}", String::from(with)),
        ("{{release}}", String::from(release)),
        ("{{skeleton}}", skeleton.to_string()),
        ("{{truefit}}", String::from(TRUEFIT)),
        ("{{agent_cli}}", pins.agent_cli.clone()),
        ("{{flux}}", pins.flux.clone()),
        (
            "{{tap}}",
            String::from(pins.tap.as_deref().unwrap_or(NO_TAP)),
        ),
    ]
}

/// What an older skeleton, `skeleton`, wrote at `path` for `tool` choosing
/// `chosen`, of `shape`, pinned to `pins`, unheaded: its template as
/// `history` holds it from the agent-cli commit of `pins` back
/// ([`skeleton_template`]), filled and its sections kept as this skeleton
/// keeps them. None when `history` holds no such template.
fn written_at(
    tool: &Name,
    chosen: &[Capability],
    shape: Shape,
    pins: &Pins,
    skeleton: u32,
    history: &impl History,
    path: &str,
) -> Option<String> {
    let values = values(tool, chosen, shape, pins, skeleton);
    let (_, template, _, _) = TEMPLATES
        .iter()
        .find(|(at, ..)| fill(at, &values) == path)?;
    let text = skeleton_template(history, &pins.agent_cli, skeleton, template)?;
    Some(sections(&fill(&text, &values), &keeps(chosen, shape)))
}

/// Whether a tool choosing `chosen`, of `shape`, keeps the sections of a
/// name: a capability, `release` or `in_repo`.
fn keeps(chosen: &[Capability], shape: Shape) -> impl Fn(&str) -> bool + '_ {
    move |name: &str| {
        (shape.release && name == RELEASE)
            || (shape.in_repo && name == IN_REPO)
            || chosen.iter().any(|(capability, _)| *capability == name)
    }
}

/// What choosing `now` in place of `then` changes in the file at `path` of
/// `tool`, pinned to `pins`, as a unified diff from what `new` writes there
/// choosing `then`, unheaded: none when its sections are the same.
fn sections_diff(
    tool: &Name,
    then: &[Capability],
    now: &[Capability],
    shape: Shape,
    pins: &Pins,
    path: &str,
) -> Option<String> {
    let was = keeps(then, shape);
    let is = keeps(now, shape);
    let values = values(tool, then, shape, pins, VERSION);
    for (at, _, template, mode) in TEMPLATES {
        if has(then, shape, mode) && fill(at, &values) == path {
            let template = fill(template, &values);
            return diff::unified(
                path,
                &text_lines(&template, &was),
                &text_lines(&template, &is),
            );
        }
    }
    None
}

/// The capability whose tests start a throwaway Postgres cluster.
const POSTGRES: &str = "postgres";

/// The name of the section a released tool keeps.
const RELEASE: &str = "release";

/// The name of the section a tool in an existing repository keeps.
const IN_REPO: &str = "in_repo";

/// `files` as written: each headed as the skeleton's, but the seeds.
fn headed(files: Vec<File>) -> Vec<File> {
    files
        .into_iter()
        .map(|file| File {
            contents: if file.seed {
                file.contents
            } else {
                generated::headed(&file.path, &file.contents)
            },
            ..file
        })
        .collect()
}

/// The files `new` plans, read as the tree they will be.
struct Written<'a>(&'a [File]);

impl Tree for Written<'_> {
    fn read(&self, path: &str) -> Option<String> {
        self.0
            .iter()
            .find(|file| file.path == path)
            .map(|file| file.contents.clone())
    }

    fn entries(&self, dir: &str) -> Vec<String> {
        let mut entries: Vec<String> = Vec::new();
        for file in self.0 {
            let rest = match dir {
                "" => Some(file.path.as_str()),
                _ => file
                    .path
                    .strip_prefix(dir)
                    .and_then(|rest| rest.strip_prefix('/')),
            };
            if let Some((entry, _)) = rest.map(|rest| rest.split_once('/').unwrap_or((rest, "")))
                && !entries.iter().any(|seen| seen == entry)
            {
                entries.push(String::from(entry));
            }
        }
        entries
    }
}

/// `template` with each section the tool's choice drops left out, and
/// every marker line.
fn sections(template: &str, on: &impl Fn(&str) -> bool) -> String {
    text_lines(template, on)
        .into_iter()
        .filter_map(|(line, kept)| kept.then_some(line))
        .collect()
}

/// Each line of `template` that is no marker, in order, with whether the
/// tool's choice keeps it.
fn text_lines<'t>(template: &'t str, on: &impl Fn(&str) -> bool) -> Vec<(&'t str, bool)> {
    let mut lines = Vec::new();
    // How many sections are open, and how many were when the outermost
    // dropped one opened: none, while every open section is kept.
    let mut depth: usize = 0;
    let mut dropped_at: Option<usize> = None;
    for line in template.split_inclusive('\n') {
        match marker(line, on) {
            Line::Open { kept: shown } => {
                depth = depth.saturating_add(1);
                if dropped_at.is_none() && !shown {
                    dropped_at = Some(depth);
                }
            }
            Line::Close => {
                if dropped_at == Some(depth) {
                    dropped_at = None;
                }
                depth = depth.saturating_sub(1);
            }
            Line::Text => lines.push((line, dropped_at.is_none())),
        }
    }
    lines
}

/// What a line of a template is to its sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// It opens a section, `{{#names}}` (kept when one of `names` is
    /// chosen) or `{{^names}}` (when none is): whether it is kept.
    Open { kept: bool },
    /// It closes the innermost section, `{{/names}}`.
    Close,
    /// Any other line.
    Text,
}

/// What `line` is to its template's sections, `on` saying whether a name
/// (a capability, or `release`) is chosen.
fn marker(line: &str, on: &impl Fn(&str) -> bool) -> Line {
    let Some((_, inner)) = line.trim_end().rsplit_once("{{") else {
        return Line::Text;
    };
    let Some(inner) = inner.strip_suffix("}}") else {
        return Line::Text;
    };
    if let Some(names) = inner.strip_prefix('#') {
        Line::Open {
            kept: names.split('|').any(on),
        }
    } else if let Some(names) = inner.strip_prefix('^') {
        Line::Open {
            kept: !names.split('|').any(on),
        }
    } else if inner.starts_with('/') {
        Line::Close
    } else {
        Line::Text
    }
}

/// `template` with each placeholder replaced by its value.
fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut filled = String::from(template);
    for (placeholder, value) in values {
        filled = filled.replace(placeholder, value);
    }
    filled
}

/// The role a new tool's agents get, as rolesmith's source names it.
pub const ROLE: &str = "felix/rust-cli-coder";

/// What a tool written at `at` in an existing repository needs at that
/// repository's root, which `new` never writes: the line its gate runs, the
/// fits whose configuration lives only there (slimfit's and docfit's), what
/// factorium regenerates and finds as debt, and the role. Each is a finding
/// whose fix says what to add.
fn in_repo(tool: &Name, at: &str) -> Vec<Finding> {
    let name = tool.text.as_str();
    let finding = |finding: String, fix: String| Finding {
        diff: None,
        finding,
        fix,
    };
    vec![
        finding(
            format!("the repository's gate does not run {at}/gate.sh"),
            format!(
                "add the line `{at}/gate.sh` to gate.sh at the repository's root, which runs `docfit check` and `slimfit check` once for the whole repository: {at}/gate.sh leaves them to it"
            ),
        ),
        finding(
            format!("slimfit.toml, the repository root's, has no suite for {at}"),
            format!(
                "add a `[[suite]]` with `name = \"{name}\"`, `preset = \"rust\"` and `root = \"{at}\"` to slimfit.toml at the repository's root, then run `slimfit ratchet` there; with no slimfit.toml there yet, run `slimfit init` there, which writes one"
            ),
        ),
        finding(
            format!(
                "docfit.toml, the repository root's, registers neither {at}/README.md nor {at}/skills/{name}/SKILL.md"
            ),
            String::from(
                "run `docfit init` at the repository's root, with these files staged: it registers them under `readme` and `skill`",
            ),
        ),
        finding(
            String::from(
                "factorium.toml, the repository root's, may not regenerate the fits' baselines",
            ),
            String::from(
                "add `.slimfit/baseline.json` and `.docfit/baseline.json` to `regenerated` under `[gate]` in factorium.toml at the repository's root, where it lacks them",
            ),
        ),
        finding(
            format!("factorium.toml, the repository root's, finds no debt of {at}"),
            format!(
                "add `(cd {at} && truefit next --all) && agent-cli next --all {at}` to `tasks` under `[idle]` in factorium.toml at the repository's root, beside the root's `slimfit next --all && docfit next --all`"
            ),
        ),
        finding(
            format!(
                "rolesmith.toml, the repository root's, may not record the role of {at}'s agents"
            ),
            format!(
                "run `rolesmith use {ROLE} --into claude-code` at the repository's root, which records it in rolesmith.toml"
            ),
        ),
    ]
}

/// Each chosen capability's pattern, which is not the tool's own.
fn patterns(chosen: &[Capability]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (capability, topic) in chosen {
        findings.push(Finding {
            diff: None,
            finding: format!(
                "`{capability}` is wired to agent-cli-runtime around a pattern, not the tool's own code"
            ),
            fix: format!("replace the pattern with the tool's own as `agent-cli help {topic}` says"),
        });
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::{
        CAPABILITIES, Capability, IN_REPO, Name, Pins, RELEASE, Shape, TEMPLATES, capabilities,
        files, sections, sections_diff,
    };

    /// The file a commit's skeleton is read from holds this one's, as it
    /// is read: a move of `VERSION` breaks reading every older skeleton.
    #[test]
    fn the_version_file_names_this_skeleton() {
        assert_eq!(super::VERSION_FILE, "crates/agent-cli-skeleton/src/lib.rs");
        assert_eq!(
            super::skeleton_of(include_str!("lib.rs")),
            Some(super::VERSION)
        );
    }

    /// A section is kept when one of its names is chosen, and its inverse
    /// when none is: no other capability chosen keeps it.
    #[test]
    fn a_section_is_kept_by_its_own_capability_alone() {
        let template = "a\n{{#serve|jobs}}\nserve\n{{/serve|jobs}}\n{{^db}}\nno db\n{{/db}}\n{{^stream}}\nno stream\n{{/stream}}\nz\n";
        assert_eq!(
            sections(template, &|name| name == CAPABILITIES[0].0),
            "a\nno stream\nz\n"
        );
        assert_eq!(
            sections(template, &|name| name == CAPABILITIES[2].0),
            "a\nserve\nno db\nno stream\nz\n"
        );
    }

    /// A section opened by a line ending in `{{#names}}` or `{{^names}}` is
    /// closed by one ending in `{{/names}}`, the same names, each a
    /// capability, `release` or `in_repo`: a section left open or misnamed
    /// would drop code no test of one sample shows.
    #[test]
    fn every_section_names_capabilities_and_closes() {
        for (path, _, template, _) in TEMPLATES {
            let mut open = Vec::new();
            for (number, line) in template.lines().enumerate() {
                let at = format!("{path}:{}", number + 1);
                let Some((_, marker)) = line.trim_end().rsplit_once("{{") else {
                    continue;
                };
                let Some(marker) = marker.strip_suffix("}}") else {
                    continue;
                };
                if let Some(names) = marker.strip_prefix('#').or(marker.strip_prefix('^')) {
                    for name in names.split('|') {
                        let known = name == RELEASE
                            || name == IN_REPO
                            || CAPABILITIES
                                .iter()
                                .any(|(capability, _)| *capability == name);
                        assert!(known, "{at}: `{name}` is no capability");
                    }
                    open.push(names);
                } else if let Some(names) = marker.strip_prefix('/') {
                    assert_eq!(open.pop(), Some(names), "{at}: closes what is not open");
                }
            }
            assert!(open.is_empty(), "{path}: {open:?} never closed");
        }
    }

    /// `session` and `operators`, each alone, bring `serve` and a store:
    /// `db`, unless the tool has `postgres`, its one store.
    #[test]
    fn session_and_operators_bring_serve_and_a_store() {
        let chosen = |with: &[&str]| {
            let with: Vec<String> = with.iter().map(|name| name.to_string()).collect();
            let mut faults = Vec::new();
            let chosen: Vec<&str> = capabilities(&with, &mut faults)
                .iter()
                .map(|(name, _)| *name)
                .collect();
            assert!(faults.is_empty(), "{with:?}");
            chosen
        };
        assert_eq!(chosen(&["operators"]), ["db", "serve", "operators"]);
        assert_eq!(chosen(&["session"]), ["db", "serve", "session"]);
        assert_eq!(
            chosen(&["postgres", "operators"]),
            ["postgres", "serve", "operators"]
        );
        assert_eq!(
            chosen(&["support"]),
            ["db", "serve", "session", "operators", "support"]
        );
        assert_eq!(
            chosen(&["postgres", "support"]),
            ["postgres", "serve", "session", "operators", "support"]
        );
    }

    /// What `with` and `more` choose, as `new` and `add` read them: none
    /// when they are refused.
    fn choice(with: &[Capability], more: Option<Capability>) -> Option<Vec<Capability>> {
        let names = with.iter().chain(&more);
        let names: Vec<String> = names.map(|(name, _)| name.to_string()).collect();
        let mut faults = Vec::new();
        let chosen = capabilities(&names, &mut faults);
        faults.is_empty().then_some(chosen)
    }

    /// Every choice of capabilities a tool can have, each once: those that
    /// bring no capability they lack.
    fn choices() -> Vec<Vec<Capability>> {
        let subsets = (0..1usize << CAPABILITIES.len()).map(|set| {
            let bits = CAPABILITIES.iter().enumerate();
            bits.filter(|(index, _)| set & (1 << index) != 0)
                .map(|(_, capability)| *capability)
                .collect()
        });
        subsets
            .filter(|set: &Vec<_>| choice(set, None).as_ref() == Some(set))
            .collect()
    }

    /// Only `help openapi` and a store's changes read a JSON Schema, the
    /// changes for the personal marks they mask by: a tool with neither
    /// serve nor a store has no schemars in any crate, so it builds none for
    /// nothing; one with either derives it on its types.
    #[test]
    fn only_a_tool_with_serve_or_a_store_has_schemars() {
        let tool = Name::parse("demo", "", None).unwrap();
        let pins = Pins::current();
        for chosen in choices() {
            let schema = chosen
                .iter()
                .any(|(name, _)| matches!(*name, "serve" | "db" | "postgres"));
            let shape = Shape {
                release: false,
                in_repo: false,
                cluster: false,
            };
            let files = files(&tool, &chosen, shape, &pins);
            for file in files
                .iter()
                .filter(|f| f.path.ends_with(".toml") || f.path.ends_with(".rs"))
            {
                if !schema {
                    assert!(
                        !file.contents.contains("schemars"),
                        "{} with {chosen:?}",
                        file.path
                    );
                }
            }
            let core = files
                .iter()
                .find(|f| f.path == "crates/demo-core/src/lib.rs")
                .unwrap();
            assert_eq!(
                core.contents.contains("derive(schemars::JsonSchema)"),
                schema,
                "{chosen:?}"
            );
        }
    }

    /// Each line `diff` keeps and adds, each hunk's context and removed
    /// lines checked against `text` where its header says they are: `diff`
    /// applied to `text`, as `patch` would.
    fn apply(text: &str, diff: &str) -> String {
        let old: Vec<&str> = text.split_inclusive('\n').collect();
        let mut new = String::new();
        // The next line of `old` not yet copied, from 0.
        let mut next = 0;
        let mut lines = diff.split_inclusive('\n').skip(2).peekable();
        while let Some(header) = lines.next() {
            let start: usize = header
                .trim_start_matches("@@ -")
                .split([',', ' '])
                .next()
                .unwrap()
                .parse()
                .unwrap();
            // An old side of no line starts after its line `start`.
            let at = if header.contains(&format!("-{start},0 ")) {
                start
            } else {
                start - 1
            };
            new.extend(old[next..at].iter().copied());
            next = at;
            while let Some(line) = lines.next_if(|line| !line.starts_with("@@")) {
                let (sign, line) = line.split_at(1);
                if sign != "+" {
                    assert_eq!(old[next], line, "{header}");
                    next += 1;
                }
                if sign != "-" {
                    new.push_str(line);
                }
            }
        }
        new.extend(old[next..].iter().copied());
        new
    }

    /// For every choice a tool can have and each capability more, with those
    /// it brings, the diff of each file but the seeds (which `add` never
    /// diffs) applied to what `new` writes with the choice is what it writes
    /// with the one more too, and there is a diff only where they differ:
    /// none for verify.sh, which has no section, and none for gate.sh when
    /// serve is chosen already and db is added. A file only the one more
    /// keeps `add` writes whole; a choice of both stores is none.
    #[test]
    fn a_capability_s_diff_applied_is_what_new_writes_with_it() {
        let tool = Name::parse("demo", "", None).unwrap();
        let pins = Pins::current();
        let choices = choices();
        for (release, in_repo) in [(true, false), (false, false), (false, true)] {
            let shape = Shape {
                release,
                in_repo,
                cluster: false,
            };
            // What `new` writes with each choice, written once.
            let written: Vec<_> = choices
                .iter()
                .map(|chosen| files(&tool, chosen, shape, &pins))
                .collect();
            for (then, before) in choices.iter().zip(&written) {
                for capability in CAPABILITIES.iter().filter(|c| !then.contains(c)) {
                    let Some(now) = choice(then, Some(*capability)) else {
                        continue;
                    };
                    let after = choices.iter().position(|chosen| *chosen == now).unwrap();
                    for old in before.iter().filter(|old| !old.seed) {
                        let new = written[after]
                            .iter()
                            .find(|new| new.path == old.path)
                            .unwrap();
                        let diff = sections_diff(&tool, then, &now, shape, &pins, &old.path);
                        let at = format!("{} {then:?} to {now:?}", old.path);
                        match diff {
                            Some(diff) => {
                                assert_eq!(apply(&old.contents, &diff), new.contents, "{at}")
                            }
                            None => assert_eq!(old.contents, new.contents, "{at}"),
                        }
                    }
                }
            }
        }
        let released = Shape {
            release: true,
            in_repo: false,
            cluster: false,
        };
        let serve = [CAPABILITIES[2]];
        let db_serve = [CAPABILITIES[0], CAPABILITIES[2]];
        for path in ["gate.sh", "verify.sh"] {
            assert_eq!(
                sections_diff(&tool, &serve, &db_serve, released, &pins, path),
                None,
                "{path}"
            );
        }
        assert!(
            sections_diff(
                &tool,
                &serve,
                &db_serve,
                released,
                &pins,
                "crates/demo-core/Cargo.toml"
            )
            .is_some()
        );
    }
}
