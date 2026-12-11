//! Cargo reads every `Cargo.toml` in a git dependency's checkout to find the
//! package, so a template named `Cargo.toml` makes every cargo command in a
//! tool that takes agent-help from git print `error:`.

use std::path::Path;

fn manifests(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("read templates") {
        let path = entry.expect("read templates").path();
        if path.is_dir() {
            manifests(&path, found);
        } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
            found.push(path.display().to_string());
        }
    }
}

#[test]
fn no_template_is_named_cargo_toml() {
    let mut found = Vec::new();
    manifests(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("templates"),
        &mut found,
    );
    assert!(
        found.is_empty(),
        "cargo reads these as manifests in a git checkout; name them Cargo.toml.tmpl: {found:?}"
    );
}

/// The block of the skeleton's gate.sh that runs `truefit model`, from its
/// `if` to its `fi`.
fn model_block() -> String {
    let gate = include_str!("../templates/gate.sh");
    let lines: Vec<&str> = gate.lines().collect();
    let run = lines
        .iter()
        .position(|line| line.trim_start().starts_with("truefit model"))
        .expect("gate.sh runs truefit model");
    let start = lines[..run]
        .iter()
        .rposition(|line| line.starts_with("if "))
        .expect("an if before it");
    let end = run
        + lines[run..]
            .iter()
            .position(|line| *line == "fi")
            .expect("a fi after it");
    lines[start..=end].join("\n")
}

/// Whether the block runs `truefit model` in a tree of `files`.
fn runs_model(files: &[(&str, &str)]) -> bool {
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("agent-cli-gate-model-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    for (path, contents) in files {
        std::fs::write(dir.join(path), contents).unwrap();
    }
    std::fs::write(dir.join("bin/truefit"), "#!/bin/sh\ntouch ran\n").unwrap();
    std::process::Command::new("chmod")
        .args(["+x", "bin/truefit"])
        .current_dir(&dir)
        .status()
        .unwrap();
    let script = format!(
        "set -euo pipefail\nPATH=\"$PWD/bin:$PATH\"\n{}\n",
        model_block()
    );
    let status = std::process::Command::new("bash")
        .args(["-c", &script])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success(), "{files:?}");
    let ran = dir.join("ran").exists();
    std::fs::remove_dir_all(&dir).unwrap();
    ran
}

#[test]
fn gate_sh_runs_truefit_model_only_where_no_promotion_stage_does() {
    let model = "[promises]\nsources = []\n\n[[model]]\nname = \"blobs\"\n";
    let fast = "[gate]\nfast = \"./gate.sh\"\n# `slow` holds only what the fast gate lacks\n";
    let slow = "[gate]\nfast = \"./gate.sh\"\nslow = \"./slow.sh\"\n";
    assert!(runs_model(&[("truefit.toml", model)]));
    assert!(runs_model(&[
        ("truefit.toml", model),
        ("factorium.toml", fast)
    ]));
    assert!(!runs_model(&[
        ("truefit.toml", model),
        ("factorium.toml", slow)
    ]));
    assert!(!runs_model(&[(
        "truefit.toml",
        "[promises]\n# [[model]]\n"
    )]));
}
