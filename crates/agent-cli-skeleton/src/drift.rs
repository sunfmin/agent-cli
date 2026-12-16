//! `agent-cli doctor` and `next`: where a tool's repository departs from
//! the current rules without declaring it, each drift with its fix, and the
//! same drift as the tasks factorium's idle work files. A tool made by
//! `agent-cli new` is read from its `agent-cli.toml`; one made by hand, from
//! its repository alone.

use serde::{Deserialize, Serialize};

use crate::{
    Finding, History, Lacking, Pins, TRUEFIT, Tree, VERSION,
    align::{self, Kind, Surveyed},
    crates::{self, Crate, dependencies, entries},
    generated,
    lexed::{self, Source, identifiers, in_word},
    record::{self, Record, Release},
};

mod changes;
mod model;
mod xwin;

/// Each rule `agent-cli doctor` checks, by the code its findings carry and a
/// `[[departure]]` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, agent_help::Help)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    /// The repository has no `agent-cli.toml`, the record of the tool's name, capabilities, release and departures.
    Record,
    /// A file of the skeleton is missing, or still as an older skeleton or pin wrote it, or is a root `Cargo.toml` that gives other workspace dependencies than the members take: `agent-cli upgrade` rewrites it.
    Skeleton,
    /// A file headed as the skeleton's was edited under its header, its rest what this skeleton writes neither at this agent-cli's pins nor at the tool's, so `agent-cli upgrade` neither rewrites it nor counts it the tool's own.
    Edited,
    /// A manifest the tool owns pins agent-help or agent-cli-runtime to a commit other than this agent-cli's, or a flux-rs.git dependency at a revision other than the one the installed flux-toolchain was built from, which `verify.sh` requires and `agent-cli new` pins: `agent-cli upgrade` rewrites neither, its fix the `rev = "…"` to write.
    Pin,
    /// A manifest of the skeleton's takes a dependency from the workspace (`<dep>.workspace = true`) that the root `Cargo.toml`, the tool's own, lacks in `[workspace.dependencies]`, so the tree does not build.
    WorkspaceDependency,
    /// A manifest of the skeleton's, as this skeleton writes it, takes no dependency that a source of the tool's own in its crate (`src/`, `tests/`) still uses (`<dep>::`, `use <dep>`), so the crate does not build: an older skeleton took it there.
    DroppedDependency,
    /// There is no `gate.sh`, the one definition of "may land".
    Gate,
    /// `gate.sh` sets `RUSTUP_TOOLCHAIN` to a nightly written in by hand, not the one the installed flux-toolchain names, which `./verify.sh --toolchain` prints: two nightlies in one gate, the hand's never moving.
    Nightly,
    /// No crate enables Flux (`[package.metadata.flux]`), or there is no `verify.sh` to run it.
    Flux,
    /// A pure crate (`[package.metadata.flux]`) refines none of the tool's own decisions: every `#[flux_rs::sig]`, `spec`, `refined_by` and `invariant` in it is the skeleton's, so Flux proves no bound, count, transition or refusal of the tool's.
    Refinement,
    /// The workspace departs from its crates, pure ones, one effect library crate (a `src/lib.rs` with no `src/main.rs`, not `[package.metadata.flux]`) holding `handle`, and one binary crate whose `src/main.rs` only calls into a library: a binary crate with no effect library crate apart from it, so it holds the effect code (of several binary crates, the one whose name prefixes every pure crate's, `x` of `x-core`, the one whose name the tool takes; when none or several do, all of them, none named alone); more than one effect library crate; or a `src/main.rs` that declares a module or a function beside `main`. Read from the manifests and `src/`, without a build.
    Crates,
    /// The command is not data through one function: no pure crate (`[package.metadata.flux]`) defines a `Request` (`struct` or `enum`) with serde derives, or no `fn handle(` outside the pure crates takes it; with `serve` in `agent-cli.toml`, a `Request` wraps an untyped JSON map or value (`struct Request(Map<…>)`), or a source builds a command line from a request for clap to parse again (`try_get_matches_from` fed from one); with `operators`, an `impl Operated for` names a type other than a pure crate's `Request`, or there is none. Read from the sources, without a build; a tool with no binary crate is left to the other rules.
    Handle,
    /// `gate.sh` does not run one of the fits, slimfit, truefit and docfit, on a line that is no comment; in a subdirectory of an existing repository (`in_repo = true` in `agent-cli.toml`), truefit, since slimfit and docfit run from the repository's root. Or it runs truefit but no `truefit check`, truefit's one step in a gate in place of `truefit contract` and `truefit promise`; or its guard before `truefit check` (`printf '%s\n' <floor> "$truefit_has"`) lets pass a truefit older than the one this agent-cli asks for. A `gate.sh` still the skeleton's is left to `upgrade`, which rewrites it.
    Fit,
    /// `truefit.toml` declares a `[[model]]`, and the stage `agent-cli help gate` names for it runs no `truefit model`: the script `factorium.toml`'s `[gate] slow` names, or `gate.sh` where there is no `[gate] slow`; or `factorium.toml`'s `[gate] regenerated` lists no `.truefit/models/*.json`, the record each run rewrites. With no `factorium.toml`, `gate.sh` is the stage and no `regenerated` is asked for.
    Model,
    /// No manifest depends on agent-help: the help is not the manual.
    Help,
    /// There is no `README.md`.
    Readme,
    /// There is no `skills/<name>/SKILL.md`.
    Skill,
    /// The tool is released, and there is no `packaging/release.sh`; or the `packaging/release.sh` it owns (not headed as the skeleton's) has no `case` arm for a mode `agent-cli help release` names, `build`, `check`, and `serves` with `serve` in `agent-cli.toml`, or runs `cargo xwin` on a line that is no comment outside a function that sets `XWIN_CACHE_DIR`, a cache of the tree's own as the skeleton's `xwin()` gives it, a run spelled so or composed (`cargo $b` with `b="xwin build"` in the script, `cargo $(f …)` with a function `f` that echoes `xwin build`; `cargo "$@"` and a variable set from another are not read); or, with a `skills/<name>/SKILL.md`, it names no `# agent-when:` or no `Use when`, read as a script that neither writes the formula's agent lines nor checks the skill's description; or the `gate.sh` it owns runs no `packaging/release.sh check`. With `release = "macos"` in `agent-cli.toml`, macOS released alone, neither is asked for `check`.
    Release,
    /// A source of the tool answers `changed` (a field `changed: bool`, but one of a row, a struct the sources hold only as the element of another answer's `Vec`; a key `"changed":` but one whose value is a number literal, a `.len()`, a `.count()`, a local the source binds by `let` to no bool, or a field, `w.new.changed`, that structs of the tool's sources, of any crate, declare and none as a `bool`), and no source builds an `undo` or an `irreversible`, or no command takes `--dry-run`, which every write answers and takes.
    State,
    /// A tool with a store mounts no `changes` command (no `ChangesCommand`, no `Changes::answer`, no variant `Changes` of a clap `Subcommand` enum), or a function of it, its tests aside, commits a transaction (`.commit()?` or `.commit().map_err(`) and appends no change (`.append(`, `changes::Log`): its write changes the store and leaves a gap in every caller's `changes`. A tool has a store when `agent-cli.toml` records `db` or `postgres`, or a source of it, comments and strings aside, opens the runtime's store (names `db::Store` or `pg::Store`) or mounts `changes`. A driver alone (`rusqlite`, `postgres` in a manifest) makes none: a tool may be a client of another tool's store (a deployer, a migrator, a backup), whose `changes` that tool mounts. Nor does an event log of the tool's own, kept on a driver and not through the runtime's store: its log is its history, and `changes` is the runtime store's; such a tool is not asked to mount it. A schema migration is no write: a function that sets the store's version (`PRAGMA user_version` on SQLite, the `store_version` row on Postgres), as the runtime's own migration does, needs no append. Nor is a wipe: a function that takes `Store::wiped_tables()` and deletes rows (`DELETE FROM`) empties `changes` with the tool's tables, and an append would write the user's data back into it.
    Changes,
    /// A source of the tool parses JSON from stdin other than through `agent_cli_runtime::input`, the one reader of another command's answer, so its kind, version and fields go unchecked.
    Compose,
    /// A source of the tool runs a program that carries bytes to another machine, a remote shell or copy (ssh, scp, sftp, rsync): another machine is its caller's to reach, through a pipe or the tool's own `serve`.
    RemoteShell,
    /// A `[[departure]]` names no rule of this table, or its `adr` is no file of the repository: it declares nothing.
    Departure,
    /// A `[[taken]]` names no file of the repository, or no `skeleton`, or one newer than this agent-cli writes: it records nothing.
    Taken,
    /// A file of the tool's own (unheaded, a seed among them), of a tool at an older skeleton, lacks what this skeleton changes there against the one the tool records, as `agent-cli upgrade --dry-run` answers it with its `diff`: read from the template of the older skeleton at the commit the tool's `Cargo.toml` pins agent-help to, where this machine holds it. It is none once the file holds that change, each hunk with its context, or `agent-cli.toml` records it taken (`[[taken]]` with the file and this skeleton): in the file's own words, or applied by hand beside context of the file's own, which leaves this finding until it is recorded. Where the older template is not at hand, so `upgrade` says only that the skeleton may change the file, it is none: no diff says what it lacks.
    Untaken,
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
const RULES: [Rule; 25] = [
    Rule::Record,
    Rule::Skeleton,
    Rule::Edited,
    Rule::Pin,
    Rule::WorkspaceDependency,
    Rule::DroppedDependency,
    Rule::Gate,
    Rule::Nightly,
    Rule::Flux,
    Rule::Refinement,
    Rule::Crates,
    Rule::Handle,
    Rule::Fit,
    Rule::Model,
    Rule::Help,
    Rule::Readme,
    Rule::Skill,
    Rule::Release,
    Rule::State,
    Rule::Changes,
    Rule::Compose,
    Rule::RemoteShell,
    Rule::Departure,
    Rule::Taken,
    Rule::Untaken,
];

/// The fits every gate runs.
pub const FITS: [&str; 3] = ["slimfit", "truefit", "docfit"];

/// The fits whose configuration and baseline live only at a repository's
/// root: a tool in a subdirectory of an existing repository leaves them to
/// the root's gate.
pub const AT_ROOT: [&str; 2] = ["slimfit", "docfit"];

/// One drift: the rule, what departs from it, the fix, and the files the fix
/// changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
/// a valid `[[departure]]` declares: its skeleton compared with what `new`
/// writes pinned to `pins`.
pub fn doctor(tree: &impl Tree, pins: &Pins, history: &impl History) -> Vec<Drift> {
    let text = tree.read(record::PATH);
    let record = text.as_deref().map(record::parse).unwrap_or_default();
    let crates = crates::read(tree);
    let (name, ambiguous) = match record.name.clone() {
        Some(name) => (Some(name), None),
        None => match crates::tool_name(&crates) {
            Ok(name) => (name, None),
            Err(candidates) => (None, Some(candidates)),
        },
    };
    let name = name.unwrap_or_else(|| String::from("<name>"));
    let mut drifts = Vec::new();
    if text.is_none() {
        let one_of = ambiguous
            .map(|candidates| format!(", one of `{}`", candidates.join("`, `")))
            .unwrap_or_default();
        drifts.push(Drift::new(
            Rule::Record,
            String::from("no agent-cli.toml records the tool's choices and departures"),
            format!(
                "write agent-cli.toml: `name = \"{name}\"`{one_of}, `with = [<capabilities>]`, `release = true`, `\"macos\"` or `false`, and a `[[departure]]` with `rule` and `adr` for each rule the tool keeps otherwise, as `agent-cli help alignment` says"
            ),
            &[record::PATH],
        ));
    }
    let departed = departures(tree, &record, &mut drifts);
    drifts.extend(taken(tree, &record));
    let generated = skeleton(tree, &record, pins, history, &mut drifts);
    if record.skeleton.is_some() {
        drifts.extend(untaken(tree, pins, history));
    }
    drifts.extend(self::pins(&crates, &generated, pins));
    let gate = tree.read("gate.sh");
    if gate.is_none() {
        drifts.push(Drift::new(
            Rule::Gate,
            String::from("there is no gate.sh"),
            String::from("write gate.sh as `agent-cli help gate` says"),
            &["gate.sh"],
        ));
    }
    if !generated.iter().any(|path| path == "gate.sh") {
        drifts.extend(gate.as_deref().and_then(|gate| nightly(gate, pins)));
    }
    if !crates.iter().any(Crate::pure) || tree.read("verify.sh").is_none() {
        drifts.push(Drift::new(
            Rule::Flux,
            String::from("no pure crate is checked by Flux through verify.sh"),
            String::from(
                "enable Flux on each pure crate and run it from gate.sh with verify.sh, as `agent-cli help flux` says",
            ),
            &["verify.sh"],
        ));
    }
    drifts.extend(unrefined(tree, &crates));
    drifts.extend(split(&crates, &name));
    let skeleton_s = generated.iter().any(|path| path == "gate.sh");
    drifts.extend(
        gate.as_deref()
            .into_iter()
            .flat_map(|gate| unfit(&model::code(gate), record.in_repo, skeleton_s)),
    );
    drifts.extend(model::drifts(tree));
    if !crates
        .iter()
        .any(|krate| krate.manifest.contains("agent-help"))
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
    if record.release != Release::Never {
        drifts.extend(released(
            tree,
            &record,
            gate.as_deref(),
            &generated,
            skilled,
        ));
    }
    let code = lexed::sources(tree);
    drifts.extend(unhandled(&record, &crates, &code));
    drifts.extend(state(&code));
    drifts.extend(changes::drifts(&record, &code, &name));
    drifts.extend(raw_stdin(&code));
    drifts.extend(remotes(&code));
    drifts.retain(|drift| !departed.contains(&drift.rule));
    drifts.sort_by_key(|drift| RULES.iter().position(|rule| *rule == drift.rule));
    drifts
}

/// The drift `fit` of a gate whose lines, comments dropped, are `code`:
/// each fit no line runs, those at the root aside `in_repo`; and, but in a
/// gate that is still the skeleton's (`skeleton_s`), which `upgrade`
/// rewrites, a truefit run by no `truefit check`, or behind a guard whose
/// floor is older than [`TRUEFIT`].
fn unfit(code: &[&str], in_repo: bool, skeleton_s: bool) -> Vec<Drift> {
    let runs = |command: &str| code.iter().any(|line| line.contains(command));
    let mut drifts = Vec::new();
    for fit in FITS
        .into_iter()
        .filter(|fit| !(in_repo && AT_ROOT.contains(fit)))
    {
        if !runs(fit) {
            drifts.push(Drift::new(
                Rule::Fit,
                format!("gate.sh does not run {fit}"),
                format!("add {fit} to gate.sh with its own init, as `{fit} --help` says"),
                &["gate.sh"],
            ));
        } else if fit == "truefit" && !skeleton_s && !runs("truefit check") {
            drifts.push(Drift::new(
                Rule::Fit,
                String::from("gate.sh runs truefit, but not `truefit check`, its one step in a gate"),
                format!(
                    "replace gate.sh's `truefit contract` and any `truefit promise` with `truefit check`, after a check that `truefit --version` is {TRUEFIT} or newer, whose lines `agent-cli help gate` gives to paste; then do each of its `failing` by its `fix`, as `truefit check --help` says",
                ),
                &["gate.sh"],
            ));
        } else if fit == "truefit"
            && !skeleton_s
            && let Some(floor) = code.iter().find_map(|line| guarded(line))
            && version(floor) < version(TRUEFIT)
        {
            drifts.push(Drift::new(
                Rule::Fit,
                format!(
                    "gate.sh's guard before `truefit check` lets truefit {floor} pass, older than {TRUEFIT}, the oldest whose `truefit check` this agent-cli asks for"
                ),
                format!(
                    "replace the guard's lines in gate.sh with those `agent-cli help gate` gives, whose floor {TRUEFIT} it fills"
                ),
                &["gate.sh"],
            ));
        }
    }
    drifts
}

/// The floor of the truefit guard on `line`, the version its `printf` sets
/// beside the installed one: `printf '%s\n' 0.1.44 "$truefit_has"`.
fn guarded(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("printf '%s\\n' ")?;
    let (floor, _) = rest.split_once(" \"$truefit_has\"")?;
    Some(floor.trim())
}

/// `major.minor.patch` as numbers, so 0.1.9 is older than 0.1.44; a part
/// that is no number counts as 0.
fn version(text: &str) -> [u32; 3] {
    let mut parts = text.split('.').map(|part| part.parse().unwrap_or(0));
    [(); 3].map(|()| parts.next().unwrap_or(0))
}

/// The script a released tool builds, checks and cuts with.
const RELEASE: &str = "packaging/release.sh";

/// The drift of a released tool's release: no `packaging/release.sh`; or,
/// for each of it and `gate` the tool owns, not in `generated`, a mode the
/// script answers no `case` arm for, a run of `cargo xwin` with no cache of
/// the tree's own, and a gate that runs no `check`; for a tool with a
/// skill, a script of its own that does not mark the formula an agent
/// tool. A tool released for macOS alone has no platform to `check`, and
/// is asked for none.
fn released<T: Tree>(
    tree: &T,
    record: &Record,
    gate: Option<&str>,
    generated: &[String],
    skilled: bool,
) -> Vec<Drift> {
    let Some(script) = tree.read(RELEASE) else {
        return vec![Drift::new(
            Rule::Release,
            String::from("the release (packaging/release.sh, the CI workflow) is not written yet"),
            String::from(
                "write it as `agent-cli help release` says, or record `release = false` in agent-cli.toml",
            ),
            &[RELEASE],
        )];
    };
    let owned = |path: &str| !generated.iter().any(|generated| generated == path);
    let serve = record.with.iter().any(|with| with == "serve");
    let check = record.release != Release::Macos;
    let mut drifts = Vec::new();
    if owned(RELEASE) {
        drifts.extend(unanswered(&script, check, serve));
        drifts.extend(xwin::unsheltered(&script));
        if skilled {
            drifts.extend(unmarked(&script));
        }
    }
    if let Some(gate) = gate
        && check
        && owned("gate.sh")
    {
        drifts.extend(unchecked(gate));
    }
    drifts
}

/// The modes `agent-cli help release` names that `script` has no `case` arm
/// for (`check)`, `build | x)`): `build`, `check` where `check` is asked, and
/// `serves` for a tool with `serve`, as one drift naming each.
fn unanswered(script: &str, check: bool, serve: bool) -> Option<Drift> {
    let mut named = Vec::new();
    for (mode, asked) in [("build", true), ("check", check), ("serves", serve)] {
        if asked && !script.lines().any(|line| arm(line, mode)) {
            named.push(format!("`{mode}`"));
        }
    }
    if named.is_empty() {
        return None;
    }
    let named = named.join(", ");
    Some(Drift::new(
        Rule::Release,
        format!("{RELEASE} answers no mode {named}"),
        String::from(
            "add each mode as `agent-cli help release` says, or adopt the skeleton's: agent-cli's own packaging/release.sh, which reads the tool's name from agent-cli.toml",
        ),
        &[RELEASE],
    ))
}

