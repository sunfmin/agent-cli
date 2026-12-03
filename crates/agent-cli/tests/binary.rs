//! The real binary: what it prints on stdout and how it exits, and the skill
//! generated from it.

use std::{fs, path::Path, process::Command};

/// Runs `agent-cli` with `args`: its stdout and its exit code.
fn run(args: &[&str]) -> (String, i32) {
    run_in(Path::new("."), args)
}

/// Runs `agent-cli` with `args` in `cwd`: its stdout and its exit code.
fn run_in(cwd: &Path, args: &[&str]) -> (String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_agent-cli"))
        .args(args)
        .current_dir(cwd)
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
    for topic in ["output", "diagnose", "release", "checklist"] {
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
const REWRITE: &str = "AGENT_CLI_SKILL=write cargo test -p agent-cli --test binary";

/// `agent-cli help all` answers every topic whole, and
/// `skills/agent-cli/SKILL.md` is generated from it: its front matter, then
/// what `agent-cli help all` prints. Nobody edits it by hand.
#[test]
fn the_skill_is_what_the_binary_writes() {
    let (manual, code) = run(&["help", "all"]);
    assert_eq!(code, 0, "agent-cli help all failed");
    let skill = format!(
        "---\n# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `{REWRITE}`.\nname: agent-cli\ndescription: How every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Use whenever the user wants to build or design a new CLI or command-line tool, whatever it does and whether or not they mention agents or Rust, wants a new subcommand, or is deciding a CLI's output, errors, help or release. Load it together with any general design skill, since it fixes the language and structure those leave open.\n---\n\n{manual}"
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
    assert!(
        manual.contains(body.trim()),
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
    let (answer, code) = run_json(&["new", "demo", "--dir", dir.to_str().unwrap()]);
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
        "crates/demo-core/src/lib.rs",
        "crates/demo-service/src/lib.rs",
        "crates/demo/src/main.rs",
        "crates/demo/tests/binary.rs",
    ] {
        let path = dir.join(file);
        assert!(
            written.contains(&path.to_str().unwrap()),
            "{file}: {answer}"
        );
        assert!(path.is_file(), "{file} is not written");
    }
    assert_eq!(written.len(), 13, "{answer}");
    for path in &written {
        assert!(Path::new(path).is_file(), "{path} is not written");
    }
    assert_eq!(
        fs::read_to_string(dir.join("agent-cli.toml"))
            .unwrap()
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect::<Vec<_>>(),
        ["skeleton = 2", "with = []", "release = true"]
    );
    let main = fs::read_to_string(dir.join("crates/demo/src/main.rs")).unwrap();
    assert_eq!(main.lines().count(), 3, "{main}");
    assert!(main.contains("demo::main(std::env::args_os())"), "{main}");
    let release = &answer["findings"][1];
    assert!(
        release["finding"].as_str().unwrap().contains("release"),
        "{answer}"
    );
    assert!(
        release["fix"]
            .as_str()
            .unwrap()
            .contains("agent-cli help release"),
        "{answer}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for script in ["gate.sh", "verify.sh"] {
            let mode = fs::metadata(dir.join(script)).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "{script} is not executable");
        }
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_dry_run_writes_nothing_and_answers_the_same() {
    let dir = scratch("dry-run");
    let (dry, code) = run_json(&["new", "demo", "--dir", dir.to_str().unwrap(), "--dry-run"]);
    assert_eq!(code, 0, "{dry}");
    assert!(!dir.exists(), "--dry-run wrote {}", dir.display());
    let (wet, _) = run_json(&["new", "demo", "--dir", dir.to_str().unwrap()]);
    assert_eq!(dry, wet);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_records_with_and_no_release_and_names_what_it_does_not_write() {
    let dir = scratch("with");
    let (answer, code) = run_json(&[
        "new",
        "demo",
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
        "the fits, then db, serve, jobs and stream: {answer}"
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
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_into_an_empty_directory_writes_there() {
    let dir = scratch("empty");
    fs::create_dir_all(&dir).unwrap();
    let (answer, code) = run_json(&["new", "demo", "--dir", dir.to_str().unwrap()]);
    assert_eq!(code, 0, "{answer}");
    assert!(dir.join("gate.sh").is_file());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn new_refuses_every_fault_at_once_each_with_its_fix_and_writes_nothing() {
    let dir = scratch("refused");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("keep"), "mine").unwrap();
    let (answer, code) = run_json(&[
        "new",
        "Not_a-name-",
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
    let (answer, _) = run_json(&["new", "demo", "--dir", file.to_str().unwrap()]);
    assert_eq!(answer["faults"][0]["code"], "not_a_directory", "{answer}");
    assert_eq!(
        answer["error"], answer["faults"][0]["message"],
        "one fault is the error itself"
    );
    fs::remove_dir_all(&dir).unwrap();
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
        let (answer, code) = run_json(&["new", name, "--dir", "/nonexistent/x", "--dry-run"]);
        assert_eq!(code == 0, takes, "{name:?}: {answer}");
    }
}

/// The skeleton's Rust is as rustfmt writes it for any name, the shortest
/// and the longest, and any capabilities: its gate's `cargo fmt --check`
/// holds whatever the tool is.
#[test]
fn the_skeleton_is_formatted_for_the_shortest_and_the_longest_name() {
    let capabilities = ["db", "serve", "jobs", "stream"];
    let names = ["a".to_owned(), format!("{}c", "ab-".repeat(13))];
    for (name, chosen) in names
        .iter()
        .flat_map(|name| (0..16).map(move |chosen: usize| (name, chosen)))
    {
        let with: Vec<&str> = (0..4)
            .filter(|bit| chosen & (1 << bit) != 0)
            .map(|bit| capabilities[bit])
            .collect();
        let with = with.join(",");
        let dir = scratch(&format!("fmt-{}-{chosen}", name.len()));
        let mut args = vec!["new", name, "--dir", dir.to_str().unwrap()];
        if !with.is_empty() {
            args.extend(["--with", &with]);
        }
        let (answer, code) = run_json(&args);
        assert_eq!(code, 0, "{with}: {answer}");
        let rust: Vec<&str> = answer["written"]
            .as_array()
            .unwrap()
            .iter()
            .map(|path| path.as_str().unwrap())
            .filter(|path| path.ends_with(".rs"))
            .collect();
        let output = Command::new("rustfmt")
            .args(["--check", "--edition", "2024"])
            .args(&rust)
            .output()
            .expect("rustfmt runs");
        assert!(
            output.status.success(),
            "{name} --with {with}:\n{}",
            String::from_utf8_lossy(&output.stdout)
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn new_writes_into_dot_name_without_dir_and_into_the_current_directory_with_dir_dot() {
    let cwd = scratch("cwd");
    fs::create_dir_all(&cwd).unwrap();
    let (answer, code) = json(run_in(&cwd, &["new", "demo"]));
    assert_eq!(
        (code, &answer["written"][0]),
        (0, &serde_json::json!("demo/.gitignore"))
    );
    assert!(cwd.join("demo/gate.sh").is_file());
    let here = cwd.join("demo/crates/demo");
    fs::remove_dir_all(&here).unwrap();
    fs::create_dir_all(&here).unwrap();
    let (answer, code) = json(run_in(&here, &["new", "inner", "--dir", "."]));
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
    let (answer, code) = run_json(&["new", "demo", "--dir", dir.to_str().unwrap()]);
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
    let (answer, code) = run_json(&["new", "demo", "--dir", under.to_str().unwrap()]);
    assert_eq!(code, 1, "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(error.starts_with(under.to_str().unwrap()), "{answer}");
    fs::remove_dir_all(&dir).unwrap();
}
