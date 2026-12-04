//! A Rust source read as code: which of its characters are a comment (line,
//! doc or block) and which a string or character literal, so a rule that
//! reads code for a word is not answered by the same word in prose.

use ra_ap_rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind, tokenize};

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
/// kept, so a line of it is numbered as in `text`. Its tokens are rustc's
/// own, through `ra_ap_rustc_lexer`.
pub fn blanked(text: &str, piece: Piece) -> String {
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
    fn numbers_are_code_not_literals() {
        let source = "let n = 1 + 0x2f + 2.5e3 + 7u8; let s = \"9\";\n";
        assert_eq!(
            blanked(source, Piece::Literal),
            "let n = 1 + 0x2f + 2.5e3 + 7u8; let s =    ;\n"
        );
    }

    #[test]
    fn a_literal_or_comment_left_open_runs_to_the_end() {
        assert_eq!(blanked("x \"open", Piece::Literal), "x      ");
        assert_eq!(blanked("x /* open\ny", Piece::Comment), "x        \n ");
    }
}