/// The drift of a `script` of the tool's own that names neither the line
/// `# agent-when:` it writes into the formula nor the `Use when` its skill's
/// description is checked for, as `agent-cli help release` asks of a tool
/// with a skill: a text match, since the script is the tool's own shell,
/// naming each it lacks.
fn unmarked(script: &str) -> Option<Drift> {
    let mut named = Vec::new();
    for text in ["# agent-when:", "Use when"] {
        if !script.contains(text) {
            named.push(format!("`{text}`"));
        }
    }
    if named.is_empty() {
        return None;
    }
    Some(Drift::new(
        Rule::Release,
        format!(
            "{RELEASE} names no {}: it neither marks the formula an agent tool nor checks the skill's description",
            named.join(" or ")
        ),
        String::from(
            "write the desc and `Use when` checks and the formula's `# audience: agent` and `# agent-when:` lines into it, as `agent-cli help release`'s paragraph on a tool made before these checks says, or adopt the skeleton's",
        ),
        &[RELEASE],
    ))
}

/// Whether `line` opens a shell `case` arm one of whose patterns is `mode`.
fn arm(line: &str, mode: &str) -> bool {
    let line = line.trim_start();
    if line.starts_with('#') {
        return false;
    }
    let Some((patterns, _)) = line.split_once(')') else {
        return false;
    };
    patterns
        .trim_start_matches('(')
        .split('|')
        .any(|pattern| pattern.trim().trim_matches(['"', '\'']) == mode)
}

/// The drift of a `gate` that runs no `packaging/release.sh check` on a line
/// of its own, not a comment: `check` the whole word, so `check-tag` is
/// another mode.
fn unchecked(gate: &str) -> Option<Drift> {
    const CHECK: &str = "release.sh check";
    let runs = gate.lines().any(|line| {
        let line = line.trim_start();
        !line.starts_with('#')
            && line.match_indices(CHECK).any(|(at, _)| {
                line.get(at..)
                    .and_then(|from| from.strip_prefix(CHECK))
                    .is_some_and(|rest| {
                        rest.chars().next().is_none_or(|next| {
                            next.is_whitespace() || [';', '&', '|', '>', '<'].contains(&next)
                        })
                    })
            })
    });
    (!runs).then(|| {
        Drift::new(
            Rule::Release,
            format!("gate.sh runs no `{RELEASE} check`"),
            format!(
                "run `{RELEASE} check` in gate.sh after clippy, as `agent-cli help release` and `agent-cli help gate` say"
            ),
            &["gate.sh"],
        )
    })
}

/// What `RUSTUP_TOOLCHAIN` is set to where the gate runs on the toolchain's
/// nightly.
const NIGHTLY: &str = "$(./verify.sh --toolchain)";

/// The drift of a `gate` of the tool's own that sets its nightly by hand,
/// naming the one `pins` read from the installed flux-toolchain.
fn nightly(gate: &str, pins: &Pins) -> Option<Drift> {
    let own = gate
        .lines()
        .find_map(|line| line.strip_prefix("RUSTUP_TOOLCHAIN="))
        .filter(|own| *own != NIGHTLY)?;
    let toolchain = pins
        .toolchain
        .as_deref()
        .unwrap_or("none agent-cli could read");
    Some(Drift::new(
        Rule::Nightly,
        format!(
            "gate.sh runs on {own}, written in by hand, and the installed flux-toolchain names {toolchain}"
        ),
        format!(
            "set `RUSTUP_TOOLCHAIN={NIGHTLY}` in gate.sh, with the skeleton's verify.sh (`agent-cli help flux`, \"When the toolchain moves\"), so the gate runs on the nightly the toolchain names"
        ),
        &["gate.sh"],
    ))
}

/// The attributes that state what Flux proves, not one that exempts a
/// function from it: a line of a pure crate opens a refinement with
/// `#[flux_rs::<one>(`, or, in a file that imports Flux's (`use flux_rs::…`),
/// with `#[<one>(`.
const REFINEMENTS: [&str; 4] = ["sig", "spec", "refined_by", "invariant"];

/// The skeleton's pure crate, as its template writes it: its refinements and
/// public functions are no tool's own.
fn skeleton_core() -> &'static str {
    crate::TEMPLATES
        .iter()
        .find(|(path, ..)| path.ends_with("-core/src/lib.rs"))
        .map_or("", |(_, _, template, _)| template)
}

/// Each refinement of `text`, its line trimmed and written with the path
/// `flux_rs::`, so the same refinement imported is the same line.
fn refinements(text: &str) -> Vec<String> {
    let imported = text
        .lines()
        .any(|line| line.trim_start().starts_with("use flux_rs::"));
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let rest = line.strip_prefix("#[")?;
            let bare = match rest.strip_prefix("flux_rs::") {
                Some(bare) => bare,
                None if imported => rest,
                None => return None,
            };
            REFINEMENTS
                .iter()
                .any(|name| {
                    bare.strip_prefix(name)
                        .is_some_and(|after| after.starts_with('('))
                })
                .then(|| format!("#[flux_rs::{bare}"))
        })
        .collect()
}

/// The name of each public function of `text`.
fn public_functions(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line
                .strip_prefix("pub fn ")
                .or_else(|| line.strip_prefix("pub const fn "))?;
            rest.split(['(', '<']).next()
        })
        .collect()
}

/// A drift for each pure crate of `crates` whose every refinement is the
/// skeleton's, naming its public functions that are not.
fn unrefined(tree: &impl Tree, crates: &[Crate]) -> Vec<Drift> {
    let skeleton = skeleton_core();
    let theirs = public_functions(skeleton);
    let mut drifts = Vec::new();
    for krate in crates.iter().filter(|krate| krate.pure()) {
        let dir = krate.dir.as_str();
        let sources = lexed::files(tree, format!("{dir}src"));
        // Each of the skeleton's refinements is matched once: the same line
        // written again is the tool's.
        let mut skeleton_s: Vec<String> = refinements(skeleton);
        let own =
            sources
                .iter()
                .flat_map(|(_, text)| refinements(text))
                .any(
                    |line| match skeleton_s.iter().position(|theirs| *theirs == line) {
                        Some(at) => {
                            skeleton_s.swap_remove(at);
                            false
                        }
                        None => true,
                    },
                );
        if own {
            continue;
        }
        let mut functions: Vec<&str> = sources
            .iter()
            .flat_map(|(_, text)| public_functions(text))
            .filter(|name| !theirs.contains(name))
            .collect();
        functions.dedup();
        let undecided = match functions.as_slice() {
            [] => String::from("its only refinements are the skeleton's"),
            _ => format!("{} carry no refinement", functions.join(", ")),
        };
        let name = krate.package().unwrap_or_else(|| String::from(dir));
        drifts.push(Drift::new(
            Rule::Refinement,
            format!("{name}, a pure crate, refines none of the tool's own decisions: {undecided}"),
            String::from(
                "refine the tool's own decisions in it (a bound, a count, a transition, a refusal), each seen to refuse a broken body, as `agent-cli help flux` says; or declare a `[[departure]]` from `refinement`",
            ),
            &[&format!("{dir}src")],
        ));
    }
    drifts
}

/// The drift of a tool whose `sources` answer `changed` (a field `changed:
/// bool` of no [`row`], or a key `"changed":` not shown a number, nor a local
/// bound to no bool, nor a field declared none), a write, and builds no
/// `undo` nor `irreversible` anywhere, or takes no `--dry-run` anywhere. What
/// one write answers and takes is not read: one that keeps the rule hides
/// another.
fn state(sources: &[Source]) -> Vec<Drift> {
    let (mut writes, mut undone, mut dry) = (Vec::new(), false, false);
    for Source { path, code, bare } in sources {
        let field = |line: &&str| {
            let field = line.trim_start().trim_start_matches("pub ");
            field.starts_with("changed: bool")
        };
        let mut of_rows = 0_usize;
        for item in declared(bare, "struct ") {
            // The line a body opens on starts with its item, never a field.
            let fields = item.body.lines().skip(1).filter(field).count();
            if fields > 0 && row(sources, item.name) {
                of_rows = of_rows.saturating_add(fields);
            }
        }
        if answers_changed(code, sources) || bare.lines().filter(field).count() > of_rows {
            writes.push(path.as_str());
        }
        for word in identifiers(code) {
            undone = undone || matches!(word, "undo" | "Undo" | "irreversible");
            dry = dry || matches!(word, "dry_run" | "DryRun");
        }
        dry = dry || code.contains("dry-run");
    }
    let rules = [
        (
            undone,
            "no source of the tool builds an `undo` or an `irreversible`",
            "answer `undo` beside `changed` from each write, the command lines that put the world back, built in the pure crate, or `\"undo\": null` with `irreversible` saying why",
        ),
        (
            dry,
            "no command takes `--dry-run`",
            "take `--dry-run` (`agent_help::DryRun`) on each write, answering what it would and writing nothing",
        ),
    ];
    let mut drifts = Vec::new();
    for (kept, finding, fix) in rules {
        if !kept && !writes.is_empty() {
            drifts.push(Drift::new(
                Rule::State,
                format!("`changed` is answered in {}, and {finding}", writes.join(", ")),
                format!("{fix}, as `agent-cli help state` says; or declare a `[[departure]]` from `state`"),
                &writes,
            ));
        }
    }
    drifts
}

/// Whether `code` holds a key `"changed"` that may be a write's answer: the
/// literal followed by `:`, but not one whose value the source shows to be a
/// number, a numeric literal or a `.len()` or `.count()`, as a count of
/// commits that changed a file is, nor a local it binds to no bool, nor a
/// field the tool's `sources` declare no bool. A `"changed"` followed by no
/// `:` (a match arm's value, a pattern, an enum's text) is no key.
fn answers_changed(code: &str, sources: &[Source]) -> bool {
    code.split("\"changed\"").skip(1).any(|after| {
        let Some(value) = after.trim_start().strip_prefix(':') else {
            return false;
        };
        let value = value.split([',', '}', '\n']).next().unwrap_or("").trim();
        let number = value.starts_with(|c: char| c.is_ascii_digit())
            || value.ends_with(".len()")
            || value.ends_with(".count()");
        !number && !bound_to_no_bool(code, value) && !declared_no_bool(sources, value)
    })
}

/// Whether `value` is a field path (`w.new.changed`) whose last name some
/// struct of `sources` declares as a field, and none with a type that names
/// `bool`. The path's own type is not resolved: the struct may be in another
/// crate, so every field of the name counts.
fn declared_no_bool(sources: &[Source], value: &str) -> bool {
    let Some((_, name)) = value.rsplit_once('.') else {
        return false;
    };
    let path = value
        .split('.')
        .all(|part| !part.is_empty() && part.chars().all(in_word));
    let mut types = sources
        .iter()
        .flat_map(|source| field_types(&source.bare, name))
        .peekable();
    path && types.peek().is_some() && types.all(|kind| !identifiers(kind).contains(&"bool"))
}

/// The type of each field `name` the structs of `code`, its literals
/// blanked, declare, up to the type's first `,`.
fn field_types<'a>(code: &'a str, name: &str) -> Vec<&'a str> {
    let mut types = Vec::new();
    for item in declared(code, "struct ") {
        for field in item.body.split(',') {
            types.extend(field.match_indices(name).filter_map(|(at, _)| {
                let after = field[at..].strip_prefix(name)?.trim_start();
                let kind = after.strip_prefix(':')?;
                let whole = !field[..at].ends_with(in_word) && !kind.starts_with(':');
                whole.then_some(kind)
            }));
        }
    }
    types
}

/// An item a source declares.
struct Declared<'a> {
    name: &'a str,
    /// From its name to its body, or to its `;`: a tuple struct's fields.
    head: &'a str,
    /// Between its braces, empty when it has none.
    body: &'a str,
}

/// Each item of `code`, its literals blanked, that `keyword` (`struct `,
/// `enum `) declares.
fn declared<'a>(code: &'a str, keyword: &'a str) -> impl Iterator<Item = Declared<'a>> {
    code.split(keyword).skip(1).map(|item| {
        let head = item.split(['{', ';']).next().unwrap_or_default();
        let body = item[head.len()..].strip_prefix('{').map_or("", enclosed);
        let name = identifiers(head).first().copied().unwrap_or_default();
        Declared { name, head, body }
    })
}

/// `code` up to the bracket that closes what it starts inside of.
fn enclosed(code: &str) -> &str {
    let mut depth = 0_usize;
    let end = code.find(|c| {
        match c {
            '}' | ')' | ']' if depth == 0 => return true,
            '}' | ')' | ']' => depth = depth.saturating_sub(1),
            '{' | '(' | '[' => depth = depth.saturating_add(1),
            _ => {}
        }
        false
    });
    &code[..end.unwrap_or(code.len())]
}

/// Whether the struct `name` is a row: another struct or enum of `sources`
/// holds it as the element of a `Vec`, and none holds it, nor any function
/// answers it, otherwise. Its `changed` then tells of the thing listed, since
/// a write answers its own beside its rows. Names are not resolved: one two
/// items share is not shown to be a row.
fn row(sources: &[Source], name: &str) -> bool {
    let (mut found, mut held) = (false, false);
    for Source { bare, .. } in sources {
        for item in declared(bare, "struct ").chain(declared(bare, "enum ")) {
            if item.name == name {
                if found {
                    return false;
                }
                found = true;
                continue;
            }
            for in_vec in listed(item.head, name).chain(listed(item.body, name)) {
                if !in_vec {
                    return false;
                }
                held = true;
            }
        }
        for after in bare.split("->").skip(1) {
            let returned = enclosed(after).split(['{', ';']).next().unwrap_or_default();
            if listed(returned, name).any(|in_vec| !in_vec) {
                return false;
            }
        }
    }
    held
}

/// For each mention of the type `name` in `code`, by a path or bare, whether
/// it is the element of a `Vec`.
fn listed(code: &str, name: &str) -> impl Iterator<Item = bool> {
    code.match_indices(name).filter_map(|(at, _)| {
        let (before, after) = (&code[..at], &code[at..][name.len()..]);
        let whole = !before.ends_with(in_word) && !after.starts_with(in_word);
        let path = before.trim_end_matches(|c| in_word(c) || c == ':');
        whole.then(|| path.trim_end().ends_with("Vec<"))
    })
}

/// Whether `code` binds the identifier `name` by `let`, and no binding of it
/// shows a bool: a type `bool`, a `true` or `false`, a negation, or a
/// comparison or logic operator in the bound expression. A name also typed
/// `name: bool` anywhere (a parameter, a field) is shown a bool; a name the
/// source never binds by `let` is not shown to be anything.
fn bound_to_no_bool(code: &str, name: &str) -> bool {
    let ident = !name.is_empty() && name.chars().all(in_word);
    if !ident || code.contains(&format!("{name}: bool")) {
        return false;
    }
    let mut bound = false;
    for binding in code.split("let ").skip(1) {
        let binding = binding.trim_start().trim_start_matches("mut ").trim_start();
        let Some(rest) = binding.strip_prefix(name) else {
            continue;
        };
        let rest = rest.split(';').next().unwrap_or_default().trim_start();
        let shown = if let Some(kind) = rest.strip_prefix(':') {
            kind.trim_start().starts_with("bool")
        } else if let Some(expr) = rest.strip_prefix('=') {
            let expr = expr.trim();
            matches!(expr, "true" | "false")
                || expr.starts_with('!')
                || ["==", "!=", "<=", ">=", " < ", " > ", "&&", "||"]
                    .iter()
                    .any(|op| expr.contains(op))
        } else {
            continue;
        };
        if shown {
            return false;
        }
        bound = true;
    }
    bound
}

/// The drift of a workspace of `crates` that keeps not the crates `agent-cli
/// help crates` asks: a binary crate (`src/main.rs`) with no effect library
/// crate (`src/lib.rs`, no `src/main.rs`, not pure) apart from it, so the
/// binary crate holds the effect code; more than one effect library crate;
/// and each `src/main.rs` that declares a module or a function beside `main`,
/// more than a call into a library. A tool with no binary crate is left to
/// the other rules. `name` is the tool's, which the crate to add takes.
fn split(crates: &[Crate], name: &str) -> Vec<Drift> {
    let at = |krate: &Crate| match krate.dir.trim_end_matches('/') {
        "" => String::from("."),
        dir => String::from(dir),
    };
    // The binary crate `crates::binary` picks, or, when it picks none of
    // several, all of them, named together and none alone.
    let (binary, held): (String, Vec<&Crate>) = match crates::binary(crates) {
        Ok(None) => return Vec::new(),
        Ok(Some(one)) => (one.package().unwrap_or_else(|| at(one)), vec![one]),
        Err(names) => (
            format!("the binary crates {}", names.join(", ")),
            crates.iter().filter(|krate| krate.binary()).collect(),
        ),
    };
    let (mut dirs, mut effects) = (Vec::new(), Vec::new());
    for krate in crates.iter().filter(|krate| krate.effect()) {
        if let Some(package) = krate.package() {
            dirs.push(at(krate));
            effects.push(package);
        }
    }
    let fix = |what: &str| {
        format!(
            "{what}, as `agent-cli help crates` says; or declare a `[[departure]]` from `{}`",
            Rule::Crates.code()
        )
    };
    let mut drifts = Vec::new();
    match effects.as_slice() {
        [] => {
            let service = format!("crates/{name}-service");
            let held_finding = match held[..] {
                [_] => format!(
                    "{binary}, the binary crate, holds the effect code: no library crate apart from it and the pure ones holds `handle`"
                ),
                _ => format!(
                    "{binary} hold the effect code: no library crate apart from them and the pure ones holds `handle`"
                ),
            };
            let mut files: Vec<String> = held.iter().map(|krate| at(krate)).collect();
            files.push(service.clone());
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            let mut taken: Vec<&str> = Vec::new();
            for driver in held.iter().flat_map(|krate| krate.drivers()) {
                if !taken.contains(&driver) {
                    taken.push(driver);
                }
            }
            let deps = match taken.as_slice() {
                [] => String::new(),
                _ => format!(", with its dependencies on {}", taken.join(", ")),
            };
            drifts.push(Drift::new(
                Rule::Crates,
                held_finding,
                fix(&format!("add {service}, as `agent-cli new` names it, the one effect library crate, holding `handle(Request) -> Answer`; move into it what of {binary} reads and changes the world (opens the store, runs programs){deps}, and leave {binary} the parse, the `Request`, the transport and the print of the `Answer`")),
                &files,
            ));
        }
        [_] => {}
        many => {
            let dirs: Vec<&str> = dirs.iter().map(String::as_str).collect();
            drifts.push(Drift::new(
                Rule::Crates,
                format!(
                    "{} effect library crates, {}: `handle` has no one crate",
                    many.len(),
                    many.join(", ")
                ),
                fix("keep one effect library crate holding `handle`, and fold the others into it or into the pure crates"),
                &dirs,
            ));
        }
    }
    for krate in crates.iter().filter(|krate| krate.binary()) {
        let main = krate.main.as_deref().unwrap_or_default();
        let code = lexed::bare(main);
        let words = identifiers(&code);
        let fns = words.iter().filter(|word| **word == "fn").count();
        if words.contains(&"mod") || fns != 1 {
            let path = format!("{}src/main.rs", krate.dir);
            drifts.push(Drift::new(
                Rule::Crates,
                format!("{path} does more than call into a library: it declares modules or more than `main`"),
                fix("make it the one line `fn main() -> ExitCode { <crate>::main(std::env::args_os()) }`, and move the rest into the binary crate's library or the effect crate"),
                &[&path],
            ));
        }
    }
    drifts
}

