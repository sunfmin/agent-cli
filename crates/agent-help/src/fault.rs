//! What a manual reports when it cannot answer: each [`Fault`] a sentence
//! that says how to fix it, and the [`Error`] that names every one found.

use std::fmt;

use crate::{TopicRef, joined};

/// Faults found while answering, each once, in the order found.
#[derive(Default)]
pub(crate) struct Faults(Vec<Fault>);

impl Faults {
    pub(crate) fn push(&mut self, fault: Fault) {
        if !self.0.contains(&fault) {
            self.0.push(fault);
        }
    }

    /// `answer`, unless a fault was found.
    pub(crate) fn or<T>(self, answer: T) -> Result<T, Error> {
        if self.0.is_empty() {
            Ok(answer)
        } else {
            Err(Error { faults: self.0 })
        }
    }
}

/// Why a manual could not answer: every fault it found, each a sentence that
/// says how to fix it, one per line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    faults: Vec<Fault>,
}

impl Error {
    /// Every fault, in the order found; never empty.
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }
}

impl From<Error> for Faults {
    fn from(error: Error) -> Self {
        Self(error.faults)
    }
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        Self {
            faults: vec![fault],
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, fault) in self.faults.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{fault}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

/// One thing wrong with a manual, or with what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// A visible subcommand, and every parent of it, declares no group.
    UngroupedCommand {
        /// As it is run, such as `plans serve`.
        command: String,
    },
    /// `{table:<table>}` names no registered table.
    UnknownTable {
        table: String,
        /// Where it is written, such as `` `plans plan create` ``.
        at: String,
        /// The tables there are.
        tables: Vec<&'static str>,
    },
    /// `{const:<constant>}` names no registered constant.
    UnknownConstant {
        constant: String,
        /// Where it is written.
        at: String,
        /// The constants there are.
        constants: Vec<&'static str>,
    },
    /// `{table:<table>}` is written in a table's help.
    TableInTable {
        table: String,
        /// The table whose help it is in.
        at: String,
    },
    /// A command, the tool's own or a subcommand, hidden or not, has no text.
    NoText {
        /// As it is run, such as `plans serve`.
        command: String,
    },
    /// `[...](help:<topic>)` names no registered topic.
    UnknownLink {
        topic: String,
        /// Where it is written.
        at: String,
        /// The topics there are.
        topics: Vec<&'static str>,
    },
    /// Two topics registered under one name.
    DuplicateTopic { topic: String },
    /// A topic's crate named a binary other than the tool's command.
    ForeignTopic { reference: TopicRef, tool: String },
    /// A command asked for that does not exist.
    UnknownCommand {
        command: String,
        /// The commands there are, hidden ones left out.
        commands: Vec<String>,
    },
    /// A `#` heading in a command's or topic's text, where the manual
    /// writes the title.
    TitleInText {
        /// The heading, as written.
        heading: String,
        /// Where it is written.
        at: String,
    },
    /// A heading in a command's or topic's text that the manual would move
    /// past `######`.
    HeadingTooDeep {
        /// The heading, as written.
        heading: String,
        /// Where it is written.
        at: String,
        /// The deepest level it may be written at there.
        deepest: usize,
    },
    /// A topic whose Markdown does not open with a sentence, its line in the
    /// index.
    NoSentence { topic: String },
    /// A topic named `all`, which `<binary> help all` answers with the whole
    /// manual instead.
    TopicNamedAll { reference: TopicRef },
    /// A command declares a flag of the shared table by hand, not through
    /// its type.
    HandWrittenFlag {
        /// As it is run, such as `plans add`.
        command: String,
        /// The flag, such as `--dry-run`.
        flag: String,
        /// Its type in agent-help, such as `DryRun`.
        shared: &'static str,
    },
    /// A command takes more options of its own than `MAX_OPTIONS`, its
    /// field flags (`FIELDS`) aside.
    TooManyOptions {
        /// As it is run, such as `plans add`.
        command: String,
        /// How many it takes.
        options: usize,
        /// `MAX_OPTIONS`.
        most: usize,
    },
    /// A topic asked for that does not exist.
    UnknownTopic {
        topic: String,
        /// The topics there are.
        topics: Vec<&'static str>,
    },
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::UngroupedCommand { command } => write!(
                f,
                "`{command}` has no group: declare who runs it where it is defined, \
                 with `#[command(next_help_heading = \"...\")]`"
            ),
            Fault::UnknownTable { table, at, tables } => write!(
                f,
                "`{{table:{table}}}` in {at} names no table; the tables are: {}",
                joined(tables)
            ),
            Fault::UnknownConstant {
                constant,
                at,
                constants,
            } => write!(
                f,
                "`{{const:{constant}}}` in {at} names no constant; the constants are: {}",
                joined(constants)
            ),
            Fault::TableInTable { table, at } => write!(
                f,
                "`{{table:{table}}}` in {at}: a table's help names constants, not tables"
            ),
            Fault::NoText { command } => write!(
                f,
                "`{command}` has no text: write its doc comment, and keep it as written \
                 with `#[command(verbatim_doc_comment)]`"
            ),
            Fault::UnknownLink { topic, at, topics } => write!(
                f,
                "`help:{topic}` in {at} names no topic; the topics are: {}",
                joined(topics)
            ),
            Fault::DuplicateTopic { topic } => write!(
                f,
                "topic `{topic}` is added twice: give each topic a name of its own"
            ),
            Fault::ForeignTopic { reference, tool } => write!(
                f,
                "topic `{}` is shown by `{reference}`, but this tool is `{tool}`: \
                 name it `agent_help::binary!(\"{tool}\")`",
                reference.topic()
            ),
            Fault::TitleInText { heading, at } => write!(
                f,
                "`{heading}` in {at} is a title, and the manual writes the title: \
                 start the text's sections from `##`"
            ),
            Fault::HeadingTooDeep {
                heading,
                at,
                deepest,
            } => write!(
                f,
                "`{heading}` in {at} is nested past `######` in the manual: \
                 write it `{}` at most",
                "#".repeat(*deepest)
            ),
            Fault::UnknownCommand { command, commands } => write!(
                f,
                "no command `{command}`; the commands are: {}",
                joined(commands)
            ),
            Fault::NoSentence { topic } => write!(
                f,
                "topic `{topic}` does not open with a sentence, the line the index shows of it: \
                 start its Markdown with one, ended by `.`, `!` or `?`"
            ),
            Fault::TopicNamedAll { reference } => write!(
                f,
                "topic `{}` is named as `{reference}` is, which answers the whole manual: \
                 give it another name",
                reference.topic()
            ),
            Fault::HandWrittenFlag {
                command,
                flag,
                shared,
            } => write!(
                f,
                "`{command}` declares `{flag}` by hand: flatten `agent_help::{shared}` in, \
                 `#[command(flatten)]`, so it means in this tool what it means in every other"
            ),
            Fault::TooManyOptions {
                command,
                options,
                most,
            } => write!(
                f,
                "`{command}` takes {options} options of its own, past {most}: \
                 a new job is a new command, not a flag, and what can be detected is no flag; \
                 a flag that sets one field of the record the command writes goes under \
                 `agent_help::FIELDS`"
            ),
            Fault::UnknownTopic { topic, topics } => {
                write!(f, "no topic `{topic}`; the topics are: {}", joined(topics))
            }
        }
    }
}
