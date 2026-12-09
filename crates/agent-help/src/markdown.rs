//! The structure of a help's Markdown that the manual reads, by
//! CommonMark's rules: its ATX headings, its fenced code blocks, its first
//! sentence and its topic links. Nothing else of Markdown is parsed: a help
//! is kept as its author wrote it.

use crate::fault::{Fault, Faults};

/// The level of a page's title, the heading a text written as a page of its
/// own leaves to the manual.
pub(crate) const TITLE: usize = 1;
/// The deepest heading Markdown has.
const DEEPEST: usize = 6;

/// A heading of `level` naming `title`, ended by a newline.
pub(crate) fn heading(level: usize, title: &str) -> String {
    format!("{} {title}\n", "#".repeat(level))
}

/// `text`, written as a page of its own (its sections from `##`), placed
/// under a heading of level `under`: each heading outside a fenced code block
/// moved down `under - 1` levels, so `##` sits one below `under`. A `#`
/// heading, the title, and one moved past `######` are faults naming `at`.
pub(crate) fn nest(text: &str, under: usize, at: &str, faults: &mut Faults) -> String {
    let shift = under.saturating_sub(TITLE);
    let mut nested = String::with_capacity(text.len());
    let mut fence: Option<Fence> = None;
    for line in text.lines() {
        match &fence {
            Some(open) => {
                if open.closed_by(line) {
                    fence = None;
                }
            }
            None => fence = Fence::opened_by(line),
        }
        match (&fence, atx(line)) {
            (None, Some((indent, level))) => {
                let (before, run) = line.split_at(indent);
                let after = &run[level..];
                if level == TITLE {
                    faults.push(Fault::TitleInText {
                        heading: line.trim().to_owned(),
                        at: at.to_owned(),
                    });
                }
                match level.checked_add(shift).filter(|&l| l <= DEEPEST) {
                    Some(moved) => {
                        nested.push_str(before);
                        nested.push_str(&"#".repeat(moved));
                        nested.push_str(after);
                    }
                    None => {
                        faults.push(Fault::HeadingTooDeep {
                            heading: line.trim().to_owned(),
                            at: at.to_owned(),
                            deepest: DEEPEST.saturating_sub(shift),
                        });
                        nested.push_str(line);
                    }
                }
            }
            _ => nested.push_str(line),
        }
        nested.push('\n');
    }
    nested
}

/// The indent of the ATX heading `line` opens and its level, the length of
/// its `#` run; none when `line` opens no heading. A heading is indented by
/// at most three spaces, and its run of one to six `#` ends the line or is
/// followed by a space or a tab.
#[flux_rs::sig(fn(&str) -> Option<(usize{v: v <= 3}, usize{v: 1 <= v && v <= DEEPEST})>)]
fn atx(line: &str) -> Option<(usize, usize)> {
    let indent = leading(line, b' ');
    if indent > 3 {
        return None;
    }
    let run = &line[indent..];
    let level = leading(run, b'#');
    if level == 0 || level > DEEPEST {
        return None;
    }
    match run[level..].bytes().next() {
        None | Some(b' ' | b'\t') => Some((indent, level)),
        Some(_) => None,
    }
}

/// The opening line of a fenced code block: three or more backticks or
/// tildes.
struct Fence {
    /// The spaces before it.
    indent: usize,
    /// `` ` `` or `~`.
    mark: u8,
    /// How many marks it has.
    length: usize,
}

impl Fence {
    /// The fence `line` opens, none when it opens none.
    fn opened_by(line: &str) -> Option<Self> {
        let indent = leading(line, b' ');
        let mark = line.as_bytes().get(indent).copied()?;
        if mark != b'`' && mark != b'~' {
            return None;
        }
        let length = leading(&line[indent..], mark);
        (length >= 3).then_some(Self {
            indent,
            mark,
            length,
        })
    }

    /// The language its info string names, its first word: `rust,no_run`
    /// is `rust`.
    fn language<'a>(&self, opening: &'a str) -> Option<&'a str> {
        let info = opening.trim_start_matches(' ');
        let info = info.trim_start_matches(self.mark as char);
        info.split([',', ' ']).next()
    }

    /// Whether `line` closes the block: only marks of its kind, at least as
    /// many as it opened with.
    fn closed_by(&self, line: &str) -> bool {
        let content = line.trim_start_matches(' ').trim_end();
        content.len() >= self.length && content.bytes().all(|b| b == self.mark)
    }
}

/// The code of each fenced block in `markdown` whose language is `language`,
/// each line less the fence's indent.
pub(crate) fn fenced(markdown: &str, language: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut lines = markdown.lines();
    while let Some(line) = lines.next() {
        let Some(fence) = Fence::opened_by(line) else {
            continue;
        };
        let mut code = String::new();
        for line in lines.by_ref() {
            if fence.closed_by(line) {
                break;
            }
            let strip = leading(line, b' ').min(fence.indent);
            code.push_str(&line[strip..]);
            code.push('\n');
        }
        if fence.language(line) == Some(language) {
            blocks.push(code);
        }
    }
    blocks
}

/// How many bytes `text` starts with that are `byte`, an ASCII byte. Counted
/// rather than taken as the difference of two lengths, which Flux cannot bound.
fn leading(text: &str, byte: u8) -> usize {
    text.bytes().take_while(|&b| b == byte).count()
}

/// The topic each `[...](help:<topic>)` in `text` names. A topic is written
/// without whitespace; the empty one names none.
pub(crate) fn links(text: &str) -> impl Iterator<Item = &str> {
    text.split("](help:").skip(1).filter_map(|rest| {
        let (topic, _) = rest.split_once(')')?;
        (!topic.contains(|c: char| c.is_whitespace() || c == '(')).then_some(topic)
    })
}

/// The first sentence of `markdown`, the line the index shows of a topic: its
/// first line, which opens a paragraph, up to the first `.`, `!` or `?`
/// outside a code span that ends the line or is followed by a space. None
/// when `markdown` does not open with one.
pub(crate) fn sentence(markdown: &str) -> Option<&str> {
    let line = markdown.lines().next()?;
    let numbered = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let opens_a_block = line.is_empty()
        || line.starts_with([' ', '\t', '>', '|', '<'])
        || atx(line).is_some()
        || Fence::opened_by(line).is_some()
        || ["- ", "* ", "+ "]
            .iter()
            .any(|marker| line.starts_with(marker))
        || (numbered.len() < line.len()
            && (numbered.starts_with(". ") || numbered.starts_with(") ")));
    if opens_a_block {
        return None;
    }
    let mut code = false;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '`' => code = !code,
            '.' | '!' | '?' if !code && matches!(chars.peek(), None | Some((_, ' '))) => {
                return line.get(..=at);
            }
            _ => {}
        }
    }
    None
}
