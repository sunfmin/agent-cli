//! The real binary: what it prints on stdout and how it exits, and the skill
//! generated from it.

use std::{fs, path::Path, process::Command};

/// Runs `agent-cli` with `args`: its stdout and its exit code.
fn run(args: &[&str]) -> (String, i32) {
    run_in(Path::new("."), args)
}

/// Runs `agent-cli` with `args` in `cwd`: its stdout and its exit code.
fn run_in(cwd: &Path, args: &[&str]) -> (String, i32) {
    run_with(cwd, args, &[])
}

/// Runs `agent-cli` with `args` in `cwd`, `env` set: its stdout and its exit
/// code. The programs `new` runs are the stand-ins of tests/standins/,
/// first on its PATH (truefit.toml's `[contract]` holds them to the real
/// ones); git is the real one. Cargo's home is none, so no clone of
/// agent-cli this machine holds answers an older skeleton's templates, but
/// one `env` names: its `CARGO_HOME`, or that of its `HOME`.
fn run_with(cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> (String, i32) {
    let standins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/standins");
    let path = format!(
        "{}:{}",
        standins.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut command = Command::new(env!("CARGO_BIN_EXE_agent-cli"));
    command.args(args).current_dir(cwd).env("PATH", path);
    if env.iter().any(|(name, _)| *name == "HOME") {
        command.env_remove("CARGO_HOME");
    } else {
        command.env("CARGO_HOME", "/nonexistent");
    }
    let output = command
        .envs(env.iter().copied())
        .output()
        .expect("agent-cli runs");
    (
        String::from_utf8(output.stdout).expect("stdout is UTF-8"),
        output.status.code().expect("agent-cli exits"),
    )
}

#[test]
fn help_answers_the_index_naming_every_topic() {
    let (stdout, code) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("# `agent-cli`\n"), "{stdout}");
    for topic in [
        "output",
        "bump",
        "diagnose",
        "hand-in",
        "release",
        "checklist",
    ] {
        assert!(
            stdout.contains(&format!("- `agent-cli help {topic}`: ")),
            "{topic} missing from the index:\n{stdout}"
        );
    }
    assert_eq!(run(&["-h"]), (stdout.clone(), 0));
    assert_eq!(run(&["help"]), (stdout, 0));
}

#[test]
fn version_answers_the_stamped_version() {
    let (stdout, code) = run(&["--version"]);
    assert_eq!(code, 0);
    assert_eq!(
        stdout,
        format!("agent-cli {}\n", env!("AGENT_CLI_VERSION")),
        "{stdout}"
    );
    assert_eq!(run(&["-V"]), (stdout, 0));
}

#[test]
fn an_unknown_topic_is_one_json_error_naming_the_topics_there_are() {
    let (stdout, code) = run(&["help", "nope"]);
    assert_eq!(code, 1);
    let answer: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    let error = answer["error"].as_str().expect("an error");
    assert!(
        error.contains("nope") && error.contains("release"),
        "{error}"
    );
}

#[test]
fn an_unknown_argument_is_one_json_error() {
    let (stdout, code) = run(&["--nope"]);
    assert_eq!(code, 1);
    let answer: serde_json::Value = serde_json::from_str(&stdout).expect("one JSON object");
    assert!(
        answer["error"]
            .as_str()
            .expect("an error")
            .contains("--nope")
    );
}

/// The command that rewrites `skills/agent-cli/SKILL.md` from the binary.
/// What every test's `new` says the tool does, and when to reach for it.
const DESC: &str = "Keeps a demo's entries for an agent";
const WHEN: &str = "Use when a task keeps a demo's entries";

const REWRITE: &str = "AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary";

/// `agent-cli help all` answers every topic whole, and
/// `skills/agent-cli/SKILL.md` is generated from it: its front matter, then
/// what `agent-cli help all` prints. Nobody edits it by hand.
#[test]
fn the_skill_is_what_the_binary_writes() {
    let (manual, code) = run(&["help", "all"]);
    assert_eq!(code, 0, "agent-cli help all failed");
    let skill = format!(
        "---\n# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `{REWRITE}`.\nname: agent-cli\ndescription: Use when a task builds or designs a new CLI or command-line tool, whatever it does and whether or not it mentions agents or Rust; adds a subcommand to a Rust CLI, or changes or fixes its code, tests or gate.sh; decides a CLI's output, errors, help or release; bumps a tool's agent-cli pin; or meets a gate red because Cargo.toml pins Flux (flux-rs) at another revision than flux-toolchain was built from. It says how every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Load it together with any general design skill, since it fixes the language and structure those leave open.\n---\n\n{manual}"
    );
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/agent-cli/SKILL.md");
    if std::env::var("AGENT_CLI_SKILL").as_deref() == Ok("write") {
        fs::write(&path, &skill).expect("SKILL.md is written");
    }
    let committed = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == skill,
        "skills/agent-cli/SKILL.md differs from what `agent-cli help all` writes; it is never edited by hand: change the help, then run `{REWRITE}`"
    );
    let (release, _) = run(&["help", "release"]);
    let body = release.split_once('\n').expect("a title, then the topic").1;
    // The manual nests a topic's sections under the topic's own `###`.
    let nested = body.trim().replace("\n## ", "\n#### ");
    assert!(
        manual.contains(&nested),
        "help all lacks help release:\n{manual}"
    );
    assert!(
        manual.contains("cargo-xwin"),
        "help all lacks cargo-xwin:\n{manual}"
    );
}

/// A directory of its own under the system's temp dir, empty, for `name`.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("agent-cli-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// Runs `agent-cli` with `args`: its stdout as JSON, and its exit code.
fn run_json(args: &[&str]) -> (serde_json::Value, i32) {
    json(run(args))
}

/// `stdout` as JSON, beside `code`.
fn json((stdout, code): (String, i32)) -> (serde_json::Value, i32) {
    let answer = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}: {stdout}"));
    (answer, code)
}

#[test]
fn new_writes_the_skeleton_and_answers_every_file_and_finding() {
    let dir = scratch("new");
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{answer}");
    let written: Vec<&str> = answer["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();
    for file in [
        "Cargo.toml",
        "gate.sh",
        "verify.sh",
        "agent-cli.toml",
        "factorium.toml",
        "slimfit.toml",
        "truefit.toml",
        ".github/workflows/gate.yml",
        "packaging/release.sh",
        "crates/demo-core/src/lib.rs",
        "crates/demo-service/src/lib.rs",
        "crates/demo/src/main.rs",
        "crates/demo/tests/binary.rs",
        "README.md",
        "skills/demo/SKILL.md",
    ] {
        let path = dir.join(file);
        assert!(
            written.contains(&path.to_str().unwrap()),
            "{file}: {answer}"
        );
        assert!(path.is_file(), "{file} is not written");
    }
    assert_eq!(written.len(), 20, "{answer}");
    for path in &written {
        assert!(Path::new(path).is_file(), "{path} is not written");
    }
    // The header tells the truth (ADR 0014): when `upgrade` rewrites the
    // file and how to keep edits, never "do not edit".
    let mut headed = 0;
    for path in &written {
        let text = fs::read_to_string(path).unwrap();
        assert!(!text.contains("do not edit"), "{path}");
        assert!(!text.contains("generated by agent-cli"), "{path}");
        let Some(header) = text
            .lines()
            .find(|line| line.contains("agent-cli skeleton "))
        else {
            continue;
        };
        headed += 1;
        let (_, words) = header.split_once("agent-cli skeleton ").unwrap();
        let (version, rest) = words.split_once(", ").unwrap();
        assert_eq!(version, agent_cli_skeleton::VERSION.to_string(), "{path}");
        assert_eq!(
            &rest[16..],
            ": agent-cli upgrade rewrites this file while the hash matches the rest of it; delete this line to keep your edits.",
            "{path}"
        );
        let state = agent_cli_skeleton::generated::state(&text).0;
        assert_eq!(
            state,
            agent_cli_skeleton::generated::State::Skeleton,
            "{path}"
        );
    }
    assert!(headed > 10, "{headed}");
    assert_eq!(
        fs::read_to_string(dir.join("agent-cli.toml"))
            .unwrap()
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect::<Vec<_>>(),
        [
            "name = \"demo\"",
            &format!("skeleton = {}", agent_cli_skeleton::VERSION),
            "with = []",
            "release = true",
            &format!("desc = \"{DESC}\""),
        ]
    );
    let main = fs::read_to_string(dir.join("crates/demo/src/main.rs")).unwrap();
    assert_eq!(main.lines().count(), 4, "the header, then three: {main}");
    assert!(main.contains("demo::main(std::env::args_os())"), "{main}");
    // The skill is the one `agent-cli help manual` shows whole, named, its
    // description `--when`.
    let skill = fs::read_to_string(dir.join("skills/demo/SKILL.md")).unwrap();
    let (manual, _) = run(&["help", "manual"]);
    let skill = skill.replace(WHEN, "<--when>").replace("demo", "<tool>");
    let shown = format!("```markdown\n{skill}```\n");
    assert!(manual.contains(&shown), "{shown}\nis not in:\n{manual}");
    // The release is this repo's own script, headed; the cut and the
    // formula are the tool's.
    let release = fs::read_to_string(dir.join("packaging/release.sh")).unwrap();
    let own = include_str!("../../../packaging/release.sh");
    assert_eq!(unheaded(&release), own);
    let factorium = fs::read_to_string(dir.join("factorium.toml")).unwrap();
    for line in [
        "fast = \"./gate.sh\"",
        "steps = [\"packaging/release.sh prepare $FACTORIUM_VERSION\"]",
        "wait = \"packaging/release.sh publish $FACTORIUM_VERSION\"",
        "formula = \"sunfmin/tap/demo\"",
        "regenerated = [\".slimfit/baseline.json\", \".docfit/baseline.json\"]",
    ] {
        assert!(factorium.contains(line), "{line}: {factorium}");
    }
    assert!(
        factorium.contains("&& agent-cli next --all\""),
        "{factorium}"
    );
    let workflow = fs::read_to_string(dir.join(".github/workflows/gate.yml")).unwrap();
    assert!(
        workflow.contains(&format!("TAP_REV: \"{}\"", "1".repeat(40))),
        "the tap's commit, as brew answers it: {workflow}"
    );
    // What the programs it ran wrote, every file staged and none committed.
    let staged = Command::new("git")
        .args(["ls-files"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let staged = String::from_utf8(staged.stdout).unwrap();
    for file in [
        "rolesmith.toml",
        "CLAUDE.md",
        "docfit.toml",
        ".docfit/baseline.json",
        ".slimfit/baseline.json",
        "gate.sh",
        "README.md",
        "skills/demo/SKILL.md",
    ] {
        assert!(staged.lines().any(|line| line == file), "{file}: {staged}");
    }
    // The role's revision is what rolesmith (its stand-in here) recorded.
    let roles = fs::read_to_string(dir.join("rolesmith.toml")).unwrap();
    assert!(roles.contains(&"2".repeat(40)), "{roles}");
    let findings: Vec<&str> = answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["finding"].as_str().unwrap())
        .collect();
    // The role's CLAUDE.md tells the tool's agents what to do; it makes no
    // promise of the tool, so truefit lists none of its sentences.
    assert_eq!(findings.len(), 1, "the core's refinements: {answer}");
    assert_eq!(
        findings[0],
        "demo-core, a pure crate, refines none of the tool's own decisions: its only refinements are the skeleton's",
        "{answer}"
    );
    // A released tool's gate compiles it for every platform release.sh builds.
    let gate = fs::read_to_string(dir.join("gate.sh")).unwrap();
    assert!(gate.contains("\npackaging/release.sh check"), "{gate}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for script in ["gate.sh", "verify.sh", "packaging/release.sh"] {
            let mode = fs::metadata(dir.join(script)).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "{script} is not executable");
        }
    }
    fs::remove_dir_all(&dir).unwrap();
}

