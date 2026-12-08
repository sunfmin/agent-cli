//! The topics' two parts: each file under `src/help/` is a part of a topic,
//! and each file under `src/help/common/` names no Rust word, nothing only
//! agent-cli's Rust runtime or its own commands hold, and no topic it lacks.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use super::{PARTS, Parts};

/// The topics left whole, in their Rust form alone, each with why it has no
/// rule worth reading in another language.
const WHOLE: &[(&str, &str)] = &[
    (
        "bump",
        "every step of it is cargo's or agent-cli's own: the crates a Rust tool \
         pins, its lock file and cargo's clone of agent-cli; another language's \
         generator has pins of its own",
    ),
    (
        "release",
        "every rule of it is how a Rust tool is built and shipped: `release.sh`, \
         `cargo-zigbuild`, `cargo-xwin` and cargo's targets; another language \
         releases by tools of its own",
    ),
];

/// The words that name Rust or a Rust tool, matched whole and in any case: a
/// language-independent part names none of them. A text is cut into words at
/// every character but a letter or a digit, so `flux_rs` is `flux` and `rs`,
/// and `build.rs` is `build` and `rs`. A topic link's target, `](help:flux)`,
/// is a topic's name, not a word of the text, and is not read.
const RUST_WORDS: &[&str] = &[
    "cargo", "crate", "crates", "flux", "clap", "serde", "rustfmt", "nextest", "rust", "rustup",
    "clippy", "rs", "proptest", "rusqlite", "schemars", "ureq",
];

/// What only agent-cli's Rust form holds, matched anywhere in a line and in
/// any case: its own name, commands and files (`agent-cli new`,
/// `agent-cli.toml`), its runtime's threads, which another language's runtime
/// may run on an async one, and Flux's verify script, which another prover
/// lacks. A common part says what every generator, runtime and prover does.
const RUST_FORM: &[&str] = &[
    "agent-cli",
    "async",
    "synchronous",
    "thread of its own",
    "verify script",
];

fn help() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/help"))
}

/// The names of the Markdown files of `dir`, without `.md`.
fn markdown(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|entry| {
            let path = entry.expect("an entry").path();
            let name = path.file_name()?.to_str()?.strip_suffix(".md")?.to_owned();
            Some(name)
        })
        .collect()
}

/// The topics that have the part `has` reads.
fn with(has: fn(&Parts) -> bool) -> BTreeSet<String> {
    PARTS
        .iter()
        .filter(|(_, parts)| has(parts))
        .map(|(name, _)| (*name).to_owned())
        .collect()
}

#[test]
fn each_file_of_the_help_is_a_part_of_a_topic() {
    assert_eq!(
        markdown(&help().join("common")),
        with(|parts| parts.common),
        "each file of src/help/common/ is the common part of the topic so named in lib.rs's topics!"
    );
    assert_eq!(
        markdown(help()),
        with(|parts| parts.rust),
        "each file of src/help/ is the Rust part of the topic so named in lib.rs's topics!"
    );
}

#[test]
fn a_topic_without_a_common_part_is_left_whole_with_why() {
    let whole: BTreeSet<String> = WHOLE.iter().map(|(name, _)| (*name).to_owned()).collect();
    let all: BTreeSet<String> = PARTS.iter().map(|(name, _)| (*name).to_owned()).collect();
    let without: BTreeSet<String> = all
        .difference(&with(|parts| parts.common))
        .cloned()
        .collect();
    assert_eq!(
        without, whole,
        "a topic with no part in src/help/common/ is named in WHOLE, with why"
    );
}

#[test]
fn a_common_part_names_no_rust_word() {
    let mut found = Vec::new();
    for name in markdown(&help().join("common")) {
        let path = help().join("common").join(format!("{name}.md"));
        let text = fs::read_to_string(&path).expect("a common part is read");
        for (line, words) in text.lines().enumerate() {
            for word in without_link_targets(words).split(|c: char| !c.is_alphanumeric()) {
                if RUST_WORDS.contains(&word.to_lowercase().as_str()) {
                    found.push(format!("common/{name}.md:{}: {word}", line + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a common part names no Rust word; move each to the topic's Rust part, src/help/<topic>.md:\n{}",
        found.join("\n")
    );
}

/// `line` without the target of each topic link in it: `[the prover](help:flux)`
/// is read as `[the prover]`.
fn without_link_targets(line: &str) -> String {
    let mut kept = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("](help:") {
        kept.push_str(&rest[..=at]);
        rest = rest[at..].find(')').map_or("", |end| &rest[at + end + 1..]);
    }
    kept.push_str(rest);
    kept
}

#[test]
fn a_topic_link_s_target_is_not_read_as_a_word() {
    assert_eq!(
        without_link_targets("see [the prover](help:flux) and [state](help:state)."),
        "see [the prover] and [state]."
    );
}

#[test]
fn a_common_part_names_nothing_only_agent_cli_s_rust_form_holds() {
    let mut found = Vec::new();
    for name in markdown(&help().join("common")) {
        let path = help().join("common").join(format!("{name}.md"));
        let text = fs::read_to_string(&path).expect("a common part is read");
        for (line, words) in text.lines().enumerate() {
            let words = without_link_targets(words).to_lowercase();
            for phrase in RUST_FORM {
                if words.contains(phrase) {
                    found.push(format!("common/{name}.md:{}: {phrase}", line + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a common part names nothing only agent-cli's Rust form holds; move each to the topic's Rust part, src/help/<topic>.md, or say it of every generator, runtime or prover:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_common_part_links_only_topics_with_a_common_part() {
    let common = with(|parts| parts.common);
    let mut found = Vec::new();
    for name in markdown(&help().join("common")) {
        let path = help().join("common").join(format!("{name}.md"));
        let text = fs::read_to_string(&path).expect("a common part is read");
        for (line, mut rest) in text.lines().enumerate() {
            while let Some(at) = rest.find("](help:") {
                rest = &rest[at + "](help:".len()..];
                let target = rest.split(')').next().unwrap_or_default();
                if !common.contains(target) {
                    found.push(format!("common/{name}.md:{}: help:{target}", line + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a common part links only a topic that has a common part, which another language's reader of the common parts has:\n{}",
        found.join("\n")
    );
}
