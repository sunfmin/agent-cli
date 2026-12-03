//! How every command-line tool is built here: the rules, each a topic of
//! `agent-cli`'s manual, and the skill made from that manual.
//!
//! Each topic's Markdown is a file of `src/help/`, its one home. The manual
//! lists them in the order to read them; `skills/agent-cli/SKILL.md` is
//! [`skill`] of the whole manual, and a test of the binary holds it there.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use agent_help::{Help, Topic};

agent_help::binary!("agent-cli");

#[derive(Topic)]
#[topic(name = "beliefs")]
#[doc = include_str!("help/beliefs.md")]
pub struct Beliefs;

#[derive(Topic)]
#[topic(name = "crates")]
#[doc = include_str!("help/crates.md")]
pub struct Crates;

#[derive(Topic)]
#[topic(name = "flux")]
#[doc = include_str!("help/flux.md")]
pub struct Flux;

#[derive(Topic)]
#[topic(name = "output")]
#[doc = include_str!("help/output.md")]
pub struct Output;

#[derive(Topic)]
#[topic(name = "manual")]
#[doc = include_str!("help/manual.md")]
pub struct Manual;

#[derive(Topic)]
#[topic(name = "state")]
#[doc = include_str!("help/state.md")]
pub struct State;

#[derive(Topic)]
#[topic(name = "every-tool")]
#[doc = include_str!("help/every-tool.md")]
pub struct EveryTool;

#[derive(Topic)]
#[topic(name = "tests")]
#[doc = include_str!("help/tests.md")]
pub struct Tests;

#[derive(Topic)]
#[topic(name = "gate")]
#[doc = include_str!("help/gate.md")]
pub struct Gate;

#[derive(Topic)]
#[topic(name = "release")]
#[doc = include_str!("help/release.md")]
pub struct Release;

#[derive(Topic)]
#[topic(name = "words")]
#[doc = include_str!("help/words.md")]
pub struct Words;

#[derive(Topic)]
#[topic(name = "checklist")]
#[doc = include_str!("help/checklist.md")]
pub struct Checklist;

/// The manual of `command`, the tool's clap command: every rule, as a topic,
/// in the order to read them.
pub fn manual(command: clap::Command) -> Help {
    Help::new(command)
        .topic::<Beliefs>()
        .topic::<Crates>()
        .topic::<Flux>()
        .topic::<Output>()
        .topic::<Manual>()
        .topic::<State>()
        .topic::<EveryTool>()
        .topic::<Tests>()
        .topic::<Gate>()
        .topic::<Release>()
        .topic::<Words>()
        .topic::<Checklist>()
}

/// The command that rewrites `skills/agent-cli/SKILL.md` from the binary;
/// the test that holds the file to it names it when the two differ.
pub const REWRITE: &str = "AGENT_CLI_SKILL=write cargo test -p agent-cli --test skill";

/// The skill's name and the description that makes it trigger.
const NAME_AND_DESCRIPTION: &str = "\
name: agent-cli
description: How every command-line tool (CLI) is built here — in Rust, read first by an AI agent, with pure crates checked by Flux, a thin effect layer, help as the only manual, one JSON object on stdout, no state in the process, released for macOS, Linux and Windows through Homebrew and Scoop. Use whenever the user wants to build or design a new CLI or command-line tool, whatever it does and whether or not they mention agents or Rust, wants a new subcommand, or is deciding a CLI's output, errors, help or release. Load it together with any general design skill, since it fixes the language and structure those leave open.
";

/// The skill `skills/agent-cli/SKILL.md` holds: its front matter, saying it
/// is generated and by what, then a blank line and `manual`, what
/// `agent-cli help all` prints.
pub fn skill(manual: &str) -> String {
    format!(
        "---\n# Generated from `agent-cli help all`; never edit it by hand: change the help, then run `{REWRITE}`.\n{NAME_AND_DESCRIPTION}---\n\n{manual}"
    )
}
