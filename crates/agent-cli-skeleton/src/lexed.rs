//! A Rust source read as code: which of its characters are a comment (line,
//! doc or block) and which a string or character literal, so a rule that
//! reads code for a word is not answered by the same word in prose.

use crate::Tree;
use ra_ap_rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind, tokenize};

/// A source of the tool's own crates as code, its tests aside, which drive
/// what they like: every line is numbered as in the file.
pub struct Source {
    pub path: String,
    /// Its comments and its test items blanked, as [`untested`] does.
    pub code: String,
    /// `code` with its literals blanked too: a word of it is code's, never
    /// a string's.
    pub bare: String,
}

/// Each source of the tool's own crates, at `src/` or `crates/*/src/`; their
/// test crates are none.
pub fn sources(tree: &impl Tree) -> Vec<Source> {
    let mut dirs = vec![String::from("src")];
    for krate in tree.entries("crates") {
        dirs.push(format!("crates/{krate}/src"));
    }
    let mut sources = Vec::new();
    for dir in dirs {
        for (path, text) in files(tree, dir) {
            let code = untested(&text);
            let bare = blanked(&code, Piece::Literal);
            sources.push(Source { path, code, bare });
        }
    }
    sources
}

/// Each Rust file under `dir`, by path, with what it holds.
pub fn files(tree: &impl Tree, dir: String) -> Vec<(String, String)> {
    let mut dirs = vec![dir];
    let mut found = Vec::new();
    while let Some(dir) = dirs.pop() {
        for entry in tree.entries(&dir) {
            let path = format!("{dir}/{entry}");
            if !entry.ends_with(".rs") {
                dirs.push(path);
            } else if let Some(text) = tree.read(&path) {
                found.push((path, text));
            }
        }
    }
    found.sort();
    found
}

/// What a character of a source is part of, besides code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// A comment: `//`, `///`, `//!` to the line's end, or `/* … */`, nested.
    Comment,
    /// A string literal, plain, byte, C or raw, or a character literal,
    /// quotes and all.
    Literal,
}

/// `text` with each character of a `piece` blanked to a space, its newlines
/// kept, so a line of it is numbered as in `text`. Its tokens are rustc's
/// own, through `ra_ap_rustc_lexer`.
fn blanked(text: &str, piece: Piece) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    for token in tokenize(text, FrontmatterAllowed::No) {
        let length = usize::try_from(token.len).unwrap_or(rest.len());
        let (token_text, after) = rest.split_at_checked(length).unwrap_or((rest, ""));
        let blank = piece_of(token.kind) == Some(piece);
        kept.extend(
            token_text
                .chars()
                .map(|c| if blank && c != '\n' { ' ' } else { c }),
        );
        rest = after;
    }
    kept.push_str(rest);
    kept
}

/// `text` with its comments and its literals blanked, as `blanked` does.
pub fn bare(text: &str) -> String {
    blanked(&blanked(text, Piece::Comment), Piece::Literal)
}

/// Whether `c` is a character of an identifier.
pub fn in_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// The identifiers of `code` but `let` and `mut`, the words of a binding.
pub fn identifiers(code: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in code.char_indices().chain([(code.len(), ' ')]) {
        let word = in_word(c);
        match start {
            None if word => start = Some(at),
            Some(from) if !word => {
                start = None;
                let found = code.get(from..at).unwrap_or_default();
                let ident = !found.starts_with(|c: char| c.is_ascii_digit());
                if ident && !matches!(found, "let" | "mut") {
                    words.push(found);
                }
            }
            _ => {}
        }
    }
    words
}

/// `text` with its comments blanked, as `blanked` does, and each item under
/// `#[cfg(test)]` blanked too, attribute and all: up to its `;`, or to the
/// brace that closes its body (and a `;` right after). The code after such
/// an item is kept, and every line is numbered as in `text`. An attribute
/// or a brace in a comment or a literal is none.
fn untested(text: &str) -> String {
    const TEST: &str = "#[cfg(test)]";
    let code = blanked(text, Piece::Comment);
    let bare = blanked(&code, Piece::Literal);
    let mut kept = String::with_capacity(code.len());
    // How much of `TEST` the code just read ends with, outside a test item.
    let mut matched = 0;
    // Inside a test item: its open brackets, and whether its body closed.
    let mut hiding: Option<(usize, bool)> = None;
    for (c, b) in code.chars().zip(bare.chars()) {
        if let Some((depth, closed)) = hiding {
            let ends_here = closed && !b.is_whitespace();
            if !ends_here || b == ';' {
                kept.push(if c == '\n' { c } else { ' ' });
                hiding = match b {
                    ';' if depth == 0 => None,
                    '{' | '(' | '[' => Some((depth.saturating_add(1), closed)),
                    '}' if depth == 1 => Some((0, true)),
                    '}' | ')' | ']' => Some((depth.saturating_sub(1), closed)),
                    _ => Some((depth, closed)),
                };
                continue;
            }
            hiding = None;
        }
        kept.push(c);
        matched = if TEST.chars().nth(matched) == Some(b) {
            matched.saturating_add(1)
        } else {
            usize::from(b == '#')
        };
        if matched == TEST.len() {
            kept.truncate(kept.len().saturating_sub(TEST.len()));
            kept.push_str(&" ".repeat(TEST.len()));
            matched = 0;
            hiding = Some((0, false));
        }
    }
    kept
}

