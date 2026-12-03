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

/// Each topic, in the order the manual lists them: its type, then its name,
/// which is also its Markdown's file in `src/help/`.
macro_rules! topics {
    ($($topic:ident $name:literal),* $(,)?) => {
        $(
            #[derive(Topic)]
            #[topic(name = $name)]
            #[doc = include_str!(concat!("help/", $name, ".md"))]
            pub struct $topic;
        )*

        /// The manual of `command`, the tool's clap command: every rule, as a
        /// topic, in the order to read them.
        pub fn manual(command: clap::Command) -> Help {
            Help::new(command)$(.topic::<$topic>())*
        }
    };
}

topics! {
    Beliefs "beliefs",
    Crates "crates",
    Flux "flux",
    Output "output",
    Manual "manual",
    State "state",
    EveryTool "every-tool",
    Tests "tests",
    Gate "gate",
    Release "release",
    Words "words",
    Checklist "checklist",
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
