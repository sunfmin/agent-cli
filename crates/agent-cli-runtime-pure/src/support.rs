//! What a tool's support decides (`agent-cli help support`): how much a
//! user's feedback may hold, what a ticket's state becomes, and who may
//! call which of its commands.

use crate::Refusal;

/// The most a piece of feedback and a reply may hold: a tool keeps these,
/// or lowers them with [`Limits::lowered`], never raises them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The longest feedback or reply, in characters.
    pub text: usize,
    /// The most screenshots one piece of feedback takes.
    pub screenshots: usize,
    /// The largest file feedback takes, a screenshot or its diagnostics,
    /// in bytes.
    pub file: u64,
}

/// The limits of support unless a tool lowers them: 4000 characters, 5
/// screenshots and one diagnostics file, each file at most 8 MiB.
pub const LIMITS: Limits = Limits {
    text: 4000,
    screenshots: 5,
    file: 8 * 1024 * 1024,
};

impl Limits {
    /// These limits, each lowered to the one given where it is lower: a
    /// tool may hold its users to less, never to more.
    pub const fn lowered(self, text: usize, screenshots: usize, file: u64) -> Limits {
        Limits {
            text: if text < self.text { text } else { self.text },
            screenshots: if screenshots < self.screenshots {
                screenshots
            } else {
                self.screenshots
            },
            file: if file < self.file { file } else { self.file },
        }
    }
}

/// A file attached to feedback, as the runtime read it: its name, its
/// content type and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attaching<'a> {
    pub name: &'a str,
    pub content_type: &'a str,
    pub bytes: u64,
}

/// `text`, trimmed, if it is some text of at most the limit's characters:
/// `empty_text` or `text_too_long` otherwise, `what` naming it (`feedback`,
/// `reply`).
pub fn text_of(limits: Limits, what: &str, text: &str) -> Result<String, Refusal> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refusal::EmptyText {
            what: what.to_owned(),
        });
    }
    if text.chars().count() > limits.text {
        return Err(Refusal::TextTooLong {
            what: what.to_owned(),
            limit: limits.text,
        });
    }
    Ok(text.to_owned())
}

/// Whether feedback may take `screenshots` and `diagnostics`: at most the
/// limit's screenshots, each an image, and each file at most the limit's
/// bytes.
pub fn admits_files(
    limits: Limits,
    screenshots: &[Attaching<'_>],
    diagnostics: Option<Attaching<'_>>,
) -> Result<(), Refusal> {
    if screenshots.len() > limits.screenshots {
        return Err(Refusal::TooManyScreenshots {
            given: screenshots.len(),
            limit: limits.screenshots,
        });
    }
    for file in screenshots.iter().chain(diagnostics.iter()) {
        if file.bytes > limits.file {
            return Err(Refusal::TooLarge {
                what: format!("the file {}", file.name),
                limit: limits.file,
            });
        }
    }
    for file in screenshots {
        if !file.content_type.starts_with("image/") {
            return Err(Refusal::NotAnImage {
                name: file.name.to_owned(),
                content_type: file.content_type.to_owned(),
            });
        }
    }
    Ok(())
}

/// Where a ticket stands: open until support replies, answered once it
/// has, closed when support closed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    Answered,
    Closed,
}

impl State {
    /// Every state, in the order a ticket goes through them.
    pub const ALL: [State; 3] = [State::Open, State::Answered, State::Closed];

    /// The state's name, as the store holds it and a command takes it.
    pub fn name(self) -> &'static str {
        match self {
            State::Open => "open",
            State::Answered => "answered",
            State::Closed => "closed",
        }
    }

    /// The state `name` names.
    pub fn named(name: &str) -> Option<State> {
        match name {
            "open" => Some(State::Open),
            "answered" => Some(State::Answered),
            "closed" => Some(State::Closed),
            _ => None,
        }
    }

    /// The state once support replied: answered, unless it was closed,
    /// which a reply leaves closed.
    pub fn replied(self) -> State {
        match self {
            State::Closed => State::Closed,
            State::Open | State::Answered => State::Answered,
        }
    }
}

/// Who calls a command of support, as the tool says from its own caller:
/// a user by their id, an operator, or anyone, the caller of an open
/// command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    User(String),
    Operator,
    Anyone,
}

/// The user who sends feedback or marks a message of theirs read: only a
/// user does, `forbidden` for any other caller.
pub fn user_of<'a>(who: &'a Who, what: &str) -> Result<&'a str, Refusal> {
    match who {
        Who::User(user) => Ok(user),
        Who::Operator | Who::Anyone => Err(Refusal::Forbidden {
            message: format!("{what} is a user's, sent with their session"),
        }),
    }
}

/// Whether `who` may read and answer tickets: only an operator, whose
/// role the operators' dispatch checked; `forbidden` for a user or anyone.
pub fn operator_only(who: &Who) -> Result<(), Refusal> {
    match who {
        Who::Operator => Ok(()),
        Who::User(_) | Who::Anyone => Err(Refusal::Forbidden {
            message: "only an operator reads, answers and closes tickets".to_owned(),
        }),
    }
}

/// The user whose inbox `who` reads, `asked` the one it names (`--user`):
/// a user reads their own, and names no other; an operator names the
/// user. `forbidden` for a user who names another, or anyone; `usage` for
/// an operator who names none.
pub fn inbox_of(who: &Who, asked: Option<&str>) -> Result<String, Refusal> {
    match (who, asked) {
        (Who::User(user), None) => Ok(user.clone()),
        (Who::User(user), Some(asked)) if asked == user => Ok(user.clone()),
        (Who::Operator, Some(asked)) => Ok(asked.to_owned()),
        (Who::Operator, None) => Err(Refusal::NoUser),
        (Who::User(_) | Who::Anyone, _) => Err(Refusal::Forbidden {
            message: "a user reads only their own inbox".to_owned(),
        }),
    }
}
