//! A Rust source read as code: which of its characters are a comment (line,
//! doc or block) and which a string or character literal, so a rule that
//! reads code for a word is not answered by the same word in prose.

/// What a character of a source is part of, besides code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// A comment: `//`, `///`, `//!` to the line's end, or `/* … */`, nested.
    Comment,
    /// A string literal, plain, byte, C or raw, or a character literal,
    /// quotes and all.
    Literal,
}

/// `text` with each character of a `piece` blanked to a space, its newlines
/// kept, so a line of it is numbered as in `text`.
pub fn blanked(text: &str, piece: Piece) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    let mut before = '\n';
    while let Some(first) = rest.chars().next() {
        let (length, of) = token(rest, before);
        let (token, after) = rest
            .split_at_checked(length)
            .filter(|(token, _)| !token.is_empty())
            .unwrap_or_else(|| rest.split_at(first.len_utf8()));
        let blank = of == Some(piece);
        kept.extend(
            token
                .chars()
                .map(|c| if blank && c != '\n' { ' ' } else { c }),
        );
        before = token.chars().last().unwrap_or(before);
        rest = after;
    }
    kept
}

/// The length in bytes of the token `rest` starts with, after the character
/// `before`, and the piece it is, `None` for one character of code.
fn token(rest: &str, before: char) -> (usize, Option<Piece>) {
    let word = before.is_alphanumeric() || before == '_';
    let prefixed = |prefix: &str| rest.strip_prefix(prefix).filter(|_| !word);
    let raw = ["r", "br", "cr"].into_iter().find_map(|prefix| {
        let length = raw(prefixed(prefix)?)?;
        Some(length.saturating_add(prefix.len()))
    });
    if let Some(length) = raw {
        return (length, Some(Piece::Literal));
    }
    if rest.starts_with("//") {
        let line = rest.find('\n').unwrap_or(rest.len());
        return (line, Some(Piece::Comment));
    }
    if rest.starts_with("/*") {
        return (block(rest), Some(Piece::Comment));
    }
    let quoted = if rest.starts_with('"') || rest.starts_with("'\\") {
        Some(quoted(rest))
    } else {
        ["b\"", "c\""].into_iter().find_map(|prefix| {
            prefixed(prefix)?;
            rest.get(1..).map(|after| quoted(after).saturating_add(1))
        })
    };
    if let Some(length) = quoted {
        return (length, Some(Piece::Literal));
    }
    let mut chars = rest.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some('\''), Some(c), Some('\'')) => (c.len_utf8().saturating_add(2), Some(Piece::Literal)),
        _ => (0, None),
    }
}

/// The length of the raw string literal `after_r` starts with, after its
/// `r`: its `#`s, its quotes and what they hold; `None` if it starts none,
/// as a raw identifier `r#type` does.
fn raw(after_r: &str) -> Option<usize> {
    let body = after_r.trim_start_matches('#');
    let hashes = after_r.len().saturating_sub(body.len());
    let body = body.strip_prefix('"')?;
    let close = format!("\"{}", "#".repeat(hashes));
    let end = body
        .find(&close)
        .map_or(body.len(), |at| at.saturating_add(close.len()));
    Some(hashes.saturating_add(1).saturating_add(end))
}

/// The length of the literal `rest` starts with, opened by its first
/// character, a quote, and closed by the next one no backslash escapes, or
/// the rest if none is.
fn quoted(rest: &str) -> usize {
    let mut chars = rest.char_indices();
    let quote = chars.next().map_or('"', |(_, c)| c);
    let mut escaped = false;
    for (at, c) in chars {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return at.saturating_add(1);
        }
    }
    rest.len()
}

/// The length of the block comment `rest` starts with, its nested ones
/// within it, or the rest if it is not closed.
fn block(rest: &str) -> usize {
    let mut depth: usize = 0;
    let mut previous = None;
    for (at, c) in rest.char_indices() {
        match (previous, c) {
            (Some('/'), '*') => {
                depth = depth.saturating_add(1);
                previous = None;
            }
            (Some('*'), '/') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at.saturating_add(1);
                }
                previous = None;
            }
            _ => previous = Some(c),
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_blanked_keep_the_code_its_strings_and_its_lines() {
        let source = "/// a \"doc\"\nlet url = \"//x\"; // ssh\n/* a /* nested */ one\n */ let c = '\"'; let s = \"/*\";\n";
        assert_eq!(
            blanked(source, Piece::Comment),
            "           \nlet url = \"//x\";       \n                     \n    let c = '\"'; let s = \"/*\";\n"
        );
    }

    #[test]
    fn literals_blanked_keep_the_code_its_comments_and_its_lifetimes() {
        let source = "f(\"a \\\" stdin\", b\"x\", r#\"q \" stdin\"#, '\\'', 'x', c\"y\"); // \"z\"\nfn g<'a>(r#type: &'a str) {}\n";
        assert_eq!(
            blanked(source, Piece::Literal),
            "f(            ,     ,               ,     ,    ,     ); // \"z\"\nfn g<'a>(r#type: &'a str) {}\n"
        );
    }

    #[test]
    fn a_literal_or_comment_left_open_runs_to_the_end() {
        assert_eq!(blanked("x \"open", Piece::Literal), "x      ");
        assert_eq!(blanked("x /* open\ny", Piece::Comment), "x        \n ");
    }
}