/// A program `new` runs that fails, or is not there, is a finding with the
/// fix that does by hand what it did not; the files are written whatever
/// it answers.
#[test]
fn a_program_new_runs_that_fails_is_a_finding_with_its_fix() {
    let dir = scratch("programs-fail");
    let at = dir.to_str().unwrap();
    let faults = [
        ("FAKE_BREW_FAULT", "untapped"),
        ("FAKE_ROLESMITH_FAULT", "refused"),
        ("FAKE_DOCFIT_FAULT", "refused"),
        ("FAKE_SLIMFIT_FAULT", "refused"),
        ("FAKE_TRUEFIT_FAULT", "refused"),
    ];
    let (answer, code) = json(run_with(
        Path::new("."),
        &["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at],
        &faults,
    ));
    assert_eq!(code, 0, "{answer}");
    assert!(dir.join("gate.sh").is_file());
    let findings = answer["findings"].as_array().unwrap();
    let said = |finding: &serde_json::Value, key: &str| finding[key].as_str().unwrap().to_owned();
    assert!(
        said(&findings[1], "finding").contains("TAP_REV"),
        "{answer}"
    );
    assert!(
        said(&findings[1], "fix").contains("brew tap-info --json sunfmin/tap"),
        "{answer}"
    );
    for (finding, (program, fix)) in findings[2..].iter().zip([
        ("rolesmith use", "rolesmith source add felix"),
        ("docfit init", "brew install sunfmin/tap/docfit"),
        ("slimfit init", "slimfit doctor"),
        ("truefit promise", "brew install sunfmin/tap/truefit"),
    ]) {
        assert!(
            said(finding, "finding").starts_with(&format!("`{program}")),
            "{program}: {answer}"
        );
        assert!(said(finding, "finding").contains(at), "{answer}");
        assert!(said(finding, "fix").contains(fix), "{fix}: {answer}");
    }
    // What the program said last on stderr is why, as it said it.
    assert!(
        said(&findings[2], "finding").ends_with("source felix has no role rust-cli-coder on main"),
        "{answer}"
    );
    assert_eq!(findings.len(), 6, "{answer}");
    fs::remove_dir_all(&dir).unwrap();
}

/// A tap whose HEAD brew answers as no full commit pins CI to nothing: the
/// workflow's TAP_REV is a finding, as for a tap not tapped.
#[test]
fn a_tap_head_that_is_no_full_commit_is_a_finding() {
    let dir = scratch("short-head");
    let at = dir.to_str().unwrap();
    let (answer, code) = json(run_with(
        Path::new("."),
        &["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at],
        &[("FAKE_BREW_FAULT", "short")],
    ));
    assert_eq!(code, 0, "{answer}");
    let findings = answer["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding["finding"].as_str().unwrap().contains("TAP_REV")),
        "{answer}"
    );
    let workflow = fs::read_to_string(dir.join(".github/workflows/gate.yml")).unwrap();
    assert!(
        workflow.contains("TAP_REV: \"<the sunfmin/tap commit>\""),
        "{workflow}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// A directory of its own for `name`, holding each of `programs` under its
/// name, a link to the stand-in of that name or, for `git`, to the real one:
/// a PATH on which every other program is missing.
#[cfg(unix)]
fn bin(name: &str, programs: &[&str]) -> std::path::PathBuf {
    let bin = scratch(name);
    fs::create_dir_all(&bin).unwrap();
    let standins = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/standins");
    let path = std::env::var("PATH").unwrap_or_default();
    let git = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .expect("git is on PATH");
    std::os::unix::fs::symlink(git, bin.join("git")).unwrap();
    for program in programs {
        std::os::unix::fs::symlink(standins.join(program), bin.join(program)).unwrap();
    }
    bin
}

/// The findings of `answer` that name `program`, each as `finding` and
/// `fix`.
#[cfg(unix)]
fn naming(answer: &serde_json::Value, program: &str) -> Vec<(String, String)> {
    answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["finding"].as_str().unwrap().to_owned(),
                finding["fix"].as_str().unwrap().to_owned(),
            )
        })
        .filter(|(finding, fix)| finding.contains(program) || fix.contains(program))
        .collect()
}

/// On a machine with none of the fits and no flux-toolchain, one answer
/// names each with the line that installs it, `--dry-run`'s too, and that
/// slimfit's own doctor is to name the tools its suites run, which agent-cli
/// does not copy.
#[cfg(unix)]
#[test]
fn new_names_every_program_the_gate_needs_and_the_machine_lacks() {
    let bin = bin("bare-bin", &["brew", "rolesmith"]);
    let path = format!("{}:/usr/bin:/bin", bin.display());
    for dry in [true, false] {
        let dir = scratch(&format!("bare-{dry}"));
        let mut args = vec![
            "new",
            "demo",
            "--desc",
            DESC,
            "--when",
            WHEN,
            "--dir",
            dir.to_str().unwrap(),
        ];
        if dry {
            args.push("--dry-run");
        }
        let (answer, code) = json(run_with(
            Path::new("."),
            &args,
            &[("PATH", &path), ("FAKE_BREW_FAULT", "no-toolchain")],
        ));
        assert_eq!(code, 0, "{answer}");
        for (program, install) in [
            ("docfit", "brew install sunfmin/tap/docfit"),
            ("slimfit", "brew install sunfmin/tap/slimfit"),
            ("truefit", "brew install sunfmin/tap/truefit"),
            ("flux-toolchain", "brew install sunfmin/tap/flux-toolchain"),
        ] {
            assert!(
                naming(&answer, program)
                    .iter()
                    .any(|(_, fix)| fix.starts_with(install)),
                "{program}, dry {dry}: {answer}"
            );
        }
        assert!(
            naming(&answer, "slimfit")
                .iter()
                .any(|(_, fix)| fix.contains("`slimfit doctor`")),
            "{answer}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    fs::remove_dir_all(&bin).unwrap();
}

/// What slimfit's doctor says the suites of the new tool's slimfit.toml run
/// and this machine lacks is a finding with its doctor's fix, beside the
/// fits that are missing, in one answer, `--dry-run`'s too.
#[cfg(unix)]
#[test]
fn new_names_the_tools_slimfit_s_doctor_finds_missing() {
    let bin = bin("lacking-bin", &["brew", "rolesmith", "slimfit"]);
    let path = format!("{}:/usr/bin:/bin", bin.display());
    for dry in [true, false] {
        let dir = scratch(&format!("lacking-{dry}"));
        let mut args = vec![
            "new",
            "demo",
            "--desc",
            DESC,
            "--when",
            WHEN,
            "--dir",
            dir.to_str().unwrap(),
        ];
        if dry {
            args.push("--dry-run");
        }
        let (answer, code) = json(run_with(
            Path::new("."),
            &args,
            &[
                ("PATH", &path),
                ("FAKE_BREW_FAULT", "no-toolchain"),
                ("FAKE_SLIMFIT_FAULT", "lacking"),
            ],
        ));
        assert_eq!(code, 0, "{answer}");
        for (program, install) in [
            ("docfit", "brew install sunfmin/tap/docfit"),
            ("truefit", "brew install sunfmin/tap/truefit"),
            ("flux-toolchain", "brew install sunfmin/tap/flux-toolchain"),
            ("cargo-llvm-cov", "`cargo install cargo-llvm-cov --locked`"),
        ] {
            assert!(
                naming(&answer, program)
                    .iter()
                    .any(|(_, fix)| fix.starts_with(install)),
                "{program}, dry {dry}: {answer}"
            );
        }
        assert!(
            naming(&answer, "slimfit")
                .iter()
                .all(|(finding, _)| !finding.starts_with("slimfit is not installed")),
            "{answer}"
        );
        let _ = fs::remove_dir_all(&dir);
    }
    fs::remove_dir_all(&bin).unwrap();
}

/// `--dry-run` writes nothing and runs no program that sets the tool up: it
/// answers what `new` writes, what the skeleton lacks and the programs the
/// machine lacks, but not what the programs it runs would find.
#[test]
fn new_dry_run_writes_nothing_and_answers_the_same() {
    let dir = scratch("dry-run");
    let (dry, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{dry}");
    assert!(!dir.exists(), "--dry-run wrote {}", dir.display());
    let (wet, _) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(dry["written"], wet["written"]);
    let found = |answer: &serde_json::Value| answer["findings"].as_array().unwrap().clone();
    assert_eq!(found(&dry)[..], found(&wet)[..1], "{dry}\n{wet}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_records_with_and_no_release_and_names_what_it_does_not_write() {
    let dir = scratch("with");
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
        "--with",
        "stream,jobs,serve",
        "--no-release",
        "--dry-run",
    ]);
    assert_eq!(code, 0, "{answer}");
    let fixes: Vec<&str> = answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["fix"].as_str().unwrap())
        .collect();
    assert_eq!(
        fixes.len(),
        5,
        "the core's refinements, then db, serve, jobs and stream: {answer}"
    );
    for (fix, topic) in fixes[1..]
        .iter()
        .zip(["database", "serve", "jobs", "streams"])
    {
        assert!(fix.contains(&format!("`agent-cli help {topic}`")), "{fix}");
    }
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
        "--with",
        "stream,jobs",
        "--no-release",
    ]);
    let toml = fs::read_to_string(dir.join("agent-cli.toml")).unwrap();
    assert!(
        toml.contains("with = [\"db\", \"jobs\", \"stream\"]\nrelease = false\n"),
        "{toml}"
    );
    // Not released: no packaging/, and no [cut].
    assert!(!dir.join("packaging").exists());
    let factorium = fs::read_to_string(dir.join("factorium.toml")).unwrap();
    assert!(!factorium.contains("[cut]"), "{factorium}");
    assert!(factorium.contains("[idle]"), "{factorium}");
    // `slimfit next` draws no sample (`slimfit help sample`).
    assert!(!factorium.contains("--sample"), "{factorium}");
    // slimfit's nextest runs no doctest: the gate does, beside it.
    let gate = fs::read_to_string(dir.join("gate.sh")).unwrap();
    assert!(gate.contains("\nslimfit check\n"), "{gate}");
    assert!(
        gate.contains("\ncargo test --quiet --doc --workspace\n"),
        "{gate}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// `--in-repo` writes the tool into a subdirectory of an existing
/// repository: nothing at its root, no repository of its own, never
/// released; what the root needs is answered as findings, and `doctor`
/// finds none of the root's files missing.
#[test]
fn new_in_repo_writes_only_the_subdirectory_and_answers_what_the_root_needs() {
    let repo = scratch("in-repo");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let ran = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(ran.status.success(), "git {args:?}: {ran:?}");
        String::from_utf8(ran.stdout).unwrap()
    };
    git(&["init", "--quiet"]);
    fs::write(repo.join("README.md"), "the product\n").unwrap();
    let server = repo.join("server");
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        server.to_str().unwrap(),
        "--in-repo",
        "--with",
        "db",
    ]);
    assert_eq!(code, 0, "{answer}");
    let mut root: Vec<String> = fs::read_dir(&repo)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    root.sort();
    assert_eq!(root, [".git", "README.md", "server"], "{answer}");
    for file in [
        "gate.sh",
        "verify.sh",
        "truefit.toml",
        "README.md",
        "skills/demo/SKILL.md",
    ] {
        assert!(server.join(file).is_file(), "{file}: {answer}");
    }
    for file in [
        ".git",
        "factorium.toml",
        "slimfit.toml",
        "rolesmith.toml",
        "docfit.toml",
        ".github",
        "packaging",
    ] {
        assert!(!server.join(file).exists(), "{file}: {answer}");
    }
    let toml = fs::read_to_string(server.join("agent-cli.toml")).unwrap();
    assert!(toml.contains("release = false\n"), "{toml}");
    assert!(toml.contains("\nin_repo = true\n"), "{toml}");
    let gate = fs::read_to_string(server.join("gate.sh")).unwrap();
    assert!(gate.contains("\ntruefit check\n"), "{gate}");
    // The guard before it is the one `help gate` gives a gate made by hand.
    let guard = agent_cli_skeleton::truefit_guard();
    assert!(
        gate.contains(&format!("{guard}\ntruefit check\n")),
        "{gate}"
    );
    let (topic, _) = run(&["help", "gate"]);
    assert!(
        topic.contains(&format!("```sh\n{guard}\ntruefit check\n```")),
        "{topic}"
    );
    assert!(!gate.contains("truefit contract"), "{gate}");
    assert!(gate.contains("\ncargo nextest run --workspace\n"), "{gate}");
    assert!(
        gate.contains("\ncargo test --quiet --doc --workspace\n"),
        "{gate}"
    );
    assert!(!gate.contains("\ndocfit check\n"), "{gate}");
    assert!(!gate.contains("\nslimfit check\n"), "{gate}");
    // Only the tool's files are staged.
    let staged = git(&["ls-files"]);
    assert!(
        staged.lines().all(|line| line.starts_with("server/")),
        "{staged}"
    );
    assert!(
        staged.lines().any(|line| line == "server/gate.sh"),
        "{staged}"
    );
    let fixes: Vec<&str> = answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["fix"].as_str().unwrap())
        .collect();
    for fix in [
        "add the line `server/gate.sh` to gate.sh at the repository's root",
        "`root = \"server\"` to slimfit.toml at the repository's root",
        "run `docfit init` at the repository's root",
        "`.slimfit/baseline.json` and `.docfit/baseline.json` to `regenerated` under `[gate]`",
        "`(cd server && truefit next --all) && agent-cli next --all server` to `tasks` under `[idle]`",
        "beside the root's `slimfit next --all && docfit next --all`",
        "run `rolesmith use felix/rust-cli-coder --into claude-code` at the repository's root",
    ] {
        assert!(
            fixes.iter().any(|said| said.contains(fix)),
            "{fix}: {answer}"
        );
    }
    assert!(!answer.to_string().contains("TAP_REV"), "{answer}");
    let (doctor, _) = run_json(&["doctor", server.to_str().unwrap()]);
    let rules: Vec<&str> = doctor["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules, ["refinement"], "{doctor}");
    let (upgrade, code) = run_json(&["upgrade", "--dir", server.to_str().unwrap()]);
    assert_eq!(code, 0, "{upgrade}");
    assert_eq!(upgrade["written"], serde_json::json!([]), "{upgrade}");
    fs::remove_dir_all(&repo).unwrap();
}

