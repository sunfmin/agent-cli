//! How every command-line tool is built here: the rules, each a topic of
//! `agent-cli`'s manual, and the skill made from that manual.
//!
//! Each topic's Markdown is in two files, each its part's one home: the
//! rules that hold in any language, in `src/help/common/`, which another
//! language's generator reads at a pinned commit of this repository, and
//! their Rust form, in `src/help/`. The manual answers each topic whole, the
//! two in that order. The manual lists the topics in the order to read them;
//! `skills/agent-cli/SKILL.md` is the whole manual under a front matter, and
//! a test of the binary holds it there.

// Flux's refinements of the standard library: without them a slice has no
// length Flux knows of. Both are empty outside Flux.
extern crate flux_alloc;
extern crate flux_core;

use agent_help::{Help, Topic};

agent_help::binary!("agent-cli");

/// The directory of a topic's part under `src/help/`: `common`, the rules in
/// words that name no language, or `rust`, their Rust form.
macro_rules! part {
    (common) => {
        "common/"
    };
    (rust) => {
        ""
    };
}

/// Each topic, in the order the manual lists them: its type, its name, which
/// is also its Markdown's file name, and its parts, in the order the manual
/// answers them.
macro_rules! topics {
    ($($topic:ident $name:literal $($part:ident)+),* $(,)?) => {
        $(
            #[derive(Topic)]
            #[topic(name = $name)]
            $(#[doc = include_str!(concat!("help/", part!($part), $name, ".md"))])+
            pub struct $topic;
        )*

        /// The manual of `command`, the tool's clap command: every rule, as a
        /// topic, in the order to read them, and the constants they name.
        pub fn manual(command: clap::Command) -> Help {
            Help::new(command)$(.topic::<$topic>())*
                .constant("MAX_OPTIONS", agent_help::MAX_OPTIONS)
        }

        /// Each topic's name and its parts, for the tests.
        #[cfg(test)]
        const PARTS: &[(&str, &[&str])] = &[$(($name, &[$(stringify!($part)),+])),*];
    };
}

topics! {
    Beliefs "beliefs" common,
    Crates "crates" common rust,
    Flux "flux" common rust,
    Output "output" common rust,
    Compose "compose" common rust,
    Manual "manual" common rust,
    State "state" common rust,
    Handle "handle" common rust,
    Capabilities "capabilities" common rust,
    Database "database" common rust,
    Serve "serve" common rust,
    Jobs "jobs" common rust,
    Streams "streams" common rust,
    Sessions "sessions" common rust,
    Operators "operators" common rust,
    Support "support" common rust,
    Alignment "alignment" common rust,
    EveryTool "every-tool" common rust,
    Tests "tests" common rust,
    Diagnose "diagnose" common rust,
    Gate "gate" common rust,
    Release "release" rust,
    Words "words" common,
    Checklist "checklist" common rust,
}

#[cfg(test)]
mod tests;