/// The one drift of `Rule::Handle`, naming each part of `code` that departs.
fn unhandled(record: &Record, crates: &[Crate], code: &[Source]) -> Option<Drift> {
    if !crates.iter().any(Crate::binary) {
        return None;
    }
    let (mut dirs, mut names) = (Vec::new(), Vec::new());
    for krate in crates.iter().filter(|krate| krate.pure()) {
        dirs.push(format!("{}src", krate.dir));
        names.extend(krate.package().map(|name| name.replace('-', "_")));
    }
    let in_pure = |path: &str| dirs.iter().any(|dir| path.starts_with(&format!("{dir}/")));
    let with = |capability: &str| record.with.iter().any(|with| with == capability);
    let (mut typed, mut handled) = (false, false);
    for Source { path, bare, .. } in code {
        typed = typed || in_pure(path) && typed_request(bare);
        handled = handled || !in_pure(path) && handles_request(bare, &names);
    }
    let (mut parts, mut files) = (Vec::new(), Vec::new());
    if !typed {
        parts.push(String::from(
            "no pure crate defines a `Request` with serde derives",
        ));
        files.extend(dirs.iter().map(String::as_str));
    }
    if !handled {
        parts.push(String::from("no `fn handle(` takes the `Request`"));
    }
    let mut operated = false;
    for Source { path, bare, .. } in code {
        let before = parts.len();
        // A JSON object or value, which a parse must read again for its command.
        let tight: String = bare.split_whitespace().collect();
        let untyped = tight.split("structRequest(").skip(1).any(|after| {
            let after = after.trim_start_matches("serde_json::");
            after.starts_with("Map<") || after.starts_with("Value)")
        });
        if with("serve") && untyped {
            parts.push(format!(
                "{path}: `Request` wraps an untyped JSON map or value"
            ));
        }
        if with("serve") && reparses(bare) {
            parts.push(format!(
                "{path} builds a command line from a request for clap to parse again"
            ));
        }
        for after in bare.split("Operated for ").skip(1) {
            let Some(named) = after
                .split_whitespace()
                .next()
                .filter(|_| with("operators"))
            else {
                continue;
            };
            operated = true;
            if !(in_pure(path) && named.rsplit("::").next() == Some("Request")) {
                parts.push(format!(
                    "{path}: `impl Operated for {named}` names no pure crate's `Request`"
                ));
            }
        }
        if parts.len() > before {
            files.push(path.as_str());
        }
    }
    if with("operators") && !operated {
        parts.push(String::from("no `impl Operated for` the `Request`"));
    }
    if parts.is_empty() {
        return None;
    }
    Some(Drift::new(
        Rule::Handle,
        parts.join("; "),
        format!(
            "define `Request` and `Answer` as serde types in a pure crate, one variant per command, parsed by clap and sent as they are; run every command through `handle(Request) -> Answer` in the effect crate; with `operators`, implement `Operated` for that `Request` in its crate, as `agent-cli help handle` and `agent-cli help operators` say; or declare a `[[departure]]` from `{}`",
            Rule::Handle.code()
        ),
        &files,
    ))
}

/// Whether `code`, its literals blanked, defines a `struct` or `enum`
/// `Request` whose attributes derive `Deserialize`.
fn typed_request(code: &str) -> bool {
    ["struct Request", "enum Request"].iter().any(|opens| {
        code.match_indices(opens).any(|(at, _)| {
            let after = code[at.saturating_add(opens.len())..].chars().next();
            let attributes = code[..at].rsplit([';', '}']).next().unwrap_or_default();
            !after.is_some_and(in_word) && identifiers(attributes).contains(&"Deserialize")
        })
    })
}

/// Whether `code` declares a `fn handle(` taking the `Request` of one of the
/// pure crates `pure` (their names as paths spell them): a parameter names
/// `Request` with a path through one of them, or bare where a `use` from
/// one of them brings `Request` in. A `Request` the source defines itself,
/// or takes from anywhere else, answers no command.
fn handles_request(code: &str, pure: &[String]) -> bool {
    let from_pure = |words: &[&str]| {
        words
            .iter()
            .any(|word| pure.iter().any(|krate| krate == word))
            && words.contains(&"Request")
    };
    let imported = code.split(';').any(|statement| {
        let words = identifiers(statement);
        let used = words.iter().position(|word| *word == "use");
        used.is_some_and(|at| {
            let path = words.get(at.saturating_add(1)..).unwrap_or_default();
            path.first()
                .is_some_and(|first| pure.iter().any(|krate| krate == first))
                && path.contains(&"Request")
        })
    });
    code.split("fn handle(").skip(1).any(|after| {
        let parameters = after.split(')').next().unwrap_or_default();
        parameters.split(',').any(|parameter| {
            let words = identifiers(parameter);
            words.contains(&"Request") && (imported || from_pure(&words))
        })
    })
}

/// Whether `code`, its literals blanked, feeds clap's
/// `try_get_matches_from` from a request: a `request` or a `Request` in its
/// argument, or a name bound by `let` from one. Each source is read alone.
fn reparses(code: &str) -> bool {
    let mut from_request = vec!["request", "Request"];
    code.split([';', '{', '}']).any(|statement| {
        let statement = statement.trim_start();
        if let Some((bound, value)) = statement
            .strip_prefix("let ")
            .and_then(|binding| binding.split_once('='))
            && identifiers(value)
                .iter()
                .any(|name| from_request.contains(name))
        {
            from_request.extend(identifiers(bound));
        }
        statement
            .split("try_get_matches_from(")
            .skip(1)
            .any(|after| {
                let argument = after.split(')').next().unwrap_or_default();
                identifiers(argument)
                    .iter()
                    .any(|name| from_request.contains(name))
            })
    })
}

/// A drift for each source of the tool, its tests' aside, that parses JSON
/// from stdin: in one statement, or from a binding it read from stdin, its
/// string literals no statement's words. Each source is read alone: a read
/// in one file passed to a parse in another is not found.
fn raw_stdin(code: &[Source]) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for Source { path, bare, .. } in code {
        let mut from_stdin: Vec<&str> = Vec::new();
        let parsed = bare.split([';', '{', '}']).any(|statement| {
            let reads = reads_stdin(statement);
            if reads && let Some((bound, _)) = statement.trim_start().split_once('=') {
                from_stdin.extend(identifiers(bound));
            }
            let parses = ["serde_json::from_", "from_reader(", "from_slice("]
                .iter()
                .any(|call| statement.contains(call));
            parses
                && (reads
                    || identifiers(statement)
                        .iter()
                        .any(|name| from_stdin.contains(name)))
        });
        if parsed {
            drifts.push(Drift::new(
                Rule::Compose,
                format!("{path} parses JSON from stdin, not through agent_cli_runtime::input"),
                String::from(
                    "read another command's answer with `agent_cli_runtime::input::read`, its type the producing command's answer, as `agent-cli help compose` says; or declare a `[[departure]]` from `compose`",
                ),
                &[path],
            ));
        }
    }
    drifts
}

/// Whether `statement` reads this process's stdin: calls `stdin()`, by
/// itself or by its path (`std::io::stdin()`, `io::stdin()`). A child's
/// stdin is not one: a builder's `.stdin(Stdio::null())` or a field
/// `child.stdin` configures or writes another process's stdin.
fn reads_stdin(statement: &str) -> bool {
    statement.match_indices("stdin").any(|(at, word)| {
        let before = statement[..at].chars().next_back();
        let after = statement[at.saturating_add(word.len())..].trim_start();
        !before.is_some_and(|c| c == '.' || in_word(c)) && after.starts_with('(')
    })
}

/// The programs that carry bytes to another machine, a remote shell or copy:
/// a tool runs none of them.
const REMOTES: [&str; 4] = ["ssh", "scp", "sftp", "rsync"];

/// A drift for each line of a source of the tool, its tests aside, that
/// runs a program of `REMOTES`.
fn remotes(code: &[Source]) -> Vec<Drift> {
    let mut drifts = Vec::new();
    for Source { path, code, .. } in code {
        for (at, line) in code.lines().enumerate() {
            if let Some(program) = runs(line) {
                drifts.push(Drift::new(
                    Rule::RemoteShell,
                    format!(
                        "{path}:{} runs `{program}`, a remote shell or copy program",
                        at.saturating_add(1)
                    ),
                    String::from(
                        "read and write only the machine the tool runs on, and leave another machine to its caller, through a pipe (`<tool> … | ssh <host> <tool> …`) or the tool's own `serve`, as `agent-cli help compose` says; or declare a `[[departure]]` from `remote_shell`",
                    ),
                    &[path],
                ));
            }
        }
    }
    drifts
}

/// The program of `REMOTES` that `line` runs: a string naming it, by
/// itself or by its path, a call's first argument or first in the list that
/// is, as `Command::new("ssh")` or `run(&["rsync", …])`.
fn runs(line: &str) -> Option<&'static str> {
    let tight: String = line.split_whitespace().collect();
    tight.split('(').skip(1).find_map(|after| {
        let first = after.trim_start_matches(['&', '[']);
        let string = first.strip_prefix('"')?.split('"').next()?;
        let program = string.rsplit('/').next()?;
        REMOTES.into_iter().find(|remote| *remote == program)
    })
}