/// `--in-repo` outside any repository is refused, naming why, and writes
/// nothing.
#[test]
fn new_in_repo_outside_a_repository_is_refused() {
    let dir = scratch("in-no-repo").join("server");
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
        "--in-repo",
    ]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "not_in_repo", "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("is in no git repository"),
        "{answer}"
    );
    assert!(!dir.exists());
}

#[test]
fn new_refuses_every_fault_at_once_each_with_its_fix_and_writes_nothing() {
    let dir = scratch("refused");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keep"), "mine").unwrap();
    let (answer, code) = run_json(&[
        "new",
        "Not_a-name-",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
        "--with",
        "db,nope",
    ]);
    assert_eq!(code, 1, "{answer}");
    let faults = answer["faults"].as_array().unwrap();
    let codes: Vec<&str> = faults.iter().map(|f| f["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["bad_name", "unknown_capability", "not_empty"]);
    for fault in faults {
        assert!(!fault["fix"].as_str().unwrap().is_empty(), "{fault}");
        assert!(!fault["message"].as_str().unwrap().is_empty(), "{fault}");
    }
    assert_eq!(answer["error"], "3 faults: see each one's fix", "{answer}");
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        1,
        "it wrote beside keep"
    );
    let file = dir.join("keep");
    let (answer, _) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        file.to_str().unwrap(),
    ]);
    assert_eq!(answer["faults"][0]["code"], "not_a_directory", "{answer}");
    assert_eq!(
        answer["error"], answer["faults"][0]["message"],
        "one fault is the error itself"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// A tool has one store: `new` refuses both, and `add` refuses the one a
/// tool lacks, each naming the choice.
#[test]
fn both_stores_are_refused_naming_the_choice() {
    let dir = scratch("two-stores");
    let at = dir.to_str().unwrap();
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        at,
        "--with",
        "db,postgres",
    ]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"].as_array().unwrap().len(), 1, "{answer}");
    let fault = &answer["faults"][0];
    assert_eq!(fault["code"], "two_stores", "{answer}");
    let fix = fault["fix"].as_str().unwrap();
    assert!(fix.contains("`db`") && fix.contains("`postgres`"), "{fix}");
    assert!(!dir.exists(), "a refused new wrote {}", dir.display());
    let (answer, code) = run_json(&[
        "new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at, "--with", "jobs",
    ]);
    assert_eq!(code, 0, "{answer}");
    let (refused, code) = run_json(&["add", "postgres", "--dir", at]);
    assert_eq!(code, 1, "{refused}");
    assert_eq!(refused["faults"][0]["code"], "two_stores", "{refused}");
    fs::remove_dir_all(&dir).unwrap();
}

/// `postgres` is the store `jobs` runs in when the tool has it, and its
/// cluster's script is agent-cli's own, executable. The tool caps how many
/// of its cluster-starting tests nextest runs at once, saying why: each
/// cluster takes one of the 32 shared-memory segments a macOS host has
/// (agent-cli#97). `add postgres` writes the script and the cap, `doctor`
/// finds the cap missing and `upgrade` writes it back; a tool without
/// `postgres` starts no cluster and has none.
#[test]
fn postgres_is_the_store_jobs_takes_and_brings_its_cluster_s_script_and_cap() {
    let dir = scratch("postgres");
    let bare = scratch("postgres-added");
    let at = |dir: &Path| dir.to_str().unwrap().to_owned();
    let config = ".config/nextest.toml";
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&dir),
        "--with",
        "jobs,postgres",
    ]);
    assert_eq!(code, 0, "{answer}");
    let record = fs::read_to_string(dir.join("agent-cli.toml")).unwrap();
    assert!(
        record.contains("with = [\"postgres\", \"jobs\"]"),
        "{record}"
    );
    let script = fs::read_to_string(dir.join("tests/postgres.sh")).unwrap();
    let ours = include_str!("../../../tests/postgres.sh");
    assert_eq!(unheaded(&script), ours);
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(dir.join("tests/postgres.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_ne!(mode & 0o111, 0, "tests/postgres.sh is not executable");
    let service = fs::read_to_string(dir.join("crates/demo-service/Cargo.toml")).unwrap();
    assert!(
        service.contains("\"postgres\"") && !service.contains("rusqlite"),
        "{service}"
    );
    let text = fs::read_to_string(dir.join(config)).unwrap();
    for line in [
        "[test-groups]\n",
        "postgres = { max-threads = 8 }\n",
        "[[profile.default.overrides]]\n",
        "filter = \"package(demo) & kind(test)\"\n",
        "test-group = \"postgres\"\n",
        "kern.sysv.shmmni",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&bare),
    ]);
    assert!(!bare.join(config).exists());
    let (answer, code) = run_json(&["add", "postgres", "--dir", &at(&bare)]);
    assert_eq!(code, 0, "{answer}");
    assert!(bare.join("tests/postgres.sh").is_file(), "{answer}");
    assert_eq!(fs::read_to_string(bare.join(config)).unwrap(), text);
    fs::remove_file(dir.join(config)).unwrap();
    let (answer, code) = run_json(&["doctor", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["counts"]["skeleton"], 1, "{answer}");
    assert!(
        answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["finding"] == format!("{config} of the skeleton is missing")),
        "{answer}"
    );
    let (answer, code) = run_json(&["upgrade", "--dir", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(written(&answer, &dir), [config], "{answer}");
    assert_eq!(fs::read_to_string(dir.join(config)).unwrap(), text);
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&bare).unwrap();
}