/// The piece a token of `kind` is, `None` for code.
fn piece_of(kind: TokenKind) -> Option<Piece> {
    match kind {
        TokenKind::LineComment { .. } | TokenKind::BlockComment { .. } => Some(Piece::Comment),
        TokenKind::Literal { kind, .. } => match kind {
            LiteralKind::Int { .. } | LiteralKind::Float { .. } => None,
            _ => Some(Piece::Literal),
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each case: its name, the piece blanked, the source and what is left.
    #[test]
    fn a_piece_blanked_keeps_the_rest_and_the_lines() {
        for (name, piece, source, left) in [
            (
                "comments blanked keep the code, its strings and its lines",
                Piece::Comment,
                "/// a \"doc\"\nlet url = \"//x\"; // ssh\n/* a /* nested */ one\n */ let c = '\"'; let s = \"/*\";\n",
                "           \nlet url = \"//x\";       \n                     \n    let c = '\"'; let s = \"/*\";\n",
            ),
            (
                "literals blanked keep the code, its comments and its lifetimes",
                Piece::Literal,
                "f(\"a \\\" stdin\", b\"x\", r#\"q \" stdin\"#, '\\'', 'x', c\"y\"); // \"z\"\nfn g<'a>(r#type: &'a str) {}\n",
                "f(            ,     ,               ,     ,    ,     ); // \"z\"\nfn g<'a>(r#type: &'a str) {}\n",
            ),
            (
                "numbers are code, not literals",
                Piece::Literal,
                "let n = 1 + 0x2f + 2.5e3 + 7u8; let s = \"9\";\n",
                "let n = 1 + 0x2f + 2.5e3 + 7u8; let s =    ;\n",
            ),
            (
                "a literal left open runs to the end",
                Piece::Literal,
                "x \"open",
                "x      ",
            ),
            (
                "a comment left open runs to the end",
                Piece::Comment,
                "x /* open\ny",
                "x        \n ",
            ),
        ] {
            assert_eq!(blanked(source, piece), left, "{name}");
        }
    }

    /// Each case: its name, the source and what is left of it once its
    /// test items are blanked.
    #[test]
    fn a_test_item_is_blanked_and_the_code_after_it_kept() {
        for (name, source, left) in [
            (
                "a function",
                "#[cfg(test)]\nfn helper() { if x { tx.commit(); } }\nfn write() { tx.commit(); }\n",
                "            \n                                     \nfn write() { tx.commit(); }\n",
            ),
            (
                "up to its `;`, brackets and all; a `use` group and its `;`",
                "#[cfg(test)]\nconst N: [u8; 2] = [1, 2];\nfn a() {}\n#[cfg(test)] use x::{y, z};\nfn b() {}\n",
                "            \n                          \nfn a() {}\n                           \nfn b() {}\n",
            ),
            (
                "further attributes are part of the item",
                "#[cfg(test)]\n#[derive(Debug)]\nstruct T { a: u8 }\nfn c() {}\n",
                "            \n                \n                  \nfn c() {}\n",
            ),
            (
                "a test module last is blanked to the end",
                "fn main() {}\n#[cfg(test)]\nmod tests {\n    fn t() { x(); }\n}\n",
                "fn main() {}\n            \n           \n                   \n \n",
            ),
            (
                "a brace in a literal or comment is none",
                "#[cfg(test)]\nfn h() { let s = \"}\"; let c = '}'; /* } */ }\nfn w() {}\n",
                "            \n                                            \nfn w() {}\n",
            ),
            (
                "an attribute in a literal or comment is none",
                "// #[cfg(test)]\nlet s = \"#[cfg(test)]\";\nfn w() {}\n",
                "               \nlet s = \"#[cfg(test)]\";\nfn w() {}\n",
            ),
        ] {
            assert_eq!(untested(source), left, "{name}");
        }
    }
}