/// The rules `record` departs from validly; a drift for each departure that
/// declares nothing.
fn departures(tree: &impl Tree, record: &Record, drifts: &mut Vec<Drift>) -> Vec<Rule> {
    let mut departed = Vec::new();
    for departure in &record.departures {
        let rule = Rule::named(&departure.rule)
            .filter(|rule| !matches!(rule, Rule::Departure | Rule::Taken));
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

/// A drift for each `[[taken]]` of `record` that records nothing: one
/// naming no file of `tree`, no skeleton, or one newer than this one.
fn taken(tree: &impl Tree, record: &Record) -> Vec<Drift> {
    let fix = format!(
        "set its `file` to a file of the tool's own and its `skeleton` to the one whose change that file took in its own words, at most {VERSION}, or delete it"
    );
    let flawed = |taken: &record::Taken| {
        let newer = taken.skeleton.filter(|skeleton| *skeleton > VERSION);
        let why = if tree.read(&taken.file).is_none() {
            String::from("no file here")
        } else if let Some(skeleton) = newer {
            format!("skeleton {skeleton}, and this agent-cli writes {VERSION}")
        } else if taken.skeleton.is_none() {
            String::from("no `skeleton`")
        } else {
            return None;
        };
        let finding = format!("the `[[taken]]` of `{}` names {why}", taken.file);
        Some(Drift::new(
            Rule::Taken,
            finding,
            fix.clone(),
            &[record::PATH],
        ))
    };
    record.taken.iter().filter_map(flawed).collect()
}

/// A drift for each file of the tool's own in `tree` that lacks what this
/// skeleton changes there, as `upgrade` answers it with a diff: its finding,
/// and its fix with where to read the diff.
fn untaken(tree: &impl Tree, pins: &Pins, history: &impl History) -> Vec<Drift> {
    // A loop, not an iterator chain of closures, which Flux cannot read.
    let mut drifts = Vec::new();
    for (path, lack) in align::lacking(tree, pins, history) {
        if lack.diff.is_none() {
            continue;
        }
        let fix = format!(
            "`agent-cli upgrade --dry-run` answers its `diff`: {}",
            lack.fix
        );
        drifts.push(Drift::new(Rule::Untaken, lack.finding, fix, &[&path]));
    }
    drifts
}

/// The drift of the files of the skeleton of a tool `agent-cli new` made;
/// the paths of those still the skeleton's, as `new` writes them pinned to
/// `pins`. A tool made by hand, no `skeleton` recorded, has only the files
/// it keeps as the skeleton's read: headed, or unheaded where only its
/// manifest's `cluster` keeps them.
fn skeleton(
    tree: &impl Tree,
    record: &Record,
    pins: &Pins,
    history: &impl History,
    drifts: &mut Vec<Drift>,
) -> Vec<String> {
    let mut generated = Vec::new();
    let by_hand = record.skeleton.is_none();
    let tool = match if by_hand {
        align::described(record.clone(), tree, Vec::new())
    } else {
        align::tool(record.clone(), tree)
    } {
        Ok(tool) => tool,
        // A tool made by hand is not told what only `new` would record.
        Err(_) if by_hand => return generated,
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
    // Whether the tool is current is its files' to say, not the record's
    // number: a raise that writes nothing different for it is no drift.
    let surveyed = align::survey(tree, &tool, &tool.chosen, pins, history);
    if !by_hand {
        drifts.extend(workspace(tree, &surveyed));
        drifts.extend(dropped(tree, &tool, &surveyed));
    }
    // `upgrade` writes nothing for a tool made by hand: `new` writes the file.
    let (rewrite, back) = if by_hand {
        let with: Vec<&str> = tool.record.with.iter().map(String::as_str).collect();
        let new = tool.new_command(&with);
        (
            format!(
                "write there, header included, what `{new}` writes: `agent-cli upgrade` writes nothing for a tool with no `skeleton`"
            ),
            format!("write there, header included, what `{new}` writes"),
        )
    } else {
        (
            String::from("run `agent-cli upgrade`"),
            String::from(UPGRADE_BACK),
        )
    };
    for surveyed in surveyed {
        let path = surveyed.file.path.as_str();
        if by_hand && matches!(surveyed.kind, Kind::Missing | Kind::Own) {
            continue;
        }
        if !matches!(surveyed.kind, Kind::Own | Kind::Edited) {
            generated.push(String::from(path));
        }
        match surveyed.kind {
            Kind::Current | Kind::Own => {}
            Kind::Missing | Kind::Stale | Kind::Copied => drifts.push(Drift::new(
                Rule::Skeleton,
                match surveyed.kind {
                    Kind::Missing => format!("{path} of the skeleton is missing"),
                    Kind::Copied => format!("{path} is agent-cli's, copied without its header: nothing keeps it at the tool's pin"),
                    _ if path == align::ROOT => format!("{path} is as an older skeleton wrote it, or for members that took other dependencies from the workspace"),
                    _ => format!("{path} is as an older skeleton wrote it"),
                },
                rewrite.clone(),
                &[path],
            )),
            Kind::Edited => drifts.push(edited(path, &back)),
        }
    }
    generated
}

/// How a tool `new` made takes a file edited under its header back as the
/// skeleton's: `upgrade` writes a missing file.
pub(crate) const UPGRADE_BACK: &str = "delete the file and run `agent-cli upgrade`";

/// The drift of the file at `path`, headed as the skeleton's and edited
/// under its header: `doctor`'s finding, and `upgrade`'s for the file it
/// leaves. Its fix names both ways out (ADR 0014): delete the header line to
/// keep the edits, or take the skeleton's back as `back` says, headed as this
/// skeleton heads it.
pub(crate) fn edited(path: &str, back: &str) -> Drift {
    Drift::new(
        Rule::Edited,
        format!(
            "{path} was edited under its skeleton header, so it is neither the skeleton's nor the tool's own"
        ),
        format!(
            "delete its header line to keep the edits, the file the tool's own; or take the skeleton's back: {back}, headed `{}{}, <hash>{}`",
            generated::MARK,
            crate::VERSION,
            generated::TELLS
        ),
        &[path],
    )
}

/// A drift for each manifest the tool owns, none of `generated` nor one
/// headed as the skeleton's, that pins agent-help or agent-cli-runtime to a
/// commit other than `pins'`, and one for each that pins a flux-rs.git
/// dependency at a revision other than `pins`' Flux, the installed
/// flux-toolchain's, which `verify.sh` requires: compared only where the
/// toolchain was read (`pins.toolchain`), as no other Flux revision is one
/// a tool can be held to. A headed manifest's pins are the skeleton's to
/// move: a pin set by hand there is one more edit under its header.
pub(crate) fn pins(crates: &[Crate], generated: &[String], pins: &Pins) -> Vec<Drift> {
    let current = &pins.agent_cli;
    let mut drifts = Vec::new();
    for krate in crates {
        let (path, text) = (krate.path(), krate.manifest.as_str());
        if generated.contains(&path) || generated::state(text).0 != generated::State::Own {
            continue;
        }
        if !others(text, "https://github.com/sunfmin/agent-cli", current).is_empty() {
            drifts.push(Drift::new(
                Rule::Pin,
                format!("{path} pins agent-cli's crates to another commit than {current}"),
                format!("set `rev = \"{current}\"` on each, then fix what the build says"),
                &[&path],
            ));
        }
        let flux = &pins.flux;
        let stale = others(text, "https://github.com/flux-rs/flux", flux);
        if pins.toolchain.is_some() && !stale.is_empty() {
            drifts.push(Drift::new(
                Rule::Pin,
                format!(
                    "{path} pins Flux at {}, and the installed flux-toolchain was built from {flux}, the revision verify.sh requires; agent-cli upgrade rewrites only a manifest headed as the skeleton's",
                    stale.join(", ")
                ),
                format!(
                    "write `rev = \"{flux}\"` on each flux-rs.git dependency of {path}, then run `cargo update --workspace`"
                ),
                &[&path],
            ));
        }
    }
    drifts
}

/// The revisions other than `rev`, each once, that the lines of `manifest`
/// taking a dependency from `repository` pin (`rev = "…"`), its URL written
/// with `.git` or without, as Cargo takes both.
fn others<'a>(manifest: &'a str, repository: &str, rev: &str) -> Vec<&'a str> {
    let bare = format!("git = \"{repository}\"");
    let suffixed = format!("git = \"{repository}.git\"");
    let mut others = Vec::new();
    for line in manifest.lines() {
        if !line.contains(&bare) && !line.contains(&suffixed) {
            continue;
        }
        let Some((_, rest)) = line.split_once("rev = \"") else {
            continue;
        };
        let Some((other, _)) = rest.split_once('"') else {
            continue;
        };
        if other != rev && !others.contains(&other) {
            others.push(other);
        }
    }
    others
}

/// A drift for each dependency that a member manifest still the skeleton's,
/// as `surveyed` writes it, takes from the workspace and the root
/// `Cargo.toml`, the tool's own, lacks: its fix the line the skeleton's root
/// writes for it. A root that declares no `[workspace]` has no members.
pub(crate) fn workspace(tree: &impl Tree, surveyed: &[Surveyed]) -> Vec<Drift> {
    let owned = |kind: Kind| matches!(kind, Kind::Own | Kind::Edited);
    let own = tree.read("Cargo.toml").unwrap_or_default();
    let Some(root) = surveyed
        .iter()
        .find(|surveyed| surveyed.file.path == "Cargo.toml" && owned(surveyed.kind))
        .filter(|_| own.lines().any(|line| line.trim() == "[workspace]"))
    else {
        return Vec::new();
    };
    let workspace = |section: &str| section == "[workspace.dependencies]";
    let (has, skeleton_s) = (
        entries(&own, workspace),
        entries(&root.file.contents, workspace),
    );
    let mut drifts = Vec::new();
    for member in surveyed
        .iter()
        .filter(|member| member.file.path.ends_with("/Cargo.toml") && !owned(member.kind))
    {
        let path = member.file.path.as_str();
        for (name, _) in dependencies(&member.file.contents)
            .into_iter()
            .filter(|(name, line)| {
                line.contains("workspace = true") && !has.iter().any(|(had, _)| had == name)
            })
        {
            let line = skeleton_s
                .iter()
                .find(|(theirs, _)| *theirs == name)
                .map_or(name, |(_, line)| line);
            drifts.push(Drift::new(
                Rule::WorkspaceDependency,
                format!("{path} takes `{name}` from the workspace, and Cargo.toml, the tool's own, has no `{name}` in [workspace.dependencies]"),
                format!("add `{line}` under [workspace.dependencies] in Cargo.toml, as the skeleton's writes it"),
                &["Cargo.toml"],
            ));
        }
    }
    drifts
}

/// A drift for each dependency that a member manifest still the skeleton's,
/// as `surveyed` writes it for `tool`, takes no more and a source of the
/// tool's own in its crate still uses. Dropped means the skeleton's template
/// of that manifest, every section kept, names it, or the tree's manifest
/// does, so a dependency the tool never had is none.
pub(crate) fn dropped(tree: &impl Tree, tool: &align::Tool, surveyed: &[Surveyed]) -> Vec<Drift> {
    let owned = |kind: Kind| matches!(kind, Kind::Own | Kind::Edited);
    let skeleton_s = |path: &str| {
        surveyed
            .iter()
            .any(|theirs| theirs.file.path == path && !owned(theirs.kind))
    };
    let every = crate::filled(
        tool.name(),
        &crate::CAPABILITIES,
        tool.shape(),
        &Pins::current(),
    );
    let mut drifts = Vec::new();
    for member in surveyed.iter().filter(|member| !owned(member.kind)) {
        let path = member.file.path.as_str();
        let Some(krate) = path.strip_suffix("/Cargo.toml") else {
            continue;
        };
        let takes = dependencies(&member.file.contents);
        let old = tree.read(path).unwrap_or_default();
        let mut had = Vec::new();
        if let Some((_, template, _)) = every.iter().find(|(at, _, _)| at == path) {
            had = dependencies(template);
        }
        had.extend(dependencies(&old));
        let mut own = Vec::new();
        for dir in ["src", "tests"] {
            for (source, text) in lexed::files(tree, format!("{krate}/{dir}")) {
                if !skeleton_s(&source) {
                    own.push((source, lexed::bare(&text)));
                }
            }
        }
        let mut seen = Vec::new();
        for (name, line) in had {
            if seen.contains(&name) || takes.iter().any(|(taken, _)| *taken == name) {
                continue;
            }
            seen.push(name);
            let ident = name.replace('-', "_");
            let mut users = Vec::new();
            for (source, code) in &own {
                if uses(code, &ident) {
                    users.push(source.as_str());
                }
            }
            if users.is_empty() {
                continue;
            }
            let listed = users.join(", ");
            users.insert(0, path);
            drifts.push(Drift::new(
                Rule::DroppedDependency,
                format!("{path}, the skeleton's, takes no `{name}` as skeleton {VERSION} writes it, and {listed}, the tool's own, still uses it: the crate does not build"),
                format!("drop each use of `{name}` from {listed}, as skeleton {VERSION} writes the crate's sources, or make {path} the tool's own (delete its header line) and keep `{line}` in it"),
                &users,
            ));
        }
    }
    drifts
}

/// Whether `code`, its comments and literals blanked, names the crate
/// `ident`: a path from it (`ident::`, `::ident::`) or a `use ident`.
fn uses(code: &str, ident: &str) -> bool {
    code.match_indices(ident).any(|(at, _)| {
        let (before, rest) = code.split_at(at);
        let after = rest.get(ident.len()..).unwrap_or_default();
        // `::ident` is the crate; `module::ident` is no crate.
        let rooted = before.strip_suffix("::").unwrap_or(before);
        if rooted.ends_with(|c| in_word(c) || c == ':') || after.starts_with(in_word) {
            return false;
        }
        let used = rooted
            .trim_end()
            .strip_suffix("use")
            .is_some_and(|rest| !rest.ends_with(in_word));
        after.starts_with("::") || used
    })
}

/// What a tool `new` writes still lacks: the drift of the files it plans,
/// pinned to `pins`.
pub(crate) fn of_new(tree: &impl Tree, pins: &Pins) -> Vec<Finding> {
    doctor(tree, pins, &Lacking)
        .into_iter()
        .map(|drift| Finding {
            diff: None,
            finding: drift.finding,
            fix: drift.fix,
        })
        .collect()
}

/// A task of `next`, in the form factorium's idle work files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
        // The skeleton's files are rewritten by one `upgrade`; a store's
        // writes append into a `changes` not mounted yet as one adoption.
        let merged = tasks.iter_mut().find(|task| {
            task.kind == kind(drift.rule)
                && (drift.rule == Rule::Skeleton
                    || drift.rule == Rule::Changes
                        && task.evidence.iter().any(|seen| changes::unmounted(seen)))
        });
        match merged {
            Some(task) => {
                for file in &drift.files {
                    if !task.files.contains(file) {
                        task.files.push(file.clone());
                    }
                }
                task.evidence.push(drift.finding.clone());
                if drift.rule == Rule::Skeleton {
                    task.summary = format!(
                        "{} findings: the skeleton is older than {VERSION}",
                        task.evidence.len()
                    );
                }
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
    use super::{RELEASE, Rule, doctor, tasks};
    use crate::{File, Home, Lacking, Pins, Target, Written, generated, plan};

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
        doctor(&Written(files), &Pins::current(), &Lacking)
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
        let drifts = doctor(&Written(&tree(&HAND_MADE)), &Pins::current(), &Lacking);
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
        files.push(("crates/tool-core/src/lib.rs", REFINED));
        let drifts = doctor(&Written(&tree(&files)), &Pins::current(), &Lacking);
        assert_eq!(
            drifts
                .iter()
                .map(|drift| (drift.rule, drift.files.join(",")))
                .collect::<Vec<_>>(),
            [
                (Rule::Pin, String::from("crates/tool-core/Cargo.toml")),
                (Rule::Fit, String::from("gate.sh")),
                (Rule::Fit, String::from("gate.sh")),
                // A release.sh answering no mode and marking no agent tool,
                // a gate running no check.
                (Rule::Release, String::from("packaging/release.sh")),
                (Rule::Release, String::from("packaging/release.sh")),
                (Rule::Release, String::from("gate.sh")),
            ]
        );
    }

    #[test]
    fn a_fit_is_run_by_a_command_and_truefit_by_truefit_check() {
        let fits = |gate: &str| {
            let mut files = HAND_MADE.to_vec();
            files.retain(|(path, _)| *path != "gate.sh");
            files.push(("gate.sh", gate));
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Fit)
                .map(|drift| (drift.finding, drift.fix))
                .collect::<Vec<_>>()
        };
        // The skeleton's gate up to skeleton 22: `truefit contract` judges
        // the declared stand-ins only, so one never declared, and a promise
        // no test keeps, pass it.
        let contract = fits("#!/bin/sh\nslimfit check\ndocfit check\ntruefit contract\n");
        assert_eq!(contract.len(), 1, "{contract:?}");
        assert_eq!(
            contract[0].0,
            "gate.sh runs truefit, but not `truefit check`, its one step in a gate"
        );
        assert!(
            contract[0].1.starts_with(
                "replace gate.sh's `truefit contract` and any `truefit promise` with `truefit check`"
            ),
            "{}",
            contract[0].1
        );
        // The fix names the guard before it, its oldest truefit `TRUEFIT`,
        // and the topic that prints its lines.
        assert!(
            contract[0].1.contains(&format!(
                "a check that `truefit --version` is {} or newer",
                crate::TRUEFIT
            )) && contract[0].1.contains("`agent-cli help gate`"),
            "{}",
            contract[0].1
        );
        assert_eq!(
            fits("#!/bin/sh\nslimfit check\ndocfit check\ntruefit contract\ntruefit promise\ntruefit model\n").len(),
            1
        );
        // A fit named only in a comment is not run.
        let commented = fits(
            "#!/bin/sh\n# slimfit check runs elsewhere\ndocfit check\n  # truefit check, one day\n",
        );
        assert_eq!(
            commented
                .iter()
                .map(|(finding, _)| finding.as_str())
                .collect::<Vec<_>>(),
            [
                "gate.sh does not run slimfit",
                "gate.sh does not run truefit"
            ]
        );
        for gate in [
            "#!/bin/sh\nslimfit check\ndocfit check\ntruefit check\n",
            "#!/bin/sh\nslimfit check\ndocfit check\n./target/debug/truefit check\ntruefit model >/dev/null\n",
        ] {
            assert_eq!(fits(gate), [], "{gate}");
        }
    }

    /// A hand-made gate's guard keeps its floor where agent-cli cannot
    /// raise it: one older than `TRUEFIT` is a finding naming the floor to
    /// write; the guard `help gate` gives, a newer floor, or no guard is
    /// none.
    #[test]
    fn a_hand_made_gate_s_truefit_guard_older_than_truefit_is_a_finding() {
        use crate::TRUEFIT;
        let fits = |gate: &str| {
            let mut files = HAND_MADE.to_vec();
            files.retain(|(path, _)| *path != "gate.sh");
            files.push(("gate.sh", gate));
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Fit)
                .map(|drift| (drift.finding, drift.fix, drift.files))
                .collect::<Vec<_>>()
        };
        let gate = |guard: &str| {
            format!("#!/bin/sh\nslimfit check\ndocfit check\n{guard}\ntruefit check\n")
        };
        let current = crate::truefit_guard();
        assert!(
            current.contains(&format!("printf '%s\\n' {} \"$truefit_has\"", TRUEFIT)),
            "{current}"
        );
        let stale = current.replace(TRUEFIT, "0.1.43");
        let found = fits(&gate(&stale));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].0,
            format!(
                "gate.sh's guard before `truefit check` lets truefit 0.1.43 pass, older than {TRUEFIT}, the oldest whose `truefit check` this agent-cli asks for"
            )
        );
        assert!(
            found[0].1.contains(&format!("floor {TRUEFIT}"))
                && found[0].1.contains("`agent-cli help gate`"),
            "{}",
            found[0].1
        );
        assert_eq!(found[0].2, ["gate.sh"]);
        // Compared as numbers, not text: 0.1.9 is older than 0.1.44.
        assert_eq!(fits(&gate(&current.replace(TRUEFIT, "0.1.9"))).len(), 1);
        for fine in [
            current.clone(),
            current.replace(TRUEFIT, "0.2.0"),
            String::from("# no guard"),
        ] {
            assert_eq!(fits(&gate(&fine)), [], "{fine}");
        }
    }

    #[test]
    fn a_tool_made_by_hand_is_named_by_its_binary_not_its_pure_crate() {
        let named = |files: &[(&str, &str)]| {
            let drifts = doctor(&Written(&tree(files)), &Pins::current(), &Lacking);
            let fix = |rule| {
                drifts
                    .iter()
                    .find(|drift| drift.rule == rule)
                    .map(|drift| (drift.fix.clone(), drift.files.clone()))
                    .unwrap()
            };
            (fix(Rule::Record).0, fix(Rule::Skill).1)
        };
        let workspace = "[workspace]\nmembers = [\"crates/x-core\", \"crates/x\"]\n";
        let core = "[package]\nname = \"x-core\"\n[package.metadata.flux]\n";
        let by_bin = [
            ("Cargo.toml", workspace),
            ("crates/x-core/Cargo.toml", core),
            (
                "crates/x/Cargo.toml",
                "[package]\nname = \"x-cli\"\n\n[[bin]]\nname = \"x\"\npath = \"src/main.rs\"\n",
            ),
            ("crates/x/src/main.rs", "fn main() {}\n"),
        ];
        let (record, skill) = named(&by_bin);
        assert!(record.contains("`name = \"x\"`"), "{record}");
        assert_eq!(skill, ["skills/x/SKILL.md"]);
        // Without `[[bin]]`, the package that has `src/main.rs`.
        let by_main = [
            ("Cargo.toml", workspace),
            ("crates/x-core/Cargo.toml", core),
            ("crates/x/Cargo.toml", "[package]\nname = \"x\"\n"),
            ("crates/x/src/main.rs", "fn main() {}\n"),
        ];
        let (record, skill) = named(&by_main);
        assert!(record.contains("`name = \"x\"`"), "{record}");
        assert_eq!(skill, ["skills/x/SKILL.md"]);
        // One binary package is the tool's, whether or not its name
        // prefixes the pure crates'.
        let mut lone = by_main;
        lone[1].1 = "[package]\nname = \"y-core\"\n[package.metadata.flux]\n";
        let (record, skill) = named(&lone);
        assert!(record.contains("`name = \"x\"`"), "{record}");
        assert_eq!(skill, ["skills/x/SKILL.md"]);
        // Two binary packages, `x-app` first by path: the one whose name
        // prefixes the pure crates' names.
        let workspace =
            "[workspace]\nmembers = [\"crates/app\", \"crates/cli\", \"crates/x-core\"]\n";
        let mut two = vec![
            ("Cargo.toml", workspace),
            ("crates/app/Cargo.toml", "[package]\nname = \"x-app\"\n"),
            ("crates/app/src/main.rs", "fn main() {}\n"),
            ("crates/cli/Cargo.toml", "[package]\nname = \"x\"\n"),
            ("crates/cli/src/main.rs", "fn main() {}\n"),
            ("crates/x-core/Cargo.toml", core),
        ];
        let (record, skill) = named(&two);
        assert!(record.contains("`name = \"x\"`"), "{record}");
        assert_eq!(skill, ["skills/x/SKILL.md"]);
        // When no binary package's name prefixes them, none is named: the
        // fix lists the candidates.
        two[5].1 = "[package]\nname = \"y-core\"\n[package.metadata.flux]\n";
        let (record, skill) = named(&two);
        assert!(
            record.contains("`name = \"<name>\"`, one of `x-app`, `x`"),
            "{record}"
        );
        assert_eq!(skill, ["skills/<name>/SKILL.md"]);
    }

    #[test]
    fn a_gate_that_pins_a_nightly_by_hand_is_drift_naming_the_toolchain_s() {
        let gate = |line: &str, toolchain: Option<&str>| {
            let gate = format!("#!/bin/sh\n{line}\nslimfit check\ntruefit\ndocfit\n");
            let mut files = HAND_MADE.to_vec();
            files.retain(|(path, _)| *path != "gate.sh");
            files.push(("gate.sh", &gate));
            let pins = Pins {
                toolchain: toolchain.map(String::from),
                ..Pins::current()
            };
            doctor(&Written(&tree(&files)), &pins, &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Nightly)
                .collect::<Vec<_>>()
        };
        let drifts = gate(
            "RUSTUP_TOOLCHAIN=nightly-2026-09-25",
            Some("nightly-2026-11-23"),
        );
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "gate.sh runs on nightly-2026-09-25, written in by hand, and the installed flux-toolchain names nightly-2026-11-23"
        );
        assert!(
            drifts[0]
                .fix
                .contains("`RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`"),
            "{}",
            drifts[0].fix
        );
        assert_eq!(drifts[0].files, ["gate.sh"]);
        let unread = gate("RUSTUP_TOOLCHAIN=nightly-2026-09-25", None);
        assert!(
            unread[0]
                .finding
                .ends_with("names none agent-cli could read")
        );
        assert!(gate("RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)", Some("n")).is_empty());
        assert!(gate("cargo test", Some("n")).is_empty());
    }

    /// Cargo takes a repository's URL with `.git` and without.
    #[test]
    fn a_manifest_pinning_agent_help_elsewhere_is_drift_by_either_url() {
        let pins = Pins {
            agent_cli: "a".repeat(40),
            ..Pins::current()
        };
        for url in [
            "https://github.com/sunfmin/agent-cli",
            "https://github.com/sunfmin/agent-cli.git",
        ] {
            let found = |rev: &str| {
                let root = format!("agent-help = {{ git = \"{url}\", rev = \"{rev}\" }}\n");
                doctor(&Written(&tree(&[("Cargo.toml", &root)])), &pins, &Lacking)
                    .into_iter()
                    .filter(|drift| drift.rule == Rule::Pin)
                    .map(|drift| drift.finding)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                found(&"6".repeat(40)),
                [format!(
                    "Cargo.toml pins agent-cli's crates to another commit than {}",
                    pins.agent_cli
                )],
                "{url}"
            );
            assert!(found(&pins.agent_cli).is_empty(), "{url}");
        }
    }

    /// A root `Cargo.toml` of the tool's own pinning Flux at another
    /// revision than the installed toolchain's is a `pin` drift: `upgrade`
    /// rewrites no manifest of the tool's own, so its fix is the rev to write.
    #[test]
    fn a_manifest_of_the_tool_s_own_pinning_flux_elsewhere_is_drift_naming_the_rev() {
        let at = |url: &str, rev: &str, toolchain: Option<&str>| {
            let root = format!(
                "[workspace]\nmembers = [\"crates/*\"]\n[workspace.dependencies]\nflux-rs = {{ git = \"{url}\", rev = \"{rev}\" }}\nflux-core = {{ git = \"{url}\", rev = \"{rev}\" }}\n"
            );
            let mut files = HAND_MADE.to_vec();
            files.retain(|(path, _)| *path != "Cargo.toml");
            files.push(("Cargo.toml", &root));
            let pins = Pins {
                flux: "a".repeat(40),
                toolchain: toolchain.map(String::from),
                ..Pins::current()
            };
            doctor(&Written(&tree(&files)), &pins, &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Pin)
                .collect::<Vec<_>>()
        };
        let flux = |rev: &str, toolchain: Option<&str>| {
            let drifts = at("https://github.com/flux-rs/flux.git", rev, toolchain);
            // Cargo takes the repository's URL without `.git` too.
            let bare = at("https://github.com/flux-rs/flux", rev, toolchain);
            assert_eq!(bare, drifts);
            drifts
        };
        let old = "6".repeat(40);
        let drifts = flux(&old, Some("nightly-2026-11-23"));
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            format!(
                "Cargo.toml pins Flux at {old}, and the installed flux-toolchain was built from {}, the revision verify.sh requires; agent-cli upgrade rewrites only a manifest headed as the skeleton's",
                "a".repeat(40)
            )
        );
        assert!(
            drifts[0]
                .fix
                .starts_with(&format!("write `rev = \"{}\"`", "a".repeat(40))),
            "{}",
            drifts[0].fix
        );
        assert!(drifts[0].fix.ends_with("`cargo update --workspace`"));
        assert_eq!(drifts[0].files, ["Cargo.toml"]);
        assert!(flux(&"a".repeat(40), Some("n")).is_empty());
        assert!(flux(&old, None).is_empty(), "no toolchain read");
    }

    /// A decision of the tool's own, refined as a tool refines one.
    const REFINED: &str = "#[flux_rs::sig(fn(done: bool, wanted: bool) -> Mark[done != wanted])]\npub fn mark(done: bool, wanted: bool) -> Mark {\n    todo!()\n}\n";

    #[test]
    fn a_pure_crate_that_refines_only_the_skeleton_s_decisions_is_drift() {
        let skeleton = super::skeleton_core();
        let core = |lib: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push(("verify.sh", "x"));
            files.push((
                "crates/todo-core/Cargo.toml",
                "[package]\nname = \"todo-core\"\n[package.metadata.flux]\n",
            ));
            files.push(("crates/todo-core/src/lib.rs", skeleton));
            files.push(("crates/todo-core/src/task.rs", lib));
            // A crate Flux does not check decides nothing of this rule.
            files.push(("crates/todo/Cargo.toml", "[package]\nname = \"todo\"\n"));
            files.push(("crates/todo/src/main.rs", "pub fn run() {}\n"));
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Refinement)
                .collect::<Vec<_>>()
        };
        let plain = "pub fn add(text: &str) -> Task {\n    todo!()\n}\npub const fn counts<'a>(done: &[bool]) {}\n";
        let drifts = core(plain);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "todo-core, a pure crate, refines none of the tool's own decisions: add, counts carry no refinement"
        );
        assert!(drifts[0].fix.contains("`agent-cli help flux`"));
        assert_eq!(drifts[0].files, ["crates/todo-core/src"]);
        // The skeleton's refinement written again is the tool's own.
        let again = super::refinements(skeleton).join("\n");
        assert!(core(&again).is_empty());
        assert!(core(&format!("{plain}{REFINED}")).is_empty());
        // `#[flux_rs::trusted]` exempts; it refines nothing.
        assert_eq!(core("#[flux_rs::trusted]\npub fn add() {}\n").len(), 1);
        // An attribute Flux's import brings in refines as the path does.
        let imported = "use flux_rs::attrs::*;\n#[spec(fn(u32[@n]) -> u32{v: v <= n})]\npub fn cap(n: u32) -> u32 {\n    n\n}\n";
        assert!(core(imported).is_empty());
        // The same attribute with no import of Flux's is no refinement.
        assert_eq!(core(&imported["use flux_rs::attrs::*;\n".len()..]).len(), 1);
        // The skeleton's refinements imported are still the skeleton's.
        let bare = skeleton.replace("#[flux_rs::", "#[");
        assert_eq!(
            super::refinements(&format!("use flux_rs::*;\n{bare}")),
            super::refinements(skeleton)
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

    /// A `[[taken]]` naming a file of the repository and a skeleton up to
    /// this one is no drift; one naming no file, no skeleton or a newer one
    /// is, naming the record; a `[[departure]]` of `taken` silences none.
    #[test]
    fn a_taken_record_names_a_file_here_and_a_skeleton_up_to_this_one() {
        let recording = |record: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push(("agent-cli.toml", record));
            let drifts = doctor(&Written(&tree(&files)), &Pins::current(), &Lacking);
            drifts
                .into_iter()
                .filter(|d| d.rule == Rule::Taken)
                .map(|d| (d.finding, d.files))
                .collect::<Vec<_>>()
        };
        let taken = |file: &str, skeleton: &str| {
            format!("release = false\n[[taken]]\nfile = \"{file}\"\n{skeleton}")
        };
        let now = crate::VERSION;
        assert_eq!(
            recording(&taken("gate.sh", &format!("skeleton = {now}\n"))),
            []
        );
        let record = vec![String::from(crate::record::PATH)];
        assert_eq!(
            recording(&taken("nope.sh", &format!("skeleton = {now}\n"))),
            [(
                String::from("the `[[taken]]` of `nope.sh` names no file here"),
                record.clone()
            )]
        );
        assert_eq!(
            recording(&taken("gate.sh", "")),
            [(
                String::from("the `[[taken]]` of `gate.sh` names no `skeleton`"),
                record.clone()
            )]
        );
        let newer = now + 1;
        assert_eq!(
            recording(&taken("gate.sh", &format!("skeleton = {newer}\n"))),
            [(
                format!(
                    "the `[[taken]]` of `gate.sh` names skeleton {newer}, and this agent-cli writes {now}"
                ),
                record
            )]
        );
        let departed = format!(
            "{}[[departure]]\nrule = \"taken\"\nadr = \"gate.sh\"\n",
            taken("nope.sh", "")
        );
        assert_eq!(recording(&departed).len(), 1);
    }

    /// The crates of a tool whose binary crate also holds its effect code,
    /// as one made by hand: a pure core, and one crate with a one-line
    /// `main.rs`, its library opening the store.
    const ONE_CRATE: [(&str, &str); 7] = [
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/usales-core\", \"crates/usales\"]\n",
        ),
        (
            "crates/usales-core/Cargo.toml",
            "[package]\nname = \"usales-core\"\n[package.metadata.flux]\n",
        ),
        ("crates/usales-core/src/lib.rs", "pub fn decide() {}\n"),
        (
            "crates/usales/Cargo.toml",
            "[package]\nname = \"usales\"\n\n[[bin]]\nname = \"usales\"\npath = \"src/main.rs\"\n\n[dependencies]\npostgres = { workspace = true, optional = true }\nrusqlite = { workspace = true, optional = true }\n",
        ),
        (
            "crates/usales/src/main.rs",
            "fn main() -> std::process::ExitCode {\n    usales::cli::main(std::env::args_os())\n}\n",
        ),
        ("crates/usales/src/lib.rs", ""),
        ("crates/usales/src/crm.rs", ""),
    ];

    fn crates_drift(files: &[(&str, &str)]) -> Vec<super::Drift> {
        doctor(&Written(&tree(files)), &Pins::current(), &Lacking)
            .into_iter()
            .filter(|drift| drift.rule == Rule::Crates)
            .collect()
    }

    #[test]
    fn of_two_binary_crates_the_crates_finding_names_the_tools() {
        // `x-app` comes first by path; `x` prefixes the pure crate's name.
        let mut two = vec![
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/app\", \"crates/cli\", \"crates/x-core\"]\n",
            ),
            ("crates/app/Cargo.toml", "[package]\nname = \"x-app\"\n"),
            ("crates/app/src/main.rs", "fn main() {}\n"),
            ("crates/cli/Cargo.toml", "[package]\nname = \"x\"\n"),
            ("crates/cli/src/main.rs", "fn main() {}\n"),
            ("crates/cli/src/lib.rs", ""),
            (
                "crates/x-core/Cargo.toml",
                "[package]\nname = \"x-core\"\n[package.metadata.flux]\n",
            ),
        ];
        let drifts = crates_drift(&two);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "x, the binary crate, holds the effect code: no library crate apart from it and the pure ones holds `handle`"
        );
        assert!(
            drifts[0].fix.contains("what of x reads"),
            "{}",
            drifts[0].fix
        );
        assert_eq!(drifts[0].files, ["crates/cli", "crates/x-service"]);
        // When neither prefixes the pure crates' names, none is named alone.
        two[6].1 = "[package]\nname = \"y-core\"\n[package.metadata.flux]\n";
        let drifts = crates_drift(&two);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "the binary crates x-app, x hold the effect code: no library crate apart from them and the pure ones holds `handle`"
        );
        assert_eq!(
            drifts[0].files,
            ["crates/app", "crates/cli", "crates/<name>-service"]
        );
    }

    #[test]
    fn a_binary_crate_that_holds_the_effect_code_is_drift_unless_departed() {
        let drifts = crates_drift(&ONE_CRATE);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "usales, the binary crate, holds the effect code: no library crate apart from it and the pure ones holds `handle`"
        );
        assert!(
            drifts[0].fix.contains("crates/usales-service"),
            "{}",
            drifts[0].fix
        );
        assert!(
            drifts[0].fix.contains("rusqlite, postgres"),
            "{}",
            drifts[0].fix
        );
        assert!(drifts[0].fix.contains("`agent-cli help crates`"));
        assert_eq!(drifts[0].files, ["crates/usales", "crates/usales-service"]);
        let mut split = ONE_CRATE.to_vec();
        split.push((
            "crates/usales-service/Cargo.toml",
            "[package]\nname = \"usales-service\"\n",
        ));
        split.push(("crates/usales-service/src/lib.rs", ""));
        assert!(
            crates_drift(&split).is_empty(),
            "{:?}",
            crates_drift(&split)
        );
        // A `main.rs` that holds modules of its own holds more than a call.
        let mut fat = split.clone();
        fat.retain(|(path, _)| *path != "crates/usales/src/main.rs");
        fat.push((
            "crates/usales/src/main.rs",
            "mod crm;\nfn main() {\n    crm::open();\n}\n",
        ));
        let drifts = crates_drift(&fat);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "crates/usales/src/main.rs does more than call into a library: it declares modules or more than `main`"
        );
        // Two effect library crates: which holds `handle` is not one place.
        let mut two = split;
        two.extend([
            ("crates/b/Cargo.toml", "[package]\nname = \"b\"\n"),
            ("crates/b/src/lib.rs", ""),
        ]);
        let drifts = crates_drift(&two);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert!(
            drifts[0].finding.contains("2 effect library crates"),
            "{}",
            drifts[0].finding
        );
        // Declared with its decision, it is no drift.
        let mut departed = ONE_CRATE.to_vec();
        departed.push((
            "agent-cli.toml",
            "name = \"usales\"\nrelease = false\n[[departure]]\nrule = \"crates\"\nadr = \"docs/adr/0001-one-crate.md\"\n",
        ));
        departed.push(("docs/adr/0001-one-crate.md", "x"));
        assert!(crates_drift(&departed).is_empty());
    }

    /// A tool shaped as usales, made by hand and served: its `Request` an
    /// untyped map in the binary crate, turned back into a command line
    /// clap parses again, which `Operated` parses once more; no `handle`.
    const MAP_REQUEST: [(&str, &str); 8] = [
        (
            "agent-cli.toml",
            "name = \"usales\"\nwith = [\"postgres\", \"serve\", \"operators\"]\nrelease = false\n",
        ),
        (
            "crates/usales-core/Cargo.toml",
            "[package]\nname = \"usales-core\"\n[package.metadata.flux]\n",
        ),
        ("crates/usales-core/src/lib.rs", "pub fn decide() {}\n"),
        ("crates/usales/Cargo.toml", "[package]\nname = \"usales\"\n"),
        (
            "crates/usales/src/main.rs",
            "fn main() -> std::process::ExitCode {\n    usales::cli::main(std::env::args_os())\n}\n",
        ),
        ("crates/usales/src/lib.rs", "pub mod api;\npub mod cli;\n"),
        (
            "crates/usales/src/api.rs",
            "/// A command as data.\n#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]\n#[serde(transparent)]\npub struct Request(Map<String, Value>);\n",
        ),
        (
            "crates/usales/src/cli.rs",
            "fn parse(request: &api::Request, tree: &clap::Command) -> Result<Command, Fault> {\n    let line = request.line(tree)?;\n    tree.clone()\n        .try_get_matches_from(line)\n        .map_err(bad)\n}\n\nimpl Operated for api::Request {\n    fn needs(&self) -> Needs {\n        parse(self, &tree()).map_or(Needs::read(ROLES[0]), |command| needs(&command))\n    }\n}\n\npub fn main(args: impl IntoIterator<Item = OsString>) -> ExitCode {\n    let matches = tree().try_get_matches_from(args);\n    todo!()\n}\n",
        ),
    ];

    fn handle_drift(files: &[(&str, &str)]) -> Vec<super::Drift> {
        doctor(&Written(&tree(files)), &Pins::current(), &Lacking)
            .into_iter()
            .filter(|drift| drift.rule == Rule::Handle)
            .collect()
    }

    #[test]
    fn a_request_untyped_or_outside_a_pure_crate_is_drift_unless_departed() {
        let drifts = handle_drift(&MAP_REQUEST);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        let finding = &drifts[0].finding;
        for part in [
            "no pure crate defines a `Request` with serde derives",
            "no `fn handle(` takes the `Request`",
            "crates/usales/src/api.rs: `Request` wraps an untyped JSON map or value",
            "crates/usales/src/cli.rs builds a command line from a request",
            "crates/usales/src/cli.rs: `impl Operated for api::Request` names no pure crate's `Request`",
        ] {
            assert!(finding.contains(part), "{part}: {finding}");
        }
        assert!(drifts[0].fix.contains("`agent-cli help handle`"));
        assert_eq!(
            drifts[0].files,
            [
                "crates/usales-core/src",
                "crates/usales/src/api.rs",
                "crates/usales/src/cli.rs"
            ]
        );
        let task = &tasks(&drifts)[0];
        assert_eq!(task.kind, "drift-handle");
        assert!(
            task.steps.contains("`agent-cli help handle`"),
            "{}",
            task.steps
        );
        // Unserved and unoperated, only the typed `Request` and `handle` are asked.
        let mut plain = MAP_REQUEST.to_vec();
        plain[0].1 = "name = \"usales\"\nwith = [\"postgres\"]\nrelease = false\n";
        let drifts = handle_drift(&plain);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "no pure crate defines a `Request` with serde derives; no `fn handle(` takes the `Request`"
        );
        // Typed in the pure crate, taken by `handle`, operated there: none.
        let mut typed: Vec<_> = MAP_REQUEST
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".rs") || path.ends_with("main.rs"))
            .collect();
        typed.push((
            "crates/usales-core/src/lib.rs",
            "#[derive(Clone, Debug, Serialize, Deserialize)]\n#[serde(tag = \"command\")]\npub enum Request {\n    Doctor,\n}\n\nimpl Operated for Request {\n    fn needs(&self) -> Needs { todo!() }\n}\n",
        ));
        typed.push((
            "crates/usales/src/lib.rs",
            "use usales_core::{Answer, Request};\n\npub fn handle(\n    process: &Process,\n    request: Request,\n    events: &mut Events<'_>,\n) -> Answer {\n    todo!()\n}\n",
        ));
        assert!(
            handle_drift(&typed).is_empty(),
            "{:?}",
            handle_drift(&typed)
        );
        // A `handle` taking a `Request` its own file defines (an HTTP
        // request, a link's) answers no command, whatever the pure crate defines.
        let mut own = typed.clone();
        own.pop();
        own.push((
            "crates/usales/src/lib.rs",
            "pub struct Request<'a> {\n    path: &'a str,\n}\n\npub fn handle(&mut self, request: &Request, now: SystemTime) -> Response {\n    todo!()\n}\n",
        ));
        let drifts = handle_drift(&own);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(drifts[0].finding, "no `fn handle(` takes the `Request`");
        // Brought in by a `use` from a crate that is not pure (an HTTP
        // library's), it answers no command either.
        own.pop();
        own.push((
            "crates/usales/src/lib.rs",
            "use tiny_http::Request;\n\npub fn handle(request: Request) -> Response {\n    todo!()\n}\n",
        ));
        let drifts = handle_drift(&own);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(drifts[0].finding, "no `fn handle(` takes the `Request`");
        // Named by its path from the pure crate, it is the `Request`.
        own.pop();
        own.push((
            "crates/usales/src/lib.rs",
            "pub fn handle(request: usales_core::Request) -> Answer {\n    todo!()\n}\n",
        ));
        assert!(handle_drift(&own).is_empty(), "{:?}", handle_drift(&own));
        // Declared with its decision, it is no drift.
        let mut departed = MAP_REQUEST.to_vec();
        departed[0].1 = "name = \"usales\"\nwith = [\"postgres\", \"serve\", \"operators\"]\nrelease = false\n[[departure]]\nrule = \"handle\"\nadr = \"docs/adr/0001-map.md\"\n";
        departed.push(("docs/adr/0001-map.md", "x"));
        assert!(handle_drift(&departed).is_empty());
    }

    /// Only a type named exactly `Request` and deriving `Deserialize` is
    /// the typed `Request`.
    #[test]
    fn a_typed_request_is_named_request_and_derives_deserialize() {
        use super::typed_request;
        let derive = "#[derive(Deserialize)]\n";
        assert!(typed_request(&format!("{derive}pub enum Request {{}}")));
        assert!(typed_request(&format!("{derive}pub struct Request;")));
        // A longer name is another type.
        for longer in ["RequestBuilder", "Request_Internal", "Request2"] {
            assert!(
                !typed_request(&format!("{derive}pub struct {longer};")),
                "{longer}"
            );
        }
        // Named `Request` without `Deserialize`, it is untyped.
        assert!(!typed_request("#[derive(Serialize)]\npub struct Request;"));
        assert!(!typed_request("pub enum Request {}"));
    }

    /// What `new` writes, on every store and with each set of capabilities,
    /// keeps the rules `state` (its writes answer `undo` and take
    /// `--dry-run`), `handle` and `crates`.
    #[test]
    fn the_skeleton_new_writes_keeps_the_state_handle_and_crates_rules() {
        for with in [
            &[][..],
            &["db"],
            &["db", "serve", "jobs", "stream", "support"],
            &[
                "postgres",
                "serve",
                "jobs",
                "stream",
                "session",
                "operators",
                "support",
            ],
        ] {
            let with: Vec<String> = with.iter().map(|it| String::from(*it)).collect();
            let made = crate::plan(
                crate::DEMO,
                &with,
                true,
                "demo",
                crate::Target::Missing,
                &crate::Home::Own,
                &Pins::current(),
            )
            .unwrap();
            let drifts = doctor(&Written(&made.files), &Pins::current(), &Lacking);
            for rule in [Rule::State, Rule::Handle, Rule::Crates] {
                let broken: Vec<_> = drifts.iter().filter(|drift| drift.rule == rule).collect();
                assert!(broken.is_empty(), "{rule:?}, {with:?}: {broken:?}");
            }
        }
    }

    #[test]
    fn json_parsed_from_stdin_but_through_the_reader_is_drift_unless_departed() {
        let reading = |main: &str, record: Option<&str>| {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/Cargo.toml", "[package]\nname = \"tool\"\n"));
            files.push(("crates/tool/src/main.rs", main));
            // A test may build its input as it likes.
            files.push((
                "crates/tool/tests/binary.rs",
                "let x = serde_json::from_reader(std::io::stdin());\n",
            ));
            files.push(("docs/adr/0002-raw-stdin.md", "x"));
            if let Some(record) = record {
                files.push(("agent-cli.toml", record));
            }
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Compose)
                .collect::<Vec<_>>()
        };
        let raw = "fn main() {\n    let moved: Moved = serde_json::from_reader(std::io::stdin()).unwrap();\n}\n";
        let drifts = reading(raw, None);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "crates/tool/src/main.rs parses JSON from stdin, not through agent_cli_runtime::input"
        );
        assert!(drifts[0].fix.contains("`agent-cli help compose`"));
        assert_eq!(drifts[0].files, ["crates/tool/src/main.rs"]);
        // Read whole first, then parsed: the same.
        let two_steps = "fn main() {\n    let text = std::io::read_to_string(io::stdin().lock())?;\n    let moved: Moved = serde_json::from_str(&text)?;\n}\n";
        assert_eq!(reading(two_steps, None).len(), 1);
        let departed = "release = false\n[[departure]]\nrule = \"compose\"\nadr = \"docs/adr/0002-raw-stdin.md\"\n";
        assert!(reading(raw, Some(departed)).is_empty());
        // Through the reader, or JSON from elsewhere beside a stream on stdin.
        let through =
            "fn main() {\n    let moved = agent_cli_runtime::input::read::<Moved>(\"-\");\n}\n";
        assert!(reading(through, None).is_empty());
        let elsewhere = "fn main() {\n    let input = &mut io::stdin().lock();\n    let config: Config = serde_json::from_str(&file)?;\n}\n#[cfg(test)]\nmod tests {\n    fn t() { serde_json::from_reader(std::io::stdin()); }\n}\n";
        assert!(reading(elsewhere, None).is_empty());
        // The word in a comment or a string literal is no read of stdin: a
        // doc comment above a binding, a block comment and a message.
        let doc = "/// With stdin not a terminal, it reads its prompt there.\nconst HEADLESS: &[&str] = &[\"--print\"];\n\nfn main() {\n    let out = run(HEADLESS);\n    let answer: Answer = serde_json::from_str(out.trim())?;\n}\n";
        assert!(reading(doc, None).is_empty(), "{:?}", reading(doc, None));
        let block = "/* stdin; it = read */\nfn main() {\n    let it: Answer = serde_json::from_str(&file)?;\n}\n";
        assert!(reading(block, None).is_empty());
        let message = "fn piped(input: &str) {\n    let none = |e| Refusal::new(code, format!(\"stdin holds no answer ({e}): {{ x; }}\"));\n    let taken: Taken = serde_json::from_str(input).map_err(none)?;\n}\n";
        assert!(reading(message, None).is_empty());
        // A child's stdin, nulled or piped and written, is no read of this
        // process's stdin: the child's stdout parsed is no drift.
        let nulled = "fn list() -> Result<Value> {\n    let output = Command::new(\"xcrun\")\n        .stdin(Stdio::null())\n        .output()?;\n    let v: Value = serde_json::from_slice(&output.stdout)?;\n}\n";
        assert!(
            reading(nulled, None).is_empty(),
            "{:?}",
            reading(nulled, None)
        );
        let piped = "fn plist(xml: &[u8]) -> Result<Value> {\n    let mut child = Command::new(\"plutil\").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;\n    let mut stdin = child.stdin.take().unwrap();\n    stdin.write_all(xml)?;\n    let output = child.wait_with_output()?;\n    let v: Value = serde_json::from_slice(&output.stdout)?;\n}\n";
        assert!(
            reading(piped, None).is_empty(),
            "{:?}",
            reading(piped, None)
        );
        // A function of the tool's whose name ends in `stdin` is no call of
        // `stdin()`: its parse is no drift.
        for named in ["read_stdin", "mystdin"] {
            let call = format!(
                "fn take() -> Result<Value> {{\n    let v: Value = serde_json::from_str(&{named}()?)?;\n}}\n"
            );
            assert!(
                reading(&call, None).is_empty(),
                "{named}: {:?}",
                reading(&call, None)
            );
        }
    }

    #[test]
    fn a_source_running_a_remote_shell_or_copy_program_is_drift_unless_departed() {
        let running = |main: &str, record: Option<&str>| {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/Cargo.toml", "[package]\nname = \"tool\"\n"));
            files.push(("crates/tool/src/main.rs", main));
            // A test may drive another machine as it likes.
            files.push((
                "crates/tool/tests/remote.rs",
                "let ssh = Command::new(\"ssh\").arg(\"localhost\").status();\n",
            ));
            files.push(("docs/adr/0002-ssh.md", "x"));
            if let Some(record) = record {
                files.push(("agent-cli.toml", record));
            }
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::RemoteShell)
                .collect::<Vec<_>>()
        };
        let ssh = "use std::process::Command;\n\nfn main() {\n    let moved = Command::new(\"ssh\").arg(host).status();\n}\n";
        let drifts = running(ssh, None);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "crates/tool/src/main.rs:4 runs `ssh`, a remote shell or copy program"
        );
        assert!(drifts[0].fix.contains("`agent-cli help compose`"));
        assert_eq!(drifts[0].files, ["crates/tool/src/main.rs"]);
        // A program name passed to a runner, by path or in a list: the same,
        // each line its own.
        let runner = "fn main() {\n    program::run(\"/usr/bin/rsync\", &args);\n    run(&[ \"scp\", from, to]);\n}\n";
        let found: Vec<_> = running(runner, None)
            .into_iter()
            .map(|drift| drift.finding)
            .collect();
        assert_eq!(
            found,
            [
                "crates/tool/src/main.rs:2 runs `rsync`, a remote shell or copy program",
                "crates/tool/src/main.rs:3 runs `scp`, a remote shell or copy program",
            ]
        );
        let departed = "release = false\n[[departure]]\nrule = \"remote_shell\"\nadr = \"docs/adr/0002-ssh.md\"\n";
        assert!(running(ssh, Some(departed)).is_empty());
        // A comment, a test module, a word that is no program run, and HTTP
        // to a service's API are none.
        let none = "// Command::new(\"ssh\") is the caller's.\nfn main() {\n    const REMOTE: [&str; 1] = [\"ssh\"];\n    let url = format!(\"ssh://{host}\");\n    let scheme = \"ssh\";\n    client.get(\"https://api.example.com\");\n}\n#[cfg(test)]\nmod tests {\n    fn t() { Command::new(\"ssh\"); }\n}\n";
        assert!(running(none, None).is_empty());
    }

    #[test]
    fn a_tool_that_answers_changed_without_undo_or_dry_run_is_drift_unless_departed() {
        let writing = |core: &str, main: &str, record: Option<&str>| {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool-core/src/lib.rs", core));
            files.push(("crates/tool/src/main.rs", main));
            // A test may answer what it likes.
            files.push((
                "crates/tool/tests/binary.rs",
                "struct Seen { changed: bool }\n",
            ));
            files.push(("docs/adr/0003-no-undo.md", "x"));
            if let Some(record) = record {
                files.push(("agent-cli.toml", record));
            }
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::State)
                .collect::<Vec<_>>()
        };
        let answer = "#[derive(Serialize)]\npub struct Moved {\n    pub changed: bool,\n}\n";
        let dry = "struct Cli {\n    #[command(flatten)]\n    dry_run: agent_help::DryRun,\n}\n";
        let drifts = writing(answer, dry, None);
        assert_eq!(drifts.len(), 1, "{drifts:?}");
        assert_eq!(
            drifts[0].finding,
            "`changed` is answered in crates/tool-core/src/lib.rs, and no source of the tool builds an `undo` or an `irreversible`"
        );
        assert!(drifts[0].fix.contains("`agent-cli help state`"));
        assert_eq!(drifts[0].files, ["crates/tool-core/src/lib.rs"]);
        // Without `--dry-run` too: two findings, each its own task.
        let json = "fn main() {\n    print(json!({\"changed\": true}));\n}\n";
        let found: Vec<_> = writing(answer, json, None)
            .into_iter()
            .map(|drift| drift.finding)
            .collect();
        assert_eq!(
            found,
            [
                "`changed` is answered in crates/tool-core/src/lib.rs, crates/tool/src/main.rs, and no source of the tool builds an `undo` or an `irreversible`",
                "`changed` is answered in crates/tool-core/src/lib.rs, crates/tool/src/main.rs, and no command takes `--dry-run`",
            ]
        );
        // An `undo` answered, or `irreversible` saying why there is none.
        let undone = format!("{answer}pub struct Undone {{ pub undo: Vec<String> }}\n");
        assert!(writing(&undone, dry, None).is_empty());
        let gone = "fn main() {\n    json!({\"changed\": true, \"undo\": null, \"irreversible\": why});\n    #[arg(long = \"dry-run\")]\n}\n";
        assert!(writing("", gone, None).is_empty());
        let departed = "release = false\n[[departure]]\nrule = \"state\"\nadr = \"docs/adr/0003-no-undo.md\"\n";
        assert!(writing(answer, dry, Some(departed)).is_empty());
        // A tool that only reads, a local `changed`, a comment and a test
        // module answer no `changed`.
        let reads = "// It answers `\"changed\": true`.\nfn main() {\n    let changed: bool = a != b;\n}\n#[cfg(test)]\nmod tests {\n    struct T { changed: bool }\n}\n";
        assert!(writing("", reads, None).is_empty());
        // A key after a test-only item is still read.
        let after = "#[cfg(test)]\nfn helper() { json!({\"changed\": true}); }\nfn main() {\n    json!({ \"changed\": true });\n}\n";
        assert_eq!(writing("", after, None).len(), 2);
        assert!(writing("", &after.replace("fn main", "#[cfg(test)]\nfn main"), None).is_empty());
        // A key `"changed"` whose value the source shows to be a number, a
        // count of commits that changed a file, is no write's answer.
        let counts = "fn main() {\n    json!({ \"share\": share, \"changed\": changes.len(), \"window\": 3 });\n    json!({\"changed\": 0});\n}\n";
        assert!(writing("", counts, None).is_empty());
        // A `"changed"` that is no key, an enum's text, is no write's answer.
        let text = "fn as_str(c: Change) -> &'static str {\n    match c {\n        Change::Changed => \"changed\",\n    }\n}\nfn parse(s: &str) -> Option<Change> {\n    match s {\n        \"changed\" => Some(Change::Changed),\n        _ => None,\n    }\n}\n";
        assert!(writing(text, "", None).is_empty());
        let bool = "fn main() {\n    json!({ \"changed\": changed });\n}\n";
        assert_eq!(writing("", bool, None).len(), 2);
        // A key `"changed"` whose value is a local the source binds to no
        // bool, the files of a role that changed, is no write's answer.
        let files = "fn tick() {\n    let changed = now.changed_from(&files);\n    told.push(json!({ \"changed\": changed, \"delivery\": d }));\n}\n";
        assert!(writing("", files, None).is_empty());
        // A local bound to a bool, a comparison or a negation, is one.
        for bound in [
            "let changed: bool = moved(at);",
            "let mut changed = a != b;",
            "let changed = true;",
            "let changed = !same;",
        ] {
            let source =
                format!("fn main() {{\n    {bound}\n    json!({{ \"changed\": changed }});\n}}\n");
            assert_eq!(writing("", &source, None).len(), 2, "{bound}");
        }
        // A local whose name holds `_` is a local too.
        let files = "fn tick() {\n    let changed_files = now.changed_from(&files);\n    json!({ \"changed\": changed_files });\n}\n";
        assert!(writing("", files, None).is_empty());
        // A value that is no bare name, though a pattern binds its words, is
        // not shown to be anything; nor is a local typed `bool` elsewhere.
        for source in [
            "fn main() {\n    let Some(changed) = seen.get(k) else { return };\n    json!({ \"changed\": Some(changed) });\n}\n",
            "fn moved(flag: bool) {}\nfn main() {\n    let flag = seen.get(k);\n    json!({ \"changed\": flag });\n}\n",
        ] {
            assert_eq!(writing("", source, None).len(), 2, "{source}");
        }
        // A key `"changed"` whose value is a field is no write's answer when
        // the tool's structs, of any crate, declare the field, none a bool.
        let field = "fn seen(w: &Waiting) {\n    json!({ \"changed\": w.new.changed, \"texts\": w.new.texts });\n}\n";
        for declared in [
            "pub struct New { pub changed: u64 }\n",
            "pub struct New {\n    #[field({u64[n] | n > 0})]\n    pub texts: u64,\n    #[serde(rename = \"c\", default)]\n    pub(crate) changed: u64,\n}\nfn set(changed: bool) {}\n",
        ] {
            assert!(writing(declared, field, None).is_empty(), "{declared}");
        }
        // One declared a bool, beside a number too, or by no struct, is one.
        for declared in [
            "pub struct New { pub changed: bool }\n",
            "pub struct New { pub changed: Option<bool> }\n",
            "pub struct Old { pub changed: u64 }\npub struct New { #[field({bool | true})] pub texts: u64, pub changed: bool }\n",
            "",
            "pub struct New { pub unchanged: u64, pub kind: changed::Kind }\n",
            "pub struct New;\nfn count(changed: u64) {}\n",
        ] {
            assert_eq!(writing(declared, field, None).len(), 2, "{declared}");
        }
        // Nor is an expression of such a field shown to be a number.
        let counted = "pub struct New { pub changed: u64 }\n";
        for compared in ["w.new.changed > 0", "old.changed != w.new.changed"] {
            let source = field.replace("w.new.changed", compared);
            assert_eq!(writing(counted, &source, None).len(), 2, "{compared}");
        }
    }

    /// A field `changed: bool` of a row, a struct the tool holds only as the
    /// element of another answer's `Vec`, says how the thing listed stands; a
    /// write answers `changed` itself.
    #[test]
    fn a_row_s_changed_is_no_write_s_answer() {
        let core = "crates/tool-core/src/alignment.rs";
        let named = |rows: &str, rest: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push((core, rows));
            files.push(("crates/tool-core/src/delivery.rs", rest));
            let drifts = doctor(&Written(&tree(&files)), &Pins::current(), &Lacking);
            let state = drifts.into_iter().find(|drift| drift.rule == Rule::State);
            state.map_or(Vec::new(), |drift| drift.files)
        };
        let row = "pub struct Standing {\n    pub path: String,\n    pub changed: bool,\n}\n";
        let list = "pub struct Pictures {\n    pub project: String,\n    pub pictures: Vec<Standing>,\n}\n";
        let read = format!("{list}{row}");
        let uses = "use alignment::Standing;\n#[sig(fn(&Standing) -> bool)]\nfn key(one: &Standing) -> bool { one.changed }\nfn all() -> Result<Vec<alignment::Standing>, Refusal> { Ok(vec![Standing { path, changed }]) }\nenum Answer { Alignment(alignment::Pictures) }\n";
        assert_eq!(named(&read, uses), [""; 0]);
        let variant = "enum Answer { Alignment { pictures: Vec<alignment::Standing> } }\n";
        assert_eq!(named(row, variant), [""; 0]);
        // A write's own answer is still found, alone, beside the read's row in
        // another file or in the same one.
        let write = "pub struct Redelivered {\n    pub review: i64,\n    pub changed: bool,\n}\n";
        let answered = "enum Answer { Redelivered(Redelivered) }\n";
        assert_eq!(
            named(&read, &format!("{write}{answered}")),
            ["crates/tool-core/src/delivery.rs"]
        );
        assert_eq!(named(&format!("{read}{write}"), answered), [core]);
        // So is a write that lists rows and answers `changed` beside them.
        let batch = list.replace("project: String", "changed: bool");
        assert_eq!(named(&format!("{batch}{row}"), ""), [core]);
        // A struct also answered alone, one no other answer lists, and one
        // whose name two structs share are not shown to be rows.
        for rest in [
            "enum Answer { Moved(alignment::Standing) }\n",
            "struct Answer(Standing);\n",
            "struct Answer { moved: Option<Standing> }\n",
            "fn moved() -> Result<Standing, Refusal> { todo() }\n",
            "pub struct Standing;\n",
        ] {
            assert_eq!(named(&read, rest), [core], "{rest}");
        }
        for rest in [
            "fn moved() -> Vec<Standing> { todo() }\n",
            "struct Other { rows: Vec<Standings>, own: Vec<NotStanding> }\n",
        ] {
            assert_eq!(named(row, rest), [core], "{rest}");
        }
        let nested = row.replace("path: String", "under: Vec<Standing>");
        assert_eq!(named(&nested, ""), [core]);
    }

    fn release_drift(files: &[File]) -> Vec<String> {
        doctor(&Written(files), &Pins::current(), &Lacking)
            .into_iter()
            .filter(|drift| drift.rule == Rule::Release)
            .map(|drift| format!("{}: {}", drift.files.join(","), drift.finding))
            .collect()
    }

    /// A tool made by hand, released, with `serve`: its release.sh and gate
    /// are its own.
    const RELEASED: [(&str, &str); 3] = [
        ("agent-cli.toml", "name = \"usales\"\nwith = [\"serve\"]\n"),
        (
            "packaging/release.sh",
            "#!/bin/sh\ncase \"${1:-}\" in\ncheck)\n    check ;;\n\"build\" | dist)\n    build \"$2\" ;;\nserves) serves \"$2\" ;;\n*) usage ;;\nesac\n",
        ),
        (
            "gate.sh",
            "#!/bin/sh\ncargo clippy\n./packaging/release.sh check >/dev/null\nslimfit check\n",
        ),
    ];

    #[test]
    fn a_release_sh_lacking_a_mode_or_a_gate_lacking_its_check_is_drift_unless_departed() {
        assert_eq!(release_drift(&tree(&RELEASED)), Vec::<String>::new());
        let with = |path: &str, text: &str| {
            let mut files = RELEASED.to_vec();
            files.retain(|(at, _)| *at != path);
            files.push((path, text));
            release_drift(&tree(&files))
        };
        // usales's: a release.sh that answers none of the modes.
        assert_eq!(
            with("packaging/release.sh", "#!/bin/sh\ncargo build --release\n"),
            [
                "packaging/release.sh: packaging/release.sh answers no mode `build`, `check`, `serves`"
            ]
        );
        let unchecked = "#!/bin/sh\ncase \"$1\" in\nbuild) b ;;\nserves) s ;;\nesac\n";
        assert_eq!(
            with("packaging/release.sh", unchecked),
            ["packaging/release.sh: packaging/release.sh answers no mode `check`"]
        );
        // A comment or a word followed by `)` is no arm.
        let unbuilt = "#!/bin/sh\n# build) is not here\ncase \"$1\" in\ncheck|serves) c ;;\nesac\necho \"build)\"\n";
        assert_eq!(
            with("packaging/release.sh", unbuilt),
            ["packaging/release.sh: packaging/release.sh answers no mode `build`"]
        );
        // dsh-usales-cli's: bare `cargo xwin` shares the host's clang-cl
        // link (wrappers with a cache of their own: `xwin`'s tests).
        let modes = RELEASED[1].1;
        assert_eq!(
            with(
                "packaging/release.sh",
                &format!("{modes}cargo xwin check --locked\n")
            ),
            [
                "packaging/release.sh: packaging/release.sh runs `cargo xwin` with the cache every tree on the host shares (no XWIN_CACHE_DIR of the tree's own), on line 10: whichever run's PATH finds a clang that fails as clang-cl breaks every tree's Windows C"
            ]
        );
        // `serves` is asked of a tool with `serve` alone.
        let mut served = RELEASED.to_vec();
        served[0].1 = "name = \"usales\"\nwith = []\n";
        served[1].1 = "case \"$1\" in\ncheck) c ;;\nbuild) b ;;\nesac\n";
        assert_eq!(release_drift(&tree(&served)), Vec::<String>::new());
        // The gate runs it, not a comment naming it.
        assert_eq!(
            with(
                "gate.sh",
                "#!/bin/sh\n# packaging/release.sh check is slow\ncargo clippy\nslimfit check\n"
            ),
            ["gate.sh: gate.sh runs no `packaging/release.sh check`"]
        );
        // docfit's: another mode whose name starts with `check` is not it.
        for other in ["check-tag v0.1.0", "checkout", "check_all;"] {
            assert_eq!(
                with(
                    "gate.sh",
                    &format!("#!/bin/sh\npackaging/release.sh {other}\nslimfit check\n")
                ),
                ["gate.sh: gate.sh runs no `packaging/release.sh check`"],
                "{other}"
            );
        }
        for ends in ["", " ", ";", " && x", "|x", "<x", "&"] {
            assert_eq!(
                with(
                    "gate.sh",
                    &format!("#!/bin/sh\npackaging/release.sh check{ends}\n")
                ),
                Vec::<String>::new(),
                "{ends}"
            );
        }
        // Not released: neither is asked.
        let mut bare = RELEASED.to_vec();
        bare[0].1 = "name = \"usales\"\nwith = [\"serve\"]\nrelease = false\n";
        bare[1].1 = "#!/bin/sh\n";
        bare[2].1 = "#!/bin/sh\nslimfit check\n";
        assert_eq!(release_drift(&tree(&bare)), Vec::<String>::new());
        bare[0].1 = "name = \"usales\"\nwith = [\"serve\"]\n[[departure]]\nrule = \"release\"\nadr = \"README.md\"\n";
        bare.push(("README.md", "# usales\n"));
        assert_eq!(release_drift(&tree(&bare)), Vec::<String>::new());
    }

    /// factorium's: a tool with a skill whose release.sh is its own, and
    /// lacks both, is asked to mark the formula an agent tool and to check
    /// the skill's `Use when`; one without a skill is asked for neither.
    #[test]
    fn a_hand_made_release_sh_of_a_tool_with_a_skill_marks_it_for_agents() {
        let script = |extra: &str| format!("{}{extra}", RELEASED[1].1);
        let drift = |script: &str, skill: bool| {
            let mut files = RELEASED.to_vec();
            files[1].1 = script;
            if skill {
                files.push((
                    "skills/usales/SKILL.md",
                    "---\ndescription: Use when x\n---\n",
                ));
            }
            release_drift(&tree(&files))
        };
        assert_eq!(
            drift(&script(""), true),
            [
                "packaging/release.sh: packaging/release.sh names no `# agent-when:` or `Use when`: it neither marks the formula an agent tool nor checks the skill's description"
            ]
        );
        let checked = script("case \"$WHEN\" in \"Use when\"*) ;; *) exit 1 ;; esac\n");
        assert_eq!(
            drift(&checked, true),
            [
                "packaging/release.sh: packaging/release.sh names no `# agent-when:`: it neither marks the formula an agent tool nor checks the skill's description"
            ]
        );
        let marked = format!(
            "{checked}formula=\"class U < Formula\n  # audience: agent\n  # agent-when: $WHEN\"\n"
        );
        assert_eq!(drift(&marked, true), Vec::<String>::new());
        assert_eq!(drift(&script(""), false), Vec::<String>::new());
    }

    /// sesame's: macOS released alone, its release.sh with no `check` and its
    /// gate running none; what else the rule asks is asked still.
    #[test]
    fn a_tool_released_for_macos_alone_is_asked_for_its_release_but_no_check() {
        let drift = |release: &str, script: Option<&str>| {
            let record = format!("name = \"sesame\"\nwith = [\"serve\"]\nrelease = {release}\n");
            let mut files = vec![
                ("agent-cli.toml", record.as_str()),
                ("gate.sh", "#!/bin/sh\npackaging/release.sh dry\n"),
            ];
            files.extend(script.map(|script| ("packaging/release.sh", script)));
            release_drift(&tree(&files))
        };
        let whole = "#!/bin/sh\ncase \"$1\" in\nbuild) build ;;\nserves) serves ;;\nesac\n";
        assert_eq!(drift("\"macos\"", Some(whole)), Vec::<String>::new());
        assert_eq!(
            drift("true", Some(whole)),
            [
                "packaging/release.sh: packaging/release.sh answers no mode `check`",
                "gate.sh: gate.sh runs no `packaging/release.sh check`"
            ]
        );
        assert_eq!(
            drift("\"macos\"", Some("#!/bin/sh\n")),
            ["packaging/release.sh: packaging/release.sh answers no mode `build`, `serves`"]
        );
        assert_eq!(
            drift("\"macos\"", None),
            [
                "packaging/release.sh: the release (packaging/release.sh, the CI workflow) is not written yet"
            ]
        );
    }

    /// The release.sh and gate.sh `new` writes keep the rule, as the
    /// skeleton's and once the tool makes them its own.
    #[test]
    fn the_skeleton_s_release_and_gate_keep_the_release_rule() {
        for with in [&[][..], &["db", "serve", "jobs", "stream", "support"]] {
            let with: Vec<String> = with.iter().map(|it| String::from(*it)).collect();
            let made = crate::plan(
                crate::DEMO,
                &with,
                true,
                "demo",
                crate::Target::Missing,
                &crate::Home::Own,
                &Pins::current(),
            )
            .unwrap();
            let mut files = made.files;
            assert_eq!(release_drift(&files), Vec::<String>::new(), "{with:?}");
            // The tool's own release.sh is checked beside the skeleton's
            // other files, which stay generated.
            let mut mixed = files.clone();
            for file in &mut mixed {
                if file.path == RELEASE {
                    file.contents = String::from("#!/bin/sh\ncargo build --release\n");
                }
            }
            let mut expected = vec![String::from(
                "packaging/release.sh: packaging/release.sh answers no mode `build`, `check`",
            )];
            if with.iter().any(|it| it == "serve") {
                expected[0].push_str(", `serves`");
            }
            expected.push(String::from(
                "packaging/release.sh: packaging/release.sh names no `# agent-when:` or `Use when`: it neither marks the formula an agent tool nor checks the skill's description",
            ));
            assert_eq!(release_drift(&mixed), expected, "{with:?}, mixed");
            for file in &mut files {
                if file.path == "gate.sh" || file.path == RELEASE {
                    let (state, body) = generated::state(&file.contents);
                    assert_eq!(state, generated::State::Skeleton, "{}", file.path);
                    file.contents = body;
                }
            }
            assert_eq!(
                release_drift(&files),
                Vec::<String>::new(),
                "{with:?}, owned"
            );
        }
    }

    /// A gate.sh the tool owns is asked for `truefit check` though the
    /// skeleton's other files stay generated: only a gate.sh still the
    /// skeleton's is left to `upgrade`.
    #[test]
    fn a_tool_s_own_gate_beside_generated_files_is_asked_for_truefit_check() {
        let made = crate::plan(
            crate::DEMO,
            &[],
            true,
            "demo",
            crate::Target::Missing,
            &crate::Home::Own,
            &Pins::current(),
        )
        .unwrap();
        let mut files = made.files;
        for file in &mut files {
            if file.path == "gate.sh" {
                let (_, body) = generated::state(&file.contents);
                file.contents = body.replace("truefit check", "truefit contract");
            }
        }
        let fits: Vec<String> = doctor(&Written(&files), &Pins::current(), &Lacking)
            .into_iter()
            .filter(|drift| drift.rule == Rule::Fit)
            .map(|drift| drift.finding)
            .collect();
        assert_eq!(
            fits,
            ["gate.sh runs truefit, but not `truefit check`, its one step in a gate"]
        );
    }

    /// A tool that chose no `postgres` but whose manifest takes
    /// agent-cli-runtime's `cluster` runs `tests/postgres.sh` in its tests:
    /// the skeleton's, so a hand copy, unheaded, that is not what the pinned
    /// commit holds is drift naming it, and `upgrade` writes it headed.
    #[test]
    fn a_tool_taking_the_runtime_s_cluster_keeps_tests_postgres_sh_at_its_pin() {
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
        let ours = include_str!("../../../tests/postgres.sh");
        let root = made.files.iter().find(|f| f.path == "Cargo.toml").unwrap();
        let (_, body) = crate::generated::state(&root.contents);
        let agent_help = format!(
            "agent-help = {{ git = \"https://github.com/sunfmin/agent-cli\", rev = \"{}\" }}\n",
            pins.agent_cli
        );
        assert!(body.contains(&agent_help));
        // The tool's own root, taking the runtime for its tests' cluster
        // alone, as a tool on a database of another's does.
        let clustered = body.replace(
            &agent_help,
            &format!(
                "{agent_help}agent-cli-runtime = {{ git = \"https://github.com/sunfmin/agent-cli\", rev = \"{}\", default-features = false, features = [\"cluster\"] }}\n",
                pins.agent_cli
            ),
        );
        let with = |root: &str, script: Option<&str>| {
            let mut files: Vec<File> = made
                .files
                .iter()
                .filter(|f| f.path != "Cargo.toml")
                .cloned()
                .collect();
            files.extend(tree(&[("Cargo.toml", root)]));
            files.extend(script.map(|script| tree(&[("tests/postgres.sh", script)]).remove(0)));
            files
        };
        let on_script = |files: &[File]| -> Vec<super::Drift> {
            doctor(&Written(files), &pins, &Lacking)
                .into_iter()
                .filter(|drift| drift.files.iter().any(|f| f == "tests/postgres.sh"))
                .collect()
        };
        // A hand copy of an older script: drift, its fix `upgrade`.
        let older = ours.replacen("\n", "\n# an older line\n", 1);
        let copied = on_script(&with(&clustered, Some(&older)));
        assert_eq!(copied.len(), 1, "{copied:?}");
        assert_eq!(copied[0].rule, Rule::Skeleton);
        assert!(copied[0].fix.contains("agent-cli upgrade"), "{copied:?}");
        // A hand copy of the current one is still unheaded: nothing would keep
        // it at the next pin, so it is drift too.
        assert_eq!(on_script(&with(&clustered, Some(ours))).len(), 1);
        // None: missing.
        assert_eq!(on_script(&with(&clustered, None)).len(), 1);
        // `upgrade` writes it headed, as the skeleton's; then doctor is quiet.
        let tree_before = with(&clustered, Some(&older));
        let upgraded = crate::align::align(&Written(&tree_before), None, &pins, &Lacking).unwrap();
        let written = upgraded
            .files
            .iter()
            .find(|f| f.path == "tests/postgres.sh")
            .expect("upgrade writes tests/postgres.sh");
        assert!(written.executable);
        assert_eq!(
            written.contents,
            crate::generated::headed("tests/postgres.sh", ours)
        );
        assert!(on_script(&with(&clustered, Some(&written.contents))).is_empty());
        // A tool that takes no cluster keeps no such file: its own, unread.
        assert!(on_script(&with(&body, Some(&older))).is_empty());
    }

    /// A tool made by hand, no `skeleton` recorded, that keeps a file headed
    /// as the skeleton's, as `tests/postgres.sh` with `postgres` chosen, has
    /// it read against what its pins write: stale or edited is drift naming
    /// the file, its fix what `new` writes there; a missing file or one of
    /// its own is not. That `new`'s `--desc` is the binary crate's
    /// `description`, the sentence's home for a tool made by hand, else a
    /// placeholder, never the empty one `vet` refuses.
    #[test]
    fn a_tool_made_by_hand_keeps_its_headed_files_at_its_pin() {
        let pins = Pins::current();
        let ours = include_str!("../../../tests/postgres.sh");
        let older = ours.replacen("\n", "\n# an older line\n", 1);
        let root = format!(
            "[workspace]\nmembers = [\"crates/usales\"]\n\n[workspace.dependencies]\nagent-help = {{ git = \"https://github.com/sunfmin/agent-cli\", rev = \"{}\" }}\n",
            pins.agent_cli
        );
        let drifts = |script: Option<&str>, binary: &[(&str, &str)]| -> Vec<super::Drift> {
            let mut files = tree(&[
                (
                    "agent-cli.toml",
                    "name = \"usales\"\nwith = [\"postgres\", \"serve\", \"operators\"]\n",
                ),
                ("Cargo.toml", &root),
            ]);
            files.extend(tree(binary));
            files.extend(script.map(|script| tree(&[("tests/postgres.sh", script)]).remove(0)));
            doctor(&Written(&files), &pins, &Lacking)
                .into_iter()
                .filter(|drift| drift.files.iter().any(|f| f == "tests/postgres.sh"))
                .collect()
        };
        let on_script = |script: Option<&str>| drifts(script, &[]);
        let stale_script = crate::generated::headed("tests/postgres.sh", &older);
        let stale = on_script(Some(&stale_script));
        assert_eq!(stale.len(), 1, "{stale:?}");
        assert_eq!(stale[0].rule, Rule::Skeleton);
        assert!(
            stale[0]
                .fix
                .contains("agent-cli new usales --desc \"…\" --when \"…\" --with postgres,serve,operators --dir <scratch>"),
            "{stale:?}"
        );
        let described = drifts(
            Some(&stale_script),
            &[
                (
                    "crates/usales/Cargo.toml",
                    "[package]\nname = \"usales\"\nversion = \"0.1.0\"\ndescription = \"Reads and writes usales\"\n",
                ),
                ("crates/usales/src/main.rs", "fn main() {}\n"),
            ],
        );
        assert_eq!(described.len(), 1, "{described:?}");
        assert!(
            described[0]
                .fix
                .contains("agent-cli new usales --desc \"Reads and writes usales\" --when \"…\""),
            "{described:?}"
        );
        let edited = crate::generated::headed("tests/postgres.sh", ours).replacen(
            "set -",
            "# edited\nset -",
            1,
        );
        let edited = on_script(Some(&edited));
        assert_eq!(edited.len(), 1, "{edited:?}");
        assert_eq!(edited[0].rule, Rule::Edited);
        assert!(on_script(Some(&crate::generated::headed("tests/postgres.sh", ours))).is_empty());
        assert!(on_script(Some(&older)).is_empty());
        assert!(on_script(None).is_empty());
    }

    /// A tool of a skeleton newer than this agent-cli's is told only that:
    /// one `skeleton` finding on its record, naming both numbers, and none
    /// of the files an older skeleton's tool would be told it lacks.
    #[test]
    fn a_tool_of_a_newer_skeleton_is_told_only_that() {
        let (now, newer) = (crate::VERSION, crate::VERSION + 1);
        let record = format!("name = \"tool\"\nskeleton = {newer}\nwith = []\n");
        let mut files = HAND_MADE.to_vec();
        files.push(("agent-cli.toml", &record));
        let drifts = doctor(&Written(&tree(&files)), &Pins::current(), &Lacking);
        let skeleton: Vec<_> = drifts
            .iter()
            .filter(|d| d.rule == Rule::Skeleton)
            .map(|d| (d.finding.as_str(), d.files.clone()))
            .collect();
        let finding =
            format!("agent-cli.toml records skeleton {newer}; this agent-cli writes {now}");
        assert_eq!(
            skeleton,
            [(finding.as_str(), vec![String::from("agent-cli.toml")])]
        );
    }

    #[test]
    fn the_skeleton_s_drift_is_one_task_and_each_other_one_its_own() {
        let mut files = HAND_MADE.to_vec();
        files.push((
            "agent-cli.toml",
            "name = \"tool\"\nskeleton = 1\nwith = []\n",
        ));
        let drifts = doctor(&Written(&tree(&files)), &Pins::current(), &Lacking);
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
        assert!(skeleton >= 10, "each file missing: {drifts:?}");
        assert!(tasks[0].steps.starts_with("run `agent-cli upgrade`"));
        assert_eq!(
            tasks[2].accept,
            "`agent-cli doctor` answers no `fit` finding of these files"
        );
    }

    /// A crate is used by a path from it or a `use` of it, not by the same
    /// word in a comment or a string, inside a longer name, or after `::`.
    #[test]
    fn a_crate_is_used_by_a_path_or_a_use_of_it_in_code() {
        let used = |text: &str| super::uses(&crate::lexed::bare(text), "schemars");
        for text in [
            "#[cfg_attr(not(flux), derive(schemars::JsonSchema))]\n",
            "use schemars;\n",
            "use ::schemars;\n",
            "pub use schemars::JsonSchema;\n",
            "fn f() -> ::schemars::Schema {}\n",
        ] {
            assert!(used(text), "{text}");
        }
        for text in [
            "// schemars::JsonSchema\n",
            "let s = \"schemars::JsonSchema\";\n",
            "use my_schemars::X;\n",
            "use crate::schemars::X;\n",
            "fn schemars() {}\n",
            "reuse schemars;\n",
        ] {
            assert!(!used(text), "{text}");
        }
    }

    /// The drift `changes` of `files`: each finding and its fix.
    fn unlogged(files: &[File]) -> Vec<(String, String)> {
        doctor(&Written(files), &Pins::current(), &Lacking)
            .into_iter()
            .filter(|drift| drift.rule == Rule::Changes)
            .map(|drift| (drift.finding, drift.fix))
            .collect()
    }

    /// A source that mounts the `changes` command.
    const MOUNTED: &str = "pub enum Command {\n    Changes(ChangesCommand),\n}\n";

    #[test]
    fn a_write_of_a_tool_with_a_store_that_commits_without_appending_its_change_is_drift() {
        let writing = |main: &str, record: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/src/main.rs", main));
            files.push(("crates/tool/src/command.rs", MOUNTED));
            files.push(("agent-cli.toml", record));
            files.push(("docs/adr/0004-no-changes.md", "x"));
            unlogged(&tree(&files))
        };
        let stored = "name = \"tool\"\nwith = [\"db\"]\nrelease = false\n";
        let dropped = "fn add(store: &mut Store) -> Result<(), Refusal> {\n    let transaction = store.connection().transaction()?;\n    transaction.execute(\"INSERT INTO entry (text) VALUES (?1)\", [text])?;\n    transaction\n        .commit()?;\n    Ok(())\n}\n";
        let found = writing(dropped, stored);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].0,
            "crates/tool/src/main.rs:1: `add` commits a transaction of the store and appends no change"
        );
        assert!(
            found[0]
                .1
                .contains("transaction.append(&[changes::Edit::of")
        );
        assert!(found[0].1.contains("`agent-cli help database`"));
        // Appended in its transaction, before it commits: none.
        let appended = dropped.replace(
            "    transaction\n",
            "    transaction.append(&[Edit::of(\"entry\", id, None, Some(&entry))?])?;\n    transaction\n",
        );
        assert!(writing(&appended, stored).is_empty());
        // An identifier that ends in `fn` starts no function: the commit
        // after it is still in the function that appended.
        let named = appended.replace(
            "    transaction\n",
            "    let undo_fn = 1;\n    let undofn = 2;\n    transaction\n",
        );
        assert!(writing(&named, stored).is_empty());
        // An append made in a function of its crate that the committing one
        // calls, itself or through another such call, is its append.
        let helper = "fn add(store: &mut Store) -> Result<(), Refusal> {\n    let mut tx = store.connection().transaction()?;\n    record(&mut tx)?;\n    tx.commit()?;\n    Ok(())\n}\nfn record(tx: &mut Transaction) -> Result<(), Refusal> {\n    log(tx)\n}\nfn log(tx: &mut Transaction) -> Result<(), Refusal> {\n    tx.append(&edits)\n}\n";
        assert!(writing(helper, stored).is_empty());
        // A name that only ends in the helper's calls no helper.
        let unlike = helper.replace("    record(&mut tx)?;\n", "    unrecord(&mut tx)?;\n");
        assert_eq!(writing(&unlike, stored).len(), 1);
        // Through a path, from another source of the crate; a function of
        // another crate is not its helper.
        let import = "fn import(store: &mut Store) {\n    let mut tx = store.transaction()?;\n    store::record(&mut tx)?;\n    tx.commit()?;\n}\n";
        let mut files = HAND_MADE.to_vec();
        files.push(("crates/tool/src/main.rs", helper));
        files.push(("crates/tool/src/command.rs", MOUNTED));
        files.push(("crates/tool/src/sqlite.rs", import));
        files.push(("crates/other/src/lib.rs", import));
        files.push(("agent-cli.toml", stored));
        let found = unlogged(&tree(&files));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .0
                .starts_with("crates/other/src/lib.rs:1: `import`"),
            "{found:?}"
        );
        // Each function is read alone: one that appends hides no other.
        let both = format!("{appended}{}", dropped.replace("fn add", "fn remove"));
        let found = writing(&both, stored);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .0
                .starts_with("crates/tool/src/main.rs:9: `remove`")
        );
        // A commit in a string, a comment or a test is none.
        let none = "// transaction.commit()\nfn sql() -> &'static str {\n    \".commit()\"\n}\n#[cfg(test)]\nmod tests {\n    fn t() { tx.commit(); }\n}\n";
        assert!(writing(none, stored).is_empty());
        // A test-only item hides only itself: the write after it is read.
        let helper = "#[cfg(test)]\nfn helper(tx: Transaction) {\n    tx.commit()?;\n}\nfn write(tx: Transaction) {\n    tx.commit().map_err(failed)?;\n}\n";
        let found = writing(helper, stored);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].0.starts_with("crates/tool/src/main.rs:5: `write`"),
            "{found:?}"
        );
        // A method of the tool's own named `commit` is no transaction's: a
        // commit counts only when its failure is answered, `?` or `map_err`.
        let pin = "pub struct Target;\nimpl Target {\n    pub fn commit(&self) -> &str {\n        \"sha\"\n    }\n}\nfn moved(target: &Target, pin: &str) -> bool {\n    target.commit() != pin\n}\nfn bumps(git: &Git, to: &Target) -> Result<(), Refusal> {\n    git.landings(to.commit(), to\n        .commit())?;\n    Ok(())\n}\n";
        assert_eq!(writing(pin, stored), [], "{pin}");
        // A tool with no store commits no store's transaction; mounting
        // `changes` or opening the runtime's store gives it one, the driver
        // alone none.
        let mut files = HAND_MADE.to_vec();
        files.push(("crates/tool/src/main.rs", dropped));
        files.push(("agent-cli.toml", "name = \"tool\"\nrelease = false\n"));
        assert_eq!(unlogged(&tree(&files)), []);
        assert_eq!(
            writing(dropped, "name = \"tool\"\nrelease = false\n").len(),
            1
        );
        let opening = format!("use agent_cli_runtime::db::{{self, Store}};\n{dropped}");
        let mut files = HAND_MADE.to_vec();
        files.push((
            "crates/tool/Cargo.toml",
            "[dependencies]\nrusqlite = { version = \"0.37\" }\n",
        ));
        files.push(("crates/tool/src/main.rs", &opening));
        files.push(("crates/tool/src/command.rs", MOUNTED));
        assert_eq!(unlogged(&tree(&files)).len(), 1);
        let departed = format!(
            "{stored}[[departure]]\nrule = \"changes\"\nadr = \"docs/adr/0004-no-changes.md\"\n"
        );
        assert!(writing(dropped, &departed).is_empty());
        // A store with no `changes` command mounted: that drift first, each
        // write's fix pointing at it, and `next` one task of them all.
        let twice = format!("{dropped}{}", dropped.replace("fn add", "fn remove"));
        let mounting = |mount: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/src/main.rs", &twice));
            files.push(("crates/tool/src/command.rs", mount));
            files.push(("agent-cli.toml", stored));
            doctor(&Written(&tree(&files)), &Pins::current(), &Lacking)
                .into_iter()
                .filter(|drift| drift.rule == Rule::Changes)
                .collect::<Vec<_>>()
        };
        // Named only in a comment or a string, it is mounted by none.
        let found = mounting("// Changes(ChangesCommand)\nconst N: &str = \"ChangesCommand\";\n");
        assert_eq!(found.len(), 3, "{found:?}");
        let first = "the tool has a store and mounts no `changes` command (`tool changes`)";
        assert_eq!(found[0].finding, first);
        assert!(
            found[0]
                .fix
                .starts_with("mount `changes`, as `agent-cli help database` says")
        );
        assert!(found[0].fix.contains("(2 found here)"), "{}", found[0].fix);
        assert_eq!(found[0].files, ["crates/tool/src/main.rs"]);
        let pointing =
            format!("adopt the changes log as one task with the finding \"{first}\": append");
        assert!(
            found[1..]
                .iter()
                .all(|write| write.fix.starts_with(&pointing)),
            "{found:?}"
        );
        let next = tasks(&found);
        assert_eq!(next.len(), 1, "{next:?}");
        assert_eq!(
            (next[0].summary.as_str(), next[0].evidence.len()),
            (first, 3)
        );
        assert_eq!(next[0].files, ["crates/tool/src/main.rs"]);
        // Mounted, by the command or its answer: each write its own task.
        for mount in [
            MOUNTED,
            "fn run() {\n    changes::Changes :: answer(command, events)\n}\n",
        ] {
            let found = mounting(mount);
            assert_eq!(found.len(), 2, "{found:?}");
            assert!(found.iter().all(|write| write.fix.starts_with("append")));
            assert_eq!(tasks(&found).len(), 2);
        }
    }

    /// A tool mounts `changes` by hand: a variant `Changes` of its clap
    /// command enum is its `changes` command, though it names no
    /// `ChangesCommand` and calls no `Changes::answer`; a `Changes` anywhere
    /// else is none.
    #[test]
    fn a_changes_command_a_tool_mounts_by_hand_is_mounted() {
        let finding = |command: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push((
                "crates/tool/Cargo.toml",
                "[dependencies]\nrusqlite = { version = \"0.37\" }\n",
            ));
            files.push(("crates/tool/src/cli.rs", command));
            files.push((
                "agent-cli.toml",
                "name = \"tool\"\nwith = [\"db\"]\nrelease = false\n",
            ));
            unlogged(&tree(&files))
                .into_iter()
                .any(|(finding, _)| super::changes::unmounted(&finding))
        };
        for mounted in [
            "#[derive(Subcommand)]\nenum Top {\n    /// Answers the changes.\n    #[command(next_help_heading = OWNER)]\n    Changes {\n        #[arg(long)]\n        since: Option<String>,\n        limit: usize,\n    },\n    Doctor,\n}\n",
            "#[derive(Debug, clap::Subcommand)]\npub enum Command {\n    Doctor { at: Vec<(u8, u8)> },\n    Changes(ChangesArgs),\n}\n",
        ] {
            assert!(!finding(mounted), "{mounted}");
        }
        for unmounted in [
            // No clap command: a domain enum's variant.
            "#[derive(Debug)]\nenum Event {\n    Changes { since: u64 },\n}\n",
            // A field of a variant, not a variant.
            "#[derive(Subcommand)]\nenum Top {\n    Log { changes: Changes },\n}\n",
            // Another enum after the command's.
            "#[derive(Subcommand)]\nenum Top {\n    Doctor,\n}\nenum Other {\n    Changes { since: u64 },\n}\n",
            // A variant named in a comment or a string.
            "#[derive(Subcommand)]\nenum Top {\n    // Changes { since },\n    Doctor,\n}\nconst C: &str = \"Changes {\";\n",
        ] {
            assert!(finding(unmounted), "{unmounted}");
        }
    }

    /// A tool whose sources open no runtime store and mount no `changes`
    /// has no store, whatever driver its manifests take: hoist, a client of
    /// another tool's Postgres; factorium, an event log of its own on
    /// rusqlite. One that opens `db::Store` or `pg::Store` has one.
    #[test]
    fn a_driver_alone_is_no_store_and_a_source_opening_the_runtime_s_store_is_one() {
        let record = "name = \"tool\"\nwith = []\nrelease = false\n";
        let found = |driver: &str, main: &str| {
            let mut files = HAND_MADE.to_vec();
            files.push(("agent-cli.toml", record));
            files.push(("crates/tool/Cargo.toml", driver));
            files.push(("crates/tool/src/main.rs", main));
            unlogged(&tree(&files))
        };
        let postgres = "[dependencies]\npostgres = \"0.19.15\"\n";
        let migrate = "fn migrate(url: &str) -> Result<(), Refusal> {\n    let mut client = postgres::Client::connect(url, NoTls)?;\n    let mut tx = client.transaction()?;\n    tx.execute(\"SELECT pg_advisory_lock(1)\", &[])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        assert_eq!(found(postgres, migrate), [], "hoist");
        let rusqlite = "[dependencies]\nrusqlite = { version = \"0.37\" }\n";
        let log = "use factum::Log;\nfn record(log: &mut Log) -> Result<(), Refusal> {\n    let tx = log.connection().transaction()?;\n    tx.execute(\"INSERT INTO event (body) VALUES (?1)\", [body])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        assert_eq!(found(rusqlite, log), [], "factorium");
        // Named only in a comment or a string, the store is opened by none.
        let named = format!("// db::Store\nconst S: &str = \"pg::Store\";\n{log}");
        assert_eq!(found(rusqlite, &named), []);
        for opens in [
            "use agent_cli_runtime::db::Store;\n",
            "use agent_cli_runtime::{db, pg::Store};\n",
            "use agent_cli_runtime::db::{self, Store};\n",
            "fn open() { agent_cli_runtime::pg :: Store::open(\"t\", None, &[]); }\n",
        ] {
            let found = found(rusqlite, &format!("{opens}{log}"));
            assert_eq!(found.len(), 2, "{opens}: {found:?}");
            assert_eq!(
                found[0].0,
                "the tool has a store and mounts no `changes` command (`tool changes`)"
            );
        }
        // A store of another crate's name is not the runtime's.
        assert_eq!(found(rusqlite, &format!("use mydb::Store;\n{log}")), []);
    }

    /// A function that sets the store's version is its schema's migration,
    /// as the runtime's own is, and no write `changes` reads; a write beside
    /// it still is.
    #[test]
    fn a_hand_made_store_s_schema_migration_is_no_write_of_changes() {
        let stored = "name = \"tool\"\nwith = [\"db\"]\nrelease = false\n";
        let write = "fn write(tx: Transaction) -> Result<(), Refusal> {\n    tx.execute(\"INSERT INTO entry (text) VALUES (?1)\", [text])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        for migrate in [
            // SQLite, through rusqlite's pragma call.
            "fn migrate(conn: &mut Connection) -> Result<(), Refusal> {\n    let tx = conn.transaction()?;\n    tx.execute_batch(step)?;\n    tx.pragma_update(None, \"user_version\", n)?;\n    tx.commit()?;\n    Ok(())\n}\n",
            // SQLite, in the step's own SQL, a literal not ASCII before it.
            "fn migrate(conn: &Connection) -> Result<(), String> {\n    let tx = conn.transaction().map_err(e)?;\n    let note = \"schéma → step\";\n    tx.execute_batch(&format!(\"{step} PRAGMA user_version = {n};\")).map_err(e)?;\n    tx.commit().map_err(e)\n}\n",
            // Postgres, the runtime's `store_version` row.
            "fn migrate(client: &mut Client) -> Result<(), Refusal> {\n    let mut tx = client.transaction()?;\n    tx.batch_execute(step)?;\n    tx.execute(\"UPDATE store_version SET version = $1\", &[&n])?;\n    tx.commit()?;\n    Ok(())\n}\n",
        ] {
            let main = format!("{migrate}{write}");
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/src/main.rs", &main));
            files.push(("crates/tool/src/command.rs", MOUNTED));
            files.push(("agent-cli.toml", stored));
            let found = unlogged(&tree(&files));
            assert_eq!(found.len(), 1, "{migrate}: {found:?}");
            assert!(found[0].0.contains("`write` commits"), "{found:?}");
        }
        // Only reading the version migrates nothing: the write is still one.
        let reads = "fn bump(tx: Transaction) -> Result<(), Refusal> {\n    let at: i64 = tx.query_row(\"PRAGMA user_version\", [], |r| r.get(0))?;\n    tx.execute(\"INSERT INTO entry (n) VALUES (?1)\", [at])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        let mut files = HAND_MADE.to_vec();
        files.push(("crates/tool/src/main.rs", reads));
        files.push(("crates/tool/src/command.rs", MOUNTED));
        files.push(("agent-cli.toml", stored));
        assert_eq!(unlogged(&tree(&files)).len(), 1);
        // Setting another pragma migrates nothing: the write is still one.
        let tunes = "fn tune(tx: Transaction) -> Result<(), Refusal> {\n    tx.pragma_update(None, \"journal_mode\", \"wal\")?;\n    tx.execute(\"INSERT INTO entry (n) VALUES (?1)\", [n])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        let mut files = HAND_MADE.to_vec();
        files.push(("crates/tool/src/main.rs", tunes));
        files.push(("crates/tool/src/command.rs", MOUNTED));
        files.push(("agent-cli.toml", stored));
        assert_eq!(unlogged(&tree(&files)).len(), 1);
    }

    /// A wipe, deleting the rows of the tables the store answers it empties,
    /// `changes` among them, owes `changes` no append: one would write the
    /// user's data back into the log it empties. A delete of a table named
    /// by hand is still a write.
    #[test]
    fn a_wipe_of_the_store_s_wiped_tables_is_no_write_of_changes() {
        let stored = "name = \"tool\"\nwith = [\"db\"]\nrelease = false\n";
        for wipe in [
            // SQLite, as `help database` says.
            "fn wipe(store: &mut db::Store) -> Result<(), Refusal> {\n    let tables = store.wiped_tables()?;\n    let tx = store.connection().transaction().map_err(failed)?;\n    for table in &tables {\n        tx.execute(&format!(\"DELETE FROM {table}\"), [])?;\n    }\n    tx.commit().map_err(failed)?;\n    Ok(())\n}\n",
            // Postgres, its table quoted by a helper.
            "fn wipe(store: &mut pg::Store) -> Result<(), Refusal> {\n    let tables = store\n        .wiped_tables()?;\n    let mut tx = store.client().transaction()?;\n    for table in tables {\n        tx.batch_execute(&format!(\"delete from {}\", quoted(&table)))?;\n    }\n    tx.commit()?;\n    Ok(())\n}\n",
        ] {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/src/main.rs", wipe));
            files.push(("crates/tool/src/command.rs", MOUNTED));
            files.push(("agent-cli.toml", stored));
            assert_eq!(unlogged(&tree(&files)), [], "{wipe}");
        }
        // A delete of one table named by hand is a write that leaves a gap.
        let by_hand = "fn clear(store: &mut db::Store) -> Result<(), Refusal> {\n    let tx = store.connection().transaction()?;\n    tx.execute(\"DELETE FROM entry\", [])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        // Only counting the wiped tables' rows deletes nothing: a write
        // beside the count is still one.
        let counts = "fn count(store: &mut db::Store) -> Result<(), Refusal> {\n    let tables = store.wiped_tables()?;\n    let tx = store.connection().transaction()?;\n    tx.execute(\"INSERT INTO entry (n) VALUES (?1)\", [tables.len()])?;\n    tx.commit()?;\n    Ok(())\n}\n";
        for write in [by_hand, counts] {
            let mut files = HAND_MADE.to_vec();
            files.push(("crates/tool/src/main.rs", write));
            files.push(("crates/tool/src/command.rs", MOUNTED));
            files.push(("agent-cli.toml", stored));
            assert_eq!(unlogged(&tree(&files)).len(), 1, "{write}");
        }
    }

    /// The skeleton's writes, on each store, append their changes; a sample
    /// that drops one call is drift naming its file and function.
    #[test]
    fn the_skeleton_s_writes_append_their_changes_and_one_that_drops_the_call_is_drift() {
        for with in [&["db"][..], &["db", "jobs"], &["postgres", "jobs"]] {
            let with: Vec<String> = with.iter().map(|w| String::from(*w)).collect();
            let made = plan(
                crate::DEMO,
                &with,
                false,
                "demo",
                Target::Missing,
                &Home::Own,
                &Pins::current(),
            )
            .unwrap();
            assert_eq!(unlogged(&made.files), [], "{with:?}");
            let service = "crates/demo-service/src/lib.rs";
            let mut files = made.files;
            let file = files.iter_mut().find(|f| f.path == service).unwrap();
            let call =
                "        transaction.append(&[Edit::of(Entry::KIND, id, Some(&entry), None)?])?;\n";
            assert!(file.contents.contains(call), "{with:?}");
            file.contents = file.contents.replace(call, "");
            let found = unlogged(&files);
            assert_eq!(found.len(), 1, "{with:?}: {found:?}");
            assert!(
                found[0].0.starts_with(&format!("{service}:"))
                    && found[0].0.ends_with(
                        "`remove` commits a transaction of the store and appends no change"
                    ),
                "{found:?}"
            );
        }
    }
}