#[test]
fn a_name_is_lowercase_letters_digits_and_single_dashes_up_to_40() {
    let longest = "a".repeat(40);
    let too_long = "a".repeat(41);
    for (name, takes) in [
        ("a", true),
        ("dep-graph2", true),
        (longest.as_str(), true),
        (too_long.as_str(), false),
        ("", false),
        ("2fa", false),
        ("-a", false),
        ("a-", false),
        ("a--b", false),
        ("A", false),
        ("a_b", false),
    ] {
        let (answer, code) = run_json(&[
            "new",
            name,
            "--desc",
            DESC,
            "--when",
            WHEN,
            "--dir",
            "/nonexistent/x",
            "--dry-run",
        ]);
        assert_eq!(code == 0, takes, "{name:?}: {answer}");
    }
}

/// The skeleton's Rust is as rustfmt writes it for any name, the shortest
/// and the longest, and any capabilities: its gate's `cargo fmt --check`
/// holds whatever the tool is. Its cases are split among as many threads as
/// the host has cores, each case in its own directory and each thread's
/// checked by one rustfmt: one rustfmt a case, starting it was most of the
/// test's time.
#[test]
fn the_skeleton_is_formatted_for_the_shortest_and_the_longest_name() {
    let names = ["a".to_owned(), format!("{}c", "ab-".repeat(13))];
    // A tool has one store: `db` and `postgres` together are refused;
    // `session`, `operators` and `support` bring `serve` and a store, and
    // `support` brings `session` and `operators`, so they are chosen with
    // them.
    let served = |chosen: &usize| chosen & 224 == 0 || chosen & 7 > 4;
    let supported = |chosen: &usize| chosen & 128 == 0 || chosen & 96 == 96;
    let chosen = (0..256).filter(|chosen| chosen & 3 != 3 && served(chosen) && supported(chosen));
    let cases: Vec<(&str, usize)> = names
        .iter()
        .flat_map(|name| chosen.clone().map(move |chosen| (name.as_str(), chosen)))
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for cases in cases.chunks(cases.len().div_ceil(threads)) {
            scope.spawn(|| formatted(cases));
        }
    });
}

/// The Rust `new` writes for each of `cases`, a name and the capabilities
/// whose bits it sets, the skeleton's plan, is as rustfmt leaves it. The
/// plan is read in this process, as `new` reads it, not by running `new`:
/// what `new` runs once its files are written (git, the fits' inits,
/// truefit) writes no Rust, and was most of this test's time. Each case is
/// written in a directory named for it, `fmt-<name's length>-<capabilities>`,
/// which rustfmt's diff names.
fn formatted(cases: &[(&str, usize)]) {
    let capabilities = [
        "db",
        "postgres",
        "serve",
        "jobs",
        "stream",
        "session",
        "operators",
        "support",
    ];
    let mut dirs = Vec::new();
    let mut rust = Vec::new();
    for &(name, chosen) in cases {
        let with: Vec<&str> = (0..8)
            .filter(|bit| chosen & (1 << bit) != 0)
            .map(|bit| capabilities[bit])
            .collect();
        let chosen: Vec<String> = with.iter().map(|it| String::from(*it)).collect();
        let with = if with.is_empty() {
            String::from("none")
        } else {
            with.join("+")
        };
        let dir = scratch(&format!("fmt-{}-{with}", name.len()));
        let asked = agent_cli_skeleton::Asked {
            name,
            desc: DESC,
            when: WHEN,
        };
        let plan = agent_cli_skeleton::plan(
            asked,
            &chosen,
            true,
            dir.to_str().unwrap(),
            agent_cli_skeleton::Target::Missing,
            &agent_cli_skeleton::Home::Own,
            &agent_cli_skeleton::Pins::current(),
        )
        .unwrap_or_else(|faults| panic!("{name} --with {with}: {faults:?}"));
        let before = rust.len();
        for file in plan.files.iter().filter(|file| file.path.ends_with(".rs")) {
            let path = dir.join(&file.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &file.contents).unwrap();
            rust.push(path);
        }
        assert!(rust.len() > before, "{name} --with {with}: no Rust");
        dirs.push(dir);
    }
    let output = Command::new("rustfmt")
        .args(["--check", "--edition", "2024"])
        .args(&rust)
        .output()
        .expect("rustfmt runs");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for dir in dirs {
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn new_writes_into_dot_name_without_dir_and_into_the_current_directory_with_dir_dot() {
    let cwd = scratch("cwd");
    fs::create_dir_all(&cwd).unwrap();
    let (answer, code) = json(run_in(
        &cwd,
        &["new", "demo", "--desc", DESC, "--when", WHEN],
    ));
    assert_eq!(
        (code, &answer["written"][0]),
        (0, &serde_json::json!("demo/.gitignore"))
    );
    assert!(cwd.join("demo/gate.sh").is_file());
    let here = cwd.join("demo/crates/demo");
    fs::remove_dir_all(&here).unwrap();
    fs::create_dir_all(&here).unwrap();
    let (answer, code) = json(run_in(
        &here,
        &["new", "inner", "--desc", DESC, "--when", WHEN, "--dir", "."],
    ));
    assert_eq!(code, 0, "{answer}");
    assert!(here.join("crates/inner/src/main.rs").is_file());
    fs::remove_dir_all(&cwd).unwrap();
}

#[test]
fn new_after_a_kill_midway_starts_again_and_leaves_nothing_beside() {
    let parent = scratch("killed");
    let left = parent.join(".demo.agent-cli-new");
    fs::create_dir_all(left.join("crates")).unwrap();
    fs::write(left.join("Cargo.toml"), "half").unwrap();
    let dir = parent.join("demo");
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{answer}");
    assert!(!left.exists(), "the half-written files are still beside it");
    assert_ne!(fs::read_to_string(dir.join("Cargo.toml")).unwrap(), "half");
    fs::remove_dir_all(&parent).unwrap();
}

#[test]
fn a_target_it_cannot_read_is_one_json_error_naming_it() {
    let dir = scratch("unreadable");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("file"), "").unwrap();
    let under = dir.join("file/demo");
    let at = under.to_str().unwrap();
    // A dry run writes nothing that would fail: it refuses what it read.
    for args in [
        &["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at][..],
        &[
            "new",
            "demo",
            "--desc",
            DESC,
            "--when",
            WHEN,
            "--dir",
            at,
            "--dry-run",
        ],
    ] {
        let (answer, code) = run_json(args);
        assert_eq!(code, 1, "{answer}");
        let error = answer["error"].as_str().unwrap();
        assert!(error.starts_with(at), "{answer}");
    }
    fs::remove_dir_all(&dir).unwrap();
}

/// Every file under `dir`, by its path there, and what it holds.
fn tree(dir: &Path) -> std::collections::BTreeMap<String, String> {
    let mut files = std::collections::BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                // git's own files are none of the tool's.
                if path.file_name() != Some(".git".as_ref()) {
                    folders.push(path);
                }
            } else {
                let at = path.strip_prefix(dir).unwrap().display().to_string();
                files.insert(at, fs::read_to_string(&path).unwrap());
            }
        }
    }
    files
}

/// Each file `answer` says it wrote, by its path under `dir`.
fn written(answer: &serde_json::Value, dir: &Path) -> Vec<String> {
    answer["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| {
            Path::new(path.as_str().unwrap())
                .strip_prefix(dir)
                .unwrap()
                .display()
                .to_string()
        })
        .collect()
}

/// `text` without the header line `agent-cli new` heads it with.
fn unheaded(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|line| !line.contains("agent-cli upgrade rewrites this file while the hash"))
        .collect()
}

