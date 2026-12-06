//! How every command-line tool is built here: the rules, each a topic of
//! `agent-cli`'s manual, and the skill made from that manual.
//!
//! Each topic's Markdown is a file of `src/help/`, its one home. The manual
//! lists them in the order to read them; `skills/agent-cli/SKILL.md` is the
//! whole manual under a front matter, and a test of the binary holds it there.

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
        /// topic, in the order to read them, and the constants they name.
        pub fn manual(command: clap::Command) -> Help {
            Help::new(command)$(.topic::<$topic>())*
                .constant("MAX_OPTIONS", agent_help::MAX_OPTIONS)
        }
    };
}

topics! {
    Beliefs "beliefs",
    Crates "crates",
    Flux "flux",
    Output "output",
    Compose "compose",
    Manual "manual",
    State "state",
    Handle "handle",
    Capabilities "capabilities",
    Database "database",
    Serve "serve",
    Jobs "jobs",
    Streams "streams",
    Sessions "sessions",
    Operators "operators",
    Support "support",
    Alignment "alignment",
    EveryTool "every-tool",
    Tests "tests",
    Diagnose "diagnose",
    Gate "gate",
    Release "release",
    Words "words",
    Checklist "checklist",
}
