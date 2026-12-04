//! What a capability's sections change in a file of the skeleton, as a
//! unified diff a tool that made the file its own applies (`git apply`, or
//! `patch -p1`, from its root) or reads. Both sides come from one template,
//! so its lines need no matching: each is kept by both choices, by one or by
//! neither.

use std::collections::VecDeque;

/// Lines of context around each change, as `diff -u` writes them.
const CONTEXT: usize = 3;

/// The unified diff of `path` from the lines `before` keeps to those `after`
/// keeps, both each line of one template with whether it is kept: none when
/// they keep the same.
pub(crate) fn unified(
    path: &str,
    before: &[(&str, bool)],
    after: &[(&str, bool)],
) -> Option<String> {
    let mut hunks = String::new();
    let mut hunk: Option<Hunk> = None;
    // The last lines both keep before a change, and those since the last one.
    let mut leading: VecDeque<&str> = VecDeque::new();
    let mut trailing: Vec<&str> = Vec::new();
    // The number of the next line on each side.
    let (mut old, mut new) = (1usize, 1usize);
    for (&(line, was), &(_, is)) in before.iter().zip(after) {
        match (was, is, hunk.as_mut()) {
            (false, false, _) => {}
            (true, true, None) => {
                old = old.saturating_add(1);
                new = new.saturating_add(1);
                leading.push_back(line);
                if leading.len() > CONTEXT {
                    leading.pop_front();
                }
            }
            (true, true, Some(open)) => {
                old = old.saturating_add(1);
                new = new.saturating_add(1);
                trailing.push(line);
                // Past twice the context, the next change is a hunk of its own.
                if trailing.len() > CONTEXT.saturating_mul(2) {
                    for kept in trailing.iter().take(CONTEXT) {
                        open.line(' ', kept);
                    }
                    hunks.push_str(&open.render());
                    hunk = None;
                    leading = trailing.iter().rev().take(CONTEXT).rev().copied().collect();
                    trailing.clear();
                }
            }
            (was, _, open) => {
                let open = match open {
                    Some(open) => open,
                    None => {
                        let mut opened = Hunk::at(
                            old.saturating_sub(leading.len()),
                            new.saturating_sub(leading.len()),
                        );
                        for kept in leading.drain(..) {
                            opened.line(' ', kept);
                        }
                        hunk.insert(opened)
                    }
                };
                for kept in trailing.drain(..) {
                    open.line(' ', kept);
                }
                if was {
                    open.line('-', line);
                    old = old.saturating_add(1);
                } else {
                    open.line('+', line);
                    new = new.saturating_add(1);
                }
            }
        }
    }
    if let Some(mut open) = hunk {
        for kept in trailing.iter().take(CONTEXT) {
            open.line(' ', kept);
        }
        hunks.push_str(&open.render());
    }
    (!hunks.is_empty()).then(|| format!("--- a/{path}\n+++ b/{path}\n{hunks}"))
}

/// A hunk being written: where it starts on each side, how many lines it
/// spans there, and its lines.
struct Hunk {
    old: usize,
    new: usize,
    old_len: usize,
    new_len: usize,
    body: String,
}

impl Hunk {
    /// A hunk starting at line `old` before and `new` after.
    fn at(old: usize, new: usize) -> Hunk {
        Hunk {
            old,
            new,
            old_len: 0,
            new_len: 0,
            body: String::new(),
        }
    }

    /// Adds `line`, ending in its newline: context (` `), removed (`-`) or
    /// added (`+`).
    fn line(&mut self, sign: char, line: &str) {
        if sign != '+' {
            self.old_len = self.old_len.saturating_add(1);
        }
        if sign != '-' {
            self.new_len = self.new_len.saturating_add(1);
        }
        self.body.push(sign);
        self.body.push_str(line);
    }

    /// The hunk, under its header. A side it spans no line of starts, as
    /// `diff -u` writes it, at the line before.
    fn render(&self) -> String {
        let start = |at: usize, len: usize| if len == 0 { at.saturating_sub(1) } else { at };
        format!(
            "@@ -{},{} +{},{} @@\n{}",
            start(self.old, self.old_len),
            self.old_len,
            start(self.new, self.new_len),
            self.new_len,
            self.body
        )
    }
}

#[cfg(test)]
mod tests {
    use super::unified;

    /// Lines worked by hand: changes seven or more lines apart are hunks
    /// of their own, each with three lines of context, and a side a hunk
    /// spans nothing of starts at the line before.
    #[test]
    fn changes_apart_are_hunks_of_their_own() {
        let lines: Vec<String> = (1..=12).map(|n| format!("{n}\n")).collect();
        let line = |n: usize| lines[n - 1].as_str();
        let mut before: Vec<(&str, bool)> = (1..=12).map(|n| (line(n), true)).collect();
        let mut after = before.clone();
        // 1 added at the top; 11 removed near the end.
        before[0].1 = false;
        after[10].1 = false;
        assert_eq!(
            unified("f", &before, &after).unwrap(),
            "--- a/f\n+++ b/f\n@@ -1,3 +1,4 @@\n+1\n 2\n 3\n 4\n@@ -7,5 +8,4 @@\n 8\n 9\n 10\n-11\n 12\n"
        );
        assert_eq!(
            unified("f", &[("x\n", false)], &[("x\n", true)]).unwrap(),
            "--- a/f\n+++ b/f\n@@ -0,0 +1,1 @@\n+x\n"
        );
        assert_eq!(unified("f", &before, &before), None);
    }
}