/// A skeleton made before headers is what this skeleton writes without
/// them, at the pins it holds: `upgrade` rewrites each file whole, pinned to
/// this binary, and records the version; run again, it writes nothing.
#[test]
fn upgrade_brings_a_skeleton_made_before_headers_to_this_one() {
    let dir = scratch("upgrade");
    let current = scratch("upgrade-current");
    let at = |dir: &Path| dir.to_str().unwrap().to_owned();
    let with = ["--with", "db,serve,jobs,stream"];
    run_json(
        &[
            &[
                "new",
                "demo",
                "--desc",
                DESC,
                "--when",
                WHEN,
                "--dir",
                &at(&current),
            ][..],
            &with,
        ]
        .concat(),
    );
    run_json(
        &[
            &[
                "new",
                "demo",
                "--desc",
                DESC,
                "--when",
                WHEN,
                "--dir",
                &at(&dir),
            ][..],
            &with,
        ]
        .concat(),
    );
    for (path, text) in tree(&dir) {
        let old = match path.as_str() {
            "agent-cli.toml" => text.replace("name = \"demo\"\n", "").replace(
                &format!("skeleton = {}", agent_cli_skeleton::VERSION),
                "skeleton = 2",
            ),
            _ => unheaded(&text)
                .replace(&format!("rev = \"{}\"", commit(&text)), "rev = \"0000000\""),
        };
        fs::write(dir.join(&path), old).unwrap();
    }
    let (answer, code) = run_json(&["doctor", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    // Each file, none for the record: its number is no drift.
    assert_eq!(answer["counts"]["skeleton"], 12, "{answer}");
    assert!(answer["counts"]["pin"].is_null(), "{answer}");
    let (dry, code) = run_json(&["upgrade", "--dir", &at(&dir), "--dry-run"]);
    assert_eq!((code, written(&dry, &dir).len()), (0, 13), "{dry}");
    assert_ne!(tree(&dir), tree(&current), "--dry-run wrote");
    let (answer, code) = run_json(&["upgrade", "--dir", &at(&dir)]);
    assert_eq!((code, &answer), (0, &dry), "{answer}");
    assert_eq!(tree(&dir), tree(&current));
    let (again, _) = run_json(&["upgrade", "--dir", &at(&dir)]);
    assert_eq!(again, serde_json::json!({ "written": [], "findings": [] }));
    let (answer, _) = run_json(&["doctor", &at(&dir)]);
    assert!(answer["counts"]["skeleton"].is_null(), "{answer}");
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&current).unwrap();
}

/// A file the tool made its own, at an older skeleton, is a finding whose
/// fix is the `agent-cli new` that writes it now: `--with` its capabilities
/// when it has some, none for a tool with none, which `new` would refuse
/// empty; that command, run, writes the file.
#[test]
fn upgrade_s_fix_for_a_tool_s_own_file_is_a_new_that_runs() {
    for (with, named) in [
        (&[][..], None),
        (&["--with", "db,serve"][..], Some("db,serve")),
    ] {
        let dir = scratch("own-fix");
        let at = dir.to_str().unwrap();
        run_json(
            &[
                &["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at][..],
                with,
            ]
            .concat(),
        );
        let record = fs::read_to_string(dir.join("agent-cli.toml")).unwrap();
        let older = format!("skeleton = {}", agent_cli_skeleton::VERSION - 1);
        let current = format!("skeleton = {}", agent_cli_skeleton::VERSION);
        fs::write(dir.join("agent-cli.toml"), record.replace(&current, &older)).unwrap();
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        fs::write(dir.join("Cargo.toml"), unheaded(&manifest)).unwrap();
        let (answer, code) = run_json(&["upgrade", "--dir", at, "--dry-run"]);
        assert_eq!(code, 0, "{answer}");
        let finding = answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|finding| {
                finding["finding"]
                    .as_str()
                    .unwrap()
                    .starts_with("Cargo.toml ")
            })
            .unwrap_or_else(|| panic!("{answer}"));
        let chosen = match named {
            Some(_) => "with [\"db\", \"serve\"] may change it",
            None => "with no capability may change it",
        };
        assert!(
            finding["finding"].as_str().unwrap().ends_with(chosen),
            "{finding}"
        );
        let fix = finding["fix"].as_str().unwrap();
        let command = fix
            .split('`')
            .find(|part| part.starts_with("agent-cli new "))
            .unwrap_or_else(|| panic!("{fix}"));
        let expected = match named {
            Some(names) => {
                format!(
                    "agent-cli new demo --desc \"{DESC}\" --when \"…\" --with {names} --dir <scratch>"
                )
            }
            None => format!("agent-cli new demo --desc \"{DESC}\" --when \"…\" --dir <scratch>"),
        };
        assert_eq!(command, expected, "{fix}");
        let fresh = scratch("own-fix-new");
        // Words as a shell reads them: what is in double quotes is one.
        let args: Vec<String> = command
            .replace("<scratch>", fresh.to_str().unwrap())
            .split('"')
            .enumerate()
            .flat_map(|(i, part)| match i % 2 {
                0 => part.split_whitespace().map(String::from).collect(),
                _ => vec![String::from(part)],
            })
            .skip(1)
            .collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (answer, code) = run_json(&args);
        assert_eq!(code, 0, "{answer}");
        assert!(fresh.join("Cargo.toml").is_file(), "{answer}");
        fs::remove_dir_all(&dir).unwrap();
        fs::remove_dir_all(&fresh).unwrap();
    }
}

/// Runs git with `args` in `dir`, as a test's committer: its stdout.
fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Writes in `work`, a tree of agent-cli to commit, the file that names
/// its skeleton: the one before this binary's.
fn older_skeleton(work: &Path) {
    let file = work.join(agent_cli_skeleton::VERSION_FILE);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let version = agent_cli_skeleton::VERSION - 1;
    fs::write(file, format!("pub const VERSION: u32 = {version};\n")).unwrap();
}

/// A tool of an older skeleton whose agent-help commit is in a clone of
/// agent-cli cargo holds, its own root manifest differing from this
/// skeleton's in one dependency line: `upgrade` answers one finding with a
/// diff, for that manifest, which `git apply` takes, giving what this
/// skeleton writes there; its own core, which the older templates wrote as
/// this skeleton does, is no finding. Pinned to a ref that is no commit,
/// it reads no history: no file comes with a diff.
#[test]
fn upgrade_answers_an_own_file_s_diff_from_the_older_skeleton_it_was_written_by() {
    let dir = scratch("older-own");
    let cargo = scratch("older-own-cargo");
    let at = dir.to_str().unwrap();
    run_json(&["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at]);
    // The older commit: this tree's templates, but a root manifest that
    // wrote schemars for every tool.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let work = scratch("older-own-work");
    let schemars = "schemars = \"1\"\n";
    let before = "serde = { version = \"1\"";
    let root = "crates/agent-cli-skeleton/templates/Cargo.toml.tmpl";
    let core = "crates/agent-cli-skeleton/templates/core/src/lib.rs";
    for path in [root, core] {
        let mut text = fs::read_to_string(repo.join(path)).unwrap();
        if path == root {
            text = text.replacen(before, &format!("{schemars}{before}"), 1);
        }
        fs::create_dir_all(work.join(path).parent().unwrap()).unwrap();
        fs::write(work.join(path), text).unwrap();
    }
    older_skeleton(&work);
    let clone = cargo.join("git/db/agent-cli-0123456789abcdef");
    fs::create_dir_all(&clone).unwrap();
    git(&clone, &["init", "--quiet", "--bare"]);
    let tree = format!("--work-tree={}", work.display());
    git(&clone, &["--git-dir", ".", &tree, "add", "--all"]);
    git(
        &clone,
        &["--git-dir", ".", &tree, "commit", "--quiet", "-m", "older"],
    );
    let older = git(&clone, &["--git-dir", ".", "rev-parse", "--short", "HEAD"]);
    let older = older.trim();
    let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let manifest = unheaded(&manifest).replace(commit(&manifest), older);
    let written = manifest.replacen(before, &format!("{schemars}{before}"), 1);
    fs::write(dir.join("Cargo.toml"), &written).unwrap();
    let core = dir.join("crates/demo-core/src/lib.rs");
    fs::write(&core, unheaded(&fs::read_to_string(&core).unwrap())).unwrap();
    let record = fs::read_to_string(dir.join("agent-cli.toml")).unwrap();
    let skeleton = |n: u32| format!("skeleton = {n}");
    let record = record.replace(
        &skeleton(agent_cli_skeleton::VERSION),
        &skeleton(agent_cli_skeleton::VERSION - 1),
    );
    fs::write(dir.join("agent-cli.toml"), record).unwrap();
    let home = cargo.to_str().unwrap();
    let (answer, code) = json(run_with(
        Path::new("."),
        &["upgrade", "--dir", at, "--dry-run"],
        &[("CARGO_HOME", home)],
    ));
    assert_eq!(code, 0, "{answer}");
    let findings = answer["findings"].as_array().unwrap();
    let diffs: Vec<&serde_json::Value> = findings
        .iter()
        .filter(|f| f.get("diff").is_some())
        .collect();
    assert_eq!(diffs.len(), 1, "{answer}");
    assert!(
        diffs[0]["finding"]
            .as_str()
            .unwrap()
            .starts_with("Cargo.toml "),
        "{answer}"
    );
    let fix = format!(
        "apply `diff`, what skeleton {} writes there against what skeleton {} wrote, ",
        agent_cli_skeleton::VERSION,
        agent_cli_skeleton::VERSION - 1
    );
    assert!(
        diffs[0]["fix"].as_str().unwrap().starts_with(&fix),
        "{answer}"
    );
    assert!(
        !findings.iter().any(|f| f["finding"]
            .as_str()
            .unwrap()
            .starts_with("crates/demo-core/src/lib.rs")),
        "{answer}"
    );
    let mut apply = Command::new("git")
        .args(["apply", "-"])
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(
        &mut apply.stdin.take().unwrap(),
        diffs[0]["diff"].as_str().unwrap().as_bytes(),
    )
    .unwrap();
    assert!(apply.wait().unwrap().success(), "{answer}");
    assert_eq!(
        fs::read_to_string(dir.join("Cargo.toml")).unwrap(),
        manifest
    );
    // A pin that is no commit (a ref the clone would resolve) reaches no
    // git: no file comes with a diff.
    fs::write(dir.join("Cargo.toml"), manifest.replace(older, "HEAD")).unwrap();
    let (answer, code) = json(run_with(
        Path::new("."),
        &["upgrade", "--dir", at, "--dry-run"],
        &[("CARGO_HOME", home)],
    ));
    assert_eq!(code, 0, "{answer}");
    assert!(
        !answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f.get("diff").is_some()),
        "{answer}"
    );
    for scratch in [&dir, &cargo, &work] {
        fs::remove_dir_all(scratch).unwrap();
    }
}

/// What skeleton 13 wrote of the release's compilers in the CI workflow,
/// which skeleton 14 adds: in `text`, the template or the file `new` wrote
/// from it, the lines from `from` to `to`, both kept.
fn without_compilers(text: &str, from: &str, to: &str) -> String {
    let start = text.find(from).unwrap();
    let end = start + text[start..].find(to).unwrap() + to.len();
    format!("{}{}", &text[..start], &text[end..])
}

/// A released tool at skeleton 13 whose CI workflow, a seed, is as that
/// skeleton wrote it, its agent-help commit in a clone of agent-cli cargo
/// holds: `upgrade --dry-run` answers a finding for the workflow whose diff
/// adds the release's compilers, which `git apply` takes, giving what `new`
/// writes there now; the seeds the two skeletons write the same are no
/// finding, and no seed is written.
#[test]
fn upgrade_answers_a_seed_s_diff_where_the_skeleton_changed_it() {
    let dir = scratch("older-seed");
    // With no `CARGO_HOME`, cargo's home is `.cargo` in the user's.
    let home = scratch("older-seed-home");
    let at = dir.to_str().unwrap();
    run_json(&["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at]);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let work = scratch("older-seed-work");
    let templates = "crates/agent-cli-skeleton/templates";
    for name in ["gate.yml", "gitignore", "slimfit.toml"] {
        let path = format!("{templates}/{name}");
        let mut text = fs::read_to_string(repo.join(&path)).unwrap();
        if name == "gate.yml" {
            text = without_compilers(&text, "      # {{#release}}\n", "      # {{/release}}\n");
        }
        fs::create_dir_all(work.join(&path).parent().unwrap()).unwrap();
        fs::write(work.join(&path), text).unwrap();
    }
    older_skeleton(&work);
    let clone = home.join(".cargo/git/db/agent-cli-0123456789abcdef");
    fs::create_dir_all(&clone).unwrap();
    git(&clone, &["init", "--quiet", "--bare"]);
    let tree = format!("--work-tree={}", work.display());
    git(&clone, &["--git-dir", ".", &tree, "add", "--all"]);
    git(
        &clone,
        &["--git-dir", ".", &tree, "commit", "--quiet", "-m", "13"],
    );
    let older = git(&clone, &["--git-dir", ".", "rev-parse", "--short", "HEAD"]);
    let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
    let pinned = manifest.replace(commit(&manifest), older.trim());
    fs::write(dir.join("Cargo.toml"), pinned).unwrap();
    let workflow = dir.join(".github/workflows/gate.yml");
    let now = fs::read_to_string(&workflow).unwrap();
    let then = without_compilers(
        &now,
        "      # What `packaging/release.sh check` compiles",
        "| sh -e\n",
    );
    fs::write(&workflow, &then).unwrap();
    let record = fs::read_to_string(dir.join("agent-cli.toml")).unwrap();
    let skeleton = |n: u32| format!("skeleton = {n}");
    let record = record.replace(
        &skeleton(agent_cli_skeleton::VERSION),
        &skeleton(agent_cli_skeleton::VERSION - 1),
    );
    fs::write(dir.join("agent-cli.toml"), record).unwrap();
    let (answer, code) = json(run_with(
        Path::new("."),
        &["upgrade", "--dir", at, "--dry-run"],
        &[("HOME", home.to_str().unwrap())],
    ));
    assert_eq!(code, 0, "{answer}");
    let written: Vec<&str> = answer["written"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap().trim_start_matches(at))
        .collect();
    for seed in [
        "/.github/workflows/gate.yml",
        "/.gitignore",
        "/slimfit.toml",
    ] {
        assert!(!written.contains(&seed), "{answer}");
    }
    let findings = answer["findings"].as_array().unwrap();
    let diffs: Vec<&serde_json::Value> = findings
        .iter()
        .filter(|f| f.get("diff").is_some())
        .collect();
    assert_eq!(diffs.len(), 1, "{answer}");
    assert!(
        diffs[0]["finding"]
            .as_str()
            .unwrap()
            .starts_with(".github/workflows/gate.yml "),
        "{answer}"
    );
    let diff = diffs[0]["diff"].as_str().unwrap();
    assert!(
        diff.contains("\n+      - uses: jdx/mise-action@v2\n"),
        "{diff}"
    );
    assert!(
        diff.contains("\n+      - name: The release's compilers\n"),
        "{diff}"
    );
    for seed in [".gitignore", "slimfit.toml"] {
        assert!(
            !findings
                .iter()
                .any(|f| f["finding"].as_str().unwrap().starts_with(seed)),
            "{answer}"
        );
    }
    let mut apply = Command::new("git")
        .args(["apply", "-"])
        .current_dir(&dir)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut apply.stdin.take().unwrap(), diff.as_bytes()).unwrap();
    assert!(apply.wait().unwrap().success(), "{answer}");
    assert_eq!(fs::read_to_string(&workflow).unwrap(), now);
    for scratch in [&dir, &home, &work] {
        fs::remove_dir_all(scratch).unwrap();
    }
}

/// Flux is pinned at the revision the installed flux-toolchain was built
/// from, the one verify.sh requires: with none installed, `new` pins this
/// agent-cli's own and says so; `upgrade` then moves the pin to the
/// toolchain's once brew has it.
#[test]
fn the_flux_pin_is_the_installed_toolchain_s_else_this_agent_cli_s_with_a_finding() {
    let dir = scratch("flux-pin");
    let at = dir.to_str().unwrap();
    let flux = |dir: &Path| {
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let revs: Vec<String> = manifest
            .lines()
            .filter(|line| line.contains("git = \"https://github.com/flux-rs/flux.git\""))
            .map(|line| commit_of(line, "rev = \"").to_owned())
            .collect();
        assert_eq!(revs.len(), 3, "flux-alloc, flux-core, flux-rs: {manifest}");
        assert!(revs.iter().all(|rev| *rev == revs[0]), "{manifest}");
        revs[0].clone()
    };
    let own = commit_of(
        include_str!("../../../Cargo.toml"),
        "flux-core = { git = \"https://github.com/flux-rs/flux.git\", rev = \"",
    );
    let toolchain = "3".repeat(40);
    assert_ne!(own, toolchain);
    // brew failing names no toolchain, whatever it printed.
    let refused = scratch("flux-pin-refused");
    let (answer, code) = json(run_with(
        Path::new("."),
        &[
            "new",
            "demo",
            "--desc",
            DESC,
            "--when",
            WHEN,
            "--dir",
            refused.to_str().unwrap(),
        ],
        &[("FAKE_BREW_FAULT", "refused")],
    ));
    assert_eq!(code, 0, "{answer}");
    assert_eq!(flux(&refused), own, "{answer}");
    fs::remove_dir_all(&refused).unwrap();
    let (answer, code) = json(run_with(
        Path::new("."),
        &["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at],
        &[("FAKE_BREW_FAULT", "no-toolchain")],
    ));
    assert_eq!(code, 0, "{answer}");
    assert_eq!(flux(&dir), own);
    let unpinned: Vec<&serde_json::Value> = answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["finding"].as_str().unwrap().contains(own))
        .collect();
    assert_eq!(unpinned.len(), 1, "{answer}");
    assert!(
        unpinned[0]["finding"]
            .as_str()
            .unwrap()
            .contains("this agent-cli's own"),
        "{answer}"
    );
    assert!(
        unpinned[0]["fix"]
            .as_str()
            .unwrap()
            .starts_with("brew install sunfmin/tap/flux-toolchain, then run `agent-cli upgrade`"),
        "{answer}"
    );
    let (answer, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["counts"]["skeleton"], 1, "Cargo.toml: {answer}");
    let (answer, code) = run_json(&["upgrade", "--dir", at]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(written(&answer, &dir), ["Cargo.toml"], "{answer}");
    assert_eq!(answer["findings"], serde_json::json!([]), "{answer}");
    assert_eq!(flux(&dir), toolchain);
    fs::remove_dir_all(&dir).unwrap();
}

/// A root `Cargo.toml` the tool made its own (its header deleted), pinning
/// Flux at another revision than the installed toolchain's, is a finding of
/// `upgrade` and of `doctor`, naming the rev to write: `upgrade` rewrites no
/// manifest of the tool's own. At the toolchain's rev there is none.
#[test]
fn an_own_root_manifest_pinning_flux_elsewhere_is_a_finding_of_upgrade_and_doctor() {
    let dir = scratch("own-flux-pin");
    let at = dir.to_str().unwrap();
    let (answer, code) = run_json(&["new", "demo", "--desc", DESC, "--when", WHEN, "--dir", at]);
    assert_eq!(code, 0, "{answer}");
    let (toolchain, old) = ("3".repeat(40), "6".repeat(40));
    let manifest = dir.join("Cargo.toml");
    let headed = fs::read_to_string(&manifest).unwrap();
    let own = headed.split_once('\n').unwrap().1;
    assert!(own.contains(&toolchain), "{own}");
    let flux = |answer: &serde_json::Value| -> Vec<serde_json::Value> {
        answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| {
                finding["finding"]
                    .as_str()
                    .unwrap()
                    .contains("pins Flux at")
            })
            .cloned()
            .collect()
    };
    fs::write(&manifest, own.replace(&toolchain, &old)).unwrap();
    let (upgraded, code) = run_json(&["upgrade", "--dry-run", "--dir", at]);
    assert_eq!(code, 0, "{upgraded}");
    let (doctored, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{doctored}");
    for answer in [&upgraded, &doctored] {
        let found = flux(answer);
        assert_eq!(found.len(), 1, "{answer}");
        let finding = found[0]["finding"].as_str().unwrap();
        assert!(
            finding.starts_with(&format!("Cargo.toml pins Flux at {old}")),
            "{finding}"
        );
        assert!(
            finding.contains(&format!("built from {toolchain}")),
            "{finding}"
        );
        let fix = found[0]["fix"].as_str().unwrap();
        assert!(
            fix.starts_with(&format!("write `rev = \"{toolchain}\"`")),
            "{fix}"
        );
        assert!(
            fix.ends_with("then run `cargo update --workspace`"),
            "{fix}"
        );
    }
    assert_eq!(doctored["counts"]["pin"], 1, "{doctored}");
    fs::write(&manifest, own).unwrap();
    let (upgraded, _) = run_json(&["upgrade", "--dry-run", "--dir", at]);
    let (doctored, _) = run_json(&["doctor", at]);
    assert!(flux(&upgraded).is_empty(), "{upgraded}");
    assert!(flux(&doctored).is_empty(), "{doctored}");
    fs::remove_dir_all(&dir).unwrap();
}

/// The gate runs on the nightly the installed flux-toolchain names, read
/// when it runs: `new` writes no date into the tool. A gate of the tool's own
/// that sets one by hand is drift naming both nightlies and the fix.
#[test]
fn the_gate_runs_on_the_toolchain_s_nightly_and_one_set_by_hand_is_drift() {
    let dir = scratch("nightly");
    let at = dir.to_str().unwrap();
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        at,
        "--no-release",
    ]);
    let gate = dir.join("gate.sh");
    let text = fs::read_to_string(&gate).unwrap();
    assert!(
        text.contains("\nRUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)\n"),
        "{text}"
    );
    // A tool that is not released has no release.sh to check with.
    assert!(!text.contains("release.sh"), "{text}");
    for file in ["gate.sh", ".github/workflows/gate.yml"] {
        let text = fs::read_to_string(dir.join(file)).unwrap();
        assert!(!text.contains("nightly-"), "{file} names a nightly: {text}");
    }
    let (answer, _) = run_json(&["doctor", at]);
    assert!(answer["counts"]["nightly"].is_null(), "{answer}");
    let own = unheaded(&text).replace(
        "RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)",
        "RUSTUP_TOOLCHAIN=nightly-2026-09-25",
    );
    fs::write(&gate, own).unwrap();
    let (answer, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["counts"]["nightly"], 1, "{answer}");
    let finding = answer["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["rule"] == "nightly")
        .unwrap();
    assert_eq!(
        finding["finding"],
        "gate.sh runs on nightly-2026-09-25, written in by hand, and the installed flux-toolchain names nightly-2026-11-23",
        "{answer}"
    );
    assert!(
        finding["fix"]
            .as_str()
            .unwrap()
            .starts_with("set `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)` in gate.sh"),
        "{answer}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// The full commit in `text` right after `before`, or none.
fn commit_of<'a>(text: &'a str, before: &str) -> &'a str {
    text.split_once(before)
        .and_then(|(_, rev)| rev.split_once('"'))
        .map_or("no pin here", |(rev, _)| rev)
}

/// The agent-cli commit `text` pins agent-help to, or none.
fn commit(text: &str) -> &str {
    commit_of(text, "sunfmin/agent-cli\", rev = \"")
}

/// `add` on a tool whose files are the skeleton's writes what `new --with`
/// writes; a file the tool made its own it never writes, and names.
#[test]
fn add_writes_what_new_with_writes_and_never_the_tool_s_own() {
    let dir = scratch("add");
    let jobs = scratch("add-jobs");
    let at = |dir: &Path| dir.to_str().unwrap().to_owned();
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&dir),
    ]);
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&jobs),
        "--with",
        "jobs",
    ]);
    let own = "crates/demo-core/src/lib.rs";
    let mine = format!(
        "{}// mine\n",
        unheaded(&fs::read_to_string(dir.join(own)).unwrap())
    );
    fs::write(dir.join(own), &mine).unwrap();
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    let (answer, code) = run_json(&["add", "jobs", "--dir", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    assert!(
        !written(&answer, &dir).contains(&own.to_owned()),
        "{answer}"
    );
    let finding = answer["findings"][0]["finding"].as_str().unwrap();
    assert!(finding.starts_with(own), "{answer}");
    assert_eq!(fs::read_to_string(dir.join(own)).unwrap(), mine);
    let (mut added, mut wanted) = (tree(&dir), tree(&jobs));
    added.remove(own);
    wanted.remove(own);
    // The README is a seed, the tool's own: `add` leaves it as `new` wrote it.
    assert_eq!(added.remove("README.md"), Some(readme));
    wanted.remove("README.md");
    assert_eq!(added, wanted);
    let (doctor, _) = run_json(&["doctor", &at(&dir)]);
    assert!(doctor["counts"]["skeleton"].is_null(), "{doctor}");
    let (refused, code) = run_json(&["add", "nope", "--dir", &at(&dir)]);
    assert_eq!(code, 1, "{refused}");
    assert_eq!(refused["faults"][0]["code"], "unknown_capability");
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&jobs).unwrap();
}

/// `add support` on a tool with `session` and `operators` writes only what
/// `new --with support` writes: every file the same, the README a seed.
#[test]
fn add_support_to_session_and_operators_writes_what_new_with_support_writes() {
    let dir = scratch("add-support");
    let support = scratch("add-support-new");
    let at = |dir: &Path| dir.to_str().unwrap().to_owned();
    let with = ["--with", "session,operators"];
    let (made, code) = run_json(
        &[
            &[
                "new",
                "demo",
                "--desc",
                DESC,
                "--when",
                WHEN,
                "--dir",
                &at(&dir),
            ][..],
            &with,
        ]
        .concat(),
    );
    assert_eq!(code, 0, "{made}");
    let (made, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&support),
        "--with",
        "support",
    ]);
    assert_eq!(code, 0, "{made}");
    let (answer, code) = run_json(&["add", "support", "--dir", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    let (mut added, mut wanted) = (tree(&dir), tree(&support));
    added.remove("README.md");
    wanted.remove("README.md");
    assert_eq!(added, wanted);
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&support).unwrap();
}

/// `add` on a tool that made its core, binary and tests its own answers,
/// beside each finding that names one, the capability's sections there as a
/// diff, the same with `--dry-run`: applied, each file is what `new --with`
/// the capability writes, but the header.
#[test]
fn add_answers_a_diff_for_each_file_the_tool_owns() {
    let dir = scratch("add-own");
    let serve = scratch("add-own-serve");
    let at = |dir: &Path| dir.to_str().unwrap().to_owned();
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&dir),
        "--with",
        "db",
    ]);
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        &at(&serve),
        "--with",
        "db,serve",
    ]);
    let own = [
        "crates/demo-core/src/lib.rs",
        "crates/demo/src/lib.rs",
        "crates/demo/tests/binary.rs",
    ];
    for path in own {
        let text = unheaded(&fs::read_to_string(dir.join(path)).unwrap());
        fs::write(dir.join(path), text).unwrap();
    }
    let (dry, _) = run_json(&["add", "serve", "--dir", &at(&dir), "--dry-run"]);
    let (answer, code) = run_json(&["add", "serve", "--dir", &at(&dir)]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(dry["findings"], answer["findings"]);
    for path in own {
        let finding = answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|finding| finding["finding"].as_str().unwrap().starts_with(path))
            .unwrap_or_else(|| panic!("no finding names {path}: {answer}"));
        let fix = finding["fix"].as_str().unwrap();
        assert!(
            fix.contains("`diff`") && !fix.contains("<scratch>"),
            "{fix}"
        );
        let mut apply = Command::new("git")
            .args(["apply", "-"])
            .current_dir(&dir)
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::io::Write::write_all(
            &mut apply.stdin.take().unwrap(),
            finding["diff"].as_str().unwrap().as_bytes(),
        )
        .unwrap();
        assert!(apply.wait().unwrap().success(), "{path}: {finding}");
        assert_eq!(
            fs::read_to_string(dir.join(path)).unwrap(),
            unheaded(&fs::read_to_string(serve.join(path)).unwrap()),
            "{path}"
        );
    }
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&serve).unwrap();
}

/// A file edited under its header is drift, and `upgrade` leaves it as it
/// is; `next --all` answers the drift as the tasks factorium's idle files.
#[test]
fn an_edit_under_the_header_is_drift_and_next_answers_it_as_a_task() {
    let dir = scratch("edited");
    let at = dir.to_str().unwrap();
    run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        at,
        "--no-release",
    ]);
    let gate = dir.join("gate.sh");
    let edited = format!("{}slimfit check\n", fs::read_to_string(&gate).unwrap());
    fs::write(&gate, &edited).unwrap();
    let (answer, _) = run_json(&["doctor", at]);
    assert_eq!(answer["findings"][0]["rule"], "edited", "{answer}");
    assert_eq!(answer["findings"][0]["files"][0], "gate.sh", "{answer}");
    let (answer, code) = run_json(&["upgrade", "--dir", at]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(fs::read_to_string(&gate).unwrap(), edited);
    // A seed is the tool's own: edited, it is no drift, and never written.
    let seed = dir.join("factorium.toml");
    let limited = fs::read_to_string(&seed)
        .unwrap()
        .replace("fast_limit = 600", "fast_limit = 90");
    fs::write(&seed, &limited).unwrap();
    let readme = dir.join("README.md");
    let own = format!(
        "{}More of the tool's own.\n",
        fs::read_to_string(&readme).unwrap()
    );
    fs::write(&readme, &own).unwrap();
    let skill = dir.join("skills/demo/SKILL.md");
    fs::remove_file(&skill).unwrap();
    let (answer, _) = run_json(&["upgrade", "--dir", at]);
    assert_eq!(answer["written"], serde_json::json!([]), "{answer}");
    assert_eq!(fs::read_to_string(&seed).unwrap(), limited);
    assert_eq!(fs::read_to_string(&readme).unwrap(), own);
    assert!(!skill.exists(), "upgrade wrote the skill, a seed");
    fs::write(&skill, "the tool's own").unwrap();
    let (doctor, _) = run_json(&["doctor", at]);
    assert!(!doctor.to_string().contains("factorium.toml"), "{doctor}");
    let (next, code) = run_json(&["next", "--all", at]);
    assert_eq!(code, 0, "{next}");
    assert!(
        next["by"].as_str().unwrap().starts_with("agent-cli "),
        "{next}"
    );
    let tasks = next["tasks"].as_array().unwrap();
    assert_eq!(tasks[0]["kind"], "drift-edited", "{next}");
    for task in tasks {
        for key in ["kind", "summary", "files", "evidence", "steps", "accept"] {
            assert!(!task[key].is_null(), "{key}: {task}");
        }
    }
    assert!(
        next["counts"]["drift-fit"].is_null(),
        "the gate runs every fit: {next}"
    );
    let (first, _) = run_json(&["next", at]);
    assert_eq!(first["task"], tasks[0], "{first}");
    fs::remove_dir_all(&dir).unwrap();
}

/// A new tool's pure crate refines only the skeleton's exit code: drift,
/// named with its crate and functions, and a task of `next`; a refinement of
/// the tool's own clears it, and so does a declared departure.
#[test]
fn a_pure_crate_that_refines_none_of_its_own_decisions_is_drift() {
    let dir = scratch("unrefined");
    let at = dir.to_str().unwrap();
    run_json(&[
        "new",
        "todo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        at,
        "--no-release",
    ]);
    let task = dir.join("crates/todo-core/src/task.rs");
    fs::write(
        &task,
        "pub fn mark(done: bool, wanted: bool) -> bool {\n    done != wanted\n}\n",
    )
    .unwrap();
    let refinement = |answer: &serde_json::Value, key: &str| -> Vec<serde_json::Value> {
        answer[key]
            .as_array()
            .unwrap()
            .iter()
            .filter(|found| found["rule"] == "refinement" || found["kind"] == "drift-refinement")
            .cloned()
            .collect()
    };
    let (answer, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{answer}");
    let found = refinement(&answer, "findings");
    assert_eq!(found.len(), 1, "{answer}");
    assert!(
        found[0]["finding"]
            .as_str()
            .unwrap()
            .ends_with("mark carry no refinement"),
        "{answer}"
    );
    assert_eq!(answer["counts"]["refinement"], 1, "{answer}");
    let (next, _) = run_json(&["next", "--all", at]);
    let tasks = refinement(&next, "tasks");
    assert_eq!(tasks.len(), 1, "{next}");
    assert_eq!(
        tasks[0]["files"],
        serde_json::json!(["crates/todo-core/src"]),
        "{next}"
    );
    fs::write(
        &task,
        "#[flux_rs::sig(fn(done: bool, wanted: bool) -> bool[done != wanted])]\npub fn mark(done: bool, wanted: bool) -> bool {\n    done != wanted\n}\n",
    )
    .unwrap();
    let (answer, _) = run_json(&["doctor", at]);
    assert!(refinement(&answer, "findings").is_empty(), "{answer}");
    assert!(answer["counts"]["refinement"].is_null(), "{answer}");
    // Declared as a departure, with its decision, the rule is kept otherwise.
    fs::remove_file(&task).unwrap();
    let adr = "docs/adr/0001-no-refinement-yet.md";
    fs::create_dir_all(dir.join("docs/adr")).unwrap();
    fs::write(dir.join(adr), "# No refinement yet\n").unwrap();
    let record = dir.join("agent-cli.toml");
    let declared = format!(
        "{}\n[[departure]]\nrule = \"refinement\"\nadr = \"{adr}\"\n",
        fs::read_to_string(&record).unwrap()
    );
    fs::write(&record, declared).unwrap();
    let (answer, _) = run_json(&["doctor", at]);
    assert!(refinement(&answer, "findings").is_empty(), "{answer}");
    assert!(answer["counts"]["departure"].is_null(), "{answer}");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn upgrade_refuses_a_tool_new_did_not_make_and_doctor_a_dir_that_is_none() {
    let dir = scratch("hand-made");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("agent-cli.toml"), "with = []\n").unwrap();
    let (answer, code) = run_json(&["upgrade", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 1, "{answer}");
    assert_eq!(answer["faults"][0]["code"], "no_skeleton", "{answer}");
    let (answer, code) = run_json(&["doctor", dir.join("none").to_str().unwrap()]);
    assert_eq!(code, 1, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("none"),
        "{answer}"
    );
    let (answer, code) = run_json(&["doctor", dir.join("agent-cli.toml").to_str().unwrap()]);
    assert_eq!(code, 1, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .ends_with("is not a directory"),
        "{answer}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// agent-cli keeps its own rule: each command is a `Request` of a pure crate,
/// answered by one `handle`.
#[test]
fn agent_cli_s_own_commands_run_through_handle() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let (answer, code) = run_json(&["doctor", root]);
    assert_eq!(code, 0, "{answer}");
    let handle = answer["counts"].get("handle");
    assert_eq!(handle, None, "{answer}");
}

/// The `[[departure]]` `agent-cli help alignment` shows is a whole one: added
/// as it stands to a tool with two findings of its rule, it silences both.
#[test]
fn the_departure_the_help_shows_silences_every_finding_of_its_rule() {
    let (help, code) = run(&["help", "alignment"]);
    assert_eq!(code, 0, "{help}");
    let (_, rest) = help.split_once("```toml\n").expect("a TOML example");
    let (example, _) = rest.split_once("```").expect("the example ends");
    let dir = scratch("departure-shown");
    let src = dir.join("crates/tool/src");
    fs::create_dir_all(&src).unwrap();
    let record = "name = \"tool\"\nwith = []\n";
    fs::write(dir.join("agent-cli.toml"), record).unwrap();
    fs::write(
        src.join("main.rs"),
        "struct Moved {\n    changed: bool,\n}\n",
    )
    .unwrap();
    let at = dir.to_str().unwrap();
    let (answer, _) = run_json(&["doctor", at]);
    assert_eq!(answer["counts"]["state"], 2, "{answer}");
    let adr = example
        .lines()
        .find_map(|line| line.trim().strip_prefix("adr = \"")?.strip_suffix('"'))
        .expect("the example names its decision record");
    let adr = dir.join(adr);
    fs::create_dir_all(adr.parent().unwrap()).unwrap();
    fs::write(adr, "# Decided\n").unwrap();
    fs::write(dir.join("agent-cli.toml"), format!("{record}\n{example}")).unwrap();
    let (answer, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{answer}");
    assert!(answer["counts"]["state"].is_null(), "{answer}");
    assert!(answer["counts"]["departure"].is_null(), "{answer}");
    fs::remove_dir_all(&dir).unwrap();
}

/// A tool whose writes answer `changed` and no `undo` is drift of `state`,
/// and `next --all` answers it as a task of its own.
#[test]
fn a_write_that_answers_no_undo_is_drift_and_next_answers_it_as_a_task() {
    let dir = scratch("no-undo");
    let src = dir.join("crates/tool/src");
    fs::create_dir_all(&src).unwrap();
    fs::write(dir.join("agent-cli.toml"), "name = \"tool\"\nwith = []\n").unwrap();
    fs::write(
        src.join("main.rs"),
        "struct Moved {\n    changed: bool,\n    dry_run: agent_help::DryRun,\n}\n",
    )
    .unwrap();
    let at = dir.to_str().unwrap();
    let (answer, code) = run_json(&["doctor", at]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(answer["counts"]["state"], 1, "{answer}");
    let (next, code) = run_json(&["next", "--all", at]);
    assert_eq!(code, 0, "{next}");
    let tasks: Vec<_> = next["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|task| task["kind"] == "drift-state")
        .collect();
    assert_eq!(tasks.len(), 1, "{next}");
    assert_eq!(
        tasks[0]["files"],
        serde_json::json!(["crates/tool/src/main.rs"]),
        "{next}"
    );
    assert!(
        tasks[0]["steps"]
            .as_str()
            .unwrap()
            .contains("`agent-cli help state`"),
        "{next}"
    );
    fs::remove_dir_all(&dir).unwrap();
}

/// `help serve`'s section for a tool made by hand names the binary's
/// features and its refusal to build with no transport as the skeleton's
/// binary declares them, so the two cannot drift apart.
#[test]
fn help_serve_names_the_skeleton_s_features_for_a_tool_made_by_hand() {
    let (help, code) = run(&["help", "serve"]);
    assert_eq!(code, 0);
    assert!(help.contains("## A tool made by hand"), "{help}");
    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../agent-cli-skeleton/templates");
    let manifest = fs::read_to_string(templates.join("binary/Cargo.toml.tmpl")).expect("read");
    let features = manifest
        .split("[features]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("the binary has features");
    for line in features.lines().filter(|line| line.contains(" = [")) {
        let line = line.replace("{{name}}", "<name>");
        assert!(help.contains(&line), "help serve lacks `{line}`:\n{help}");
    }
    let lib = fs::read_to_string(templates.join("binary/src/lib.rs")).expect("read");
    let refusal = "compile_error!(\"no transport: build with the feature `local` or `remote`\")";
    assert!(
        lib.contains(refusal),
        "the skeleton no longer says {refusal}"
    );
    assert!(
        help.contains(refusal),
        "help serve lacks {refusal}:\n{help}"
    );
    let local = "Api::new(&Cli::command(), &[\"help\", \"serve\"])";
    assert!(lib.contains(local), "the skeleton no longer says {local}");
    assert!(help.contains(local), "help serve lacks {local}:\n{help}");
}

/// Writes `text` to `path` as a program anyone may run.
#[cfg(unix)]
fn program(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The served gate runs its binary, the server and the commands that issue
/// the tests' credentials, in a home of its own: a file the person running
/// the gate has under their HOME, such as an installed LaunchAgent, is in
/// none of their homes. The gate runs with stand-ins for cargo, the fits and
/// verify.sh; the served binary is a stand-in that records its HOME.
#[cfg(unix)]
#[test]
fn the_served_gate_runs_its_binary_in_a_home_of_its_own() {
    let dir = scratch("served-home");
    let home = scratch("served-home-home");
    let seen = scratch("served-home-seen.log");
    let at = dir.to_str().unwrap();
    let (answer, code) = run_json(&[
        "new",
        "demo",
        "--desc",
        DESC,
        "--when",
        WHEN,
        "--dir",
        at,
        "--no-release",
        "--with",
        "db,serve,session,operators",
    ]);
    assert_eq!(code, 0, "{answer}");
    let marker = home.join("Library/LaunchAgents/demo.plist");
    fs::create_dir_all(marker.parent().unwrap()).unwrap();
    fs::write(&marker, "installed").unwrap();
    program(
        &dir.join("verify.sh"),
        "#!/bin/sh\n[ \"$1\" = --toolchain ] && echo stable\nexit 0\n",
    );
    let bin = home.join(".cargo/bin");
    for fit in ["docfit", "truefit", "slimfit"] {
        // Each says its version as the oldest the gate takes.
        let says = format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && echo '{fit} {}'\nexit 0\n",
            agent_cli_skeleton::TRUEFIT
        );
        program(&bin.join(fit), &says);
    }
    let served = "#!/bin/sh\n\
        echo \"$1 $HOME $(ls -A \"$HOME\" | paste -sd, -)\" >>\"$SEEN\"\n\
        case $1 in\n\
        login) echo '{\"access\":\"a\"}' ;;\n\
        operator) echo '{\"token\":\"t\"}' ;;\n\
        serve) echo '{\"serving\":\"http://127.0.0.1:1\"}'; exec sleep 30 ;;\n\
        esac\n";
    let cargo = format!(
        "#!/bin/sh\n\
        [ \"$1\" = build ] || exit 0\n\
        mkdir -p \"$CARGO_TARGET_DIR/debug\"\n\
        cat >\"$CARGO_TARGET_DIR/debug/demo\" <<'SERVED'\n{served}SERVED\n\
        chmod +x \"$CARGO_TARGET_DIR/debug/demo\"\n"
    );
    program(&bin.join("cargo"), &cargo);
    let output = Command::new(dir.join("gate.sh"))
        .env("HOME", &home)
        .env("SEEN", &seen)
        .env("CARGO_TARGET_DIR", home.join("target"))
        .output()
        .unwrap();
    assert!(output.status.success(), "the gate: {output:?}");
    let seen = fs::read_to_string(&seen).unwrap();
    let runs: Vec<&str> = seen.lines().collect();
    assert_eq!(runs.len(), 3, "login, operator issue, serve: {seen}");
    for run in runs {
        let (command, rest) = run.split_once(' ').unwrap();
        let (their_home, holds) = rest.split_once(' ').unwrap_or((rest, ""));
        assert!(
            Path::new(their_home) != home && holds.is_empty(),
            "{command} ran in {their_home}, holding {holds:?}, not an empty home of its own"
        );
    }
    for scratch in [&dir, &home] {
        fs::remove_dir_all(scratch).unwrap();
    }
}
