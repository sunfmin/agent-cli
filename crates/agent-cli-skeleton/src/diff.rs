//! What changes in a file of the skeleton, as a unified diff a tool that
//! made the file its own applies (`git apply`, or `patch -p1`, from its
//! root) or reads: what a capability's sections change, both sides from one
//! template, so its lines need no matching; or what one skeleton writes
//! there against another's, two texts matched line by line.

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
    // Each line either keeps: context (` `), removed (`-`) or added (`+`).
    let mut lines: Vec<(char, &str)> = Vec::new();
    for (&(line, was), &(_, is)) in before.iter().zip(after) {
        match (was, is) {
            (true, true) => lines.push((' ', line)),
            (true, false) => lines.push(('-', line)),
            (false, true) => lines.push(('+', line)),
            (false, false) => {}
        }
    }
    hunks(path, &lines)
}

/// The unified diff of `path` from the text `old` to the text `new`: none
/// when they are the same.
pub(crate) fn between(path: &str, old: &str, new: &str) -> Option<String> {
    let old: Vec<&str> = old.split_inclusive('\n').collect();
    let new: Vec<&str> = new.split_inclusive('\n').collect();
    hunks(path, &matched(&old, &new))
}

/// Each line of `old` and `new` in order, signed: kept by both (` `), only
/// in `old` (`-`) or only in `new` (`+`), the kept ones a longest run the
/// two share.
fn matched<'t>(old: &[&'t str], new: &[&'t str]) -> Vec<(char, &'t str)> {
    // `longest[i * width + j]`: how many lines `old[i..]` and `new[j..]`
    // share at most.
    let width = new.len().saturating_add(1);
    let cells = old.len().saturating_add(1).saturating_mul(width);
    let mut longest: Vec<usize> = vec![0; cells];
    let at = |longest: &[usize], i: usize, j: usize| {
        longest
            .get(i.saturating_mul(width).saturating_add(j))
            .copied()
            .unwrap_or(0)
    };
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            let shared = match (old.get(i), new.get(j)) {
                (Some(a), Some(b)) if a == b => {
                    at(&longest, i.saturating_add(1), j.saturating_add(1)).saturating_add(1)
                }
                _ => at(&longest, i.saturating_add(1), j).max(at(&longest, i, j.saturating_add(1))),
            };
            if let Some(cell) = longest.get_mut(i.saturating_mul(width).saturating_add(j)) {
                *cell = shared;
            }
        }
    }
    let mut lines = Vec::new();
    let (mut i, mut j) = (0, 0);
    loop {
        match (old.get(i), new.get(j)) {
            (None, None) => break,
            (Some(a), Some(b)) if a == b => {
                lines.push((' ', *a));
                i = i.saturating_add(1);
                j = j.saturating_add(1);
            }
            // A line only `old` has, where dropping it keeps as many shared
            // lines as adding `new`'s.
            (Some(a), Some(_))
                if at(&longest, i.saturating_add(1), j) >= at(&longest, i, j.saturating_add(1)) =>
            {
                lines.push(('-', *a));
                i = i.saturating_add(1);
            }
            (Some(a), None) => {
                lines.push(('-', *a));
                i = i.saturating_add(1);
            }
            (_, Some(b)) => {
                lines.push(('+', *b));
                j = j.saturating_add(1);
            }
        }
    }
    lines
}

/// Whether `text` holds the change from `old` to `new`: each hunk of their
/// diff, its added lines among its context, is in it, and so is none whose
/// removed lines it still holds among theirs, as `git apply -R --check`
/// finds it, wherever in `text`. A file that took the diff and went on
/// beside it holds it; one still as `old` does not.
pub(crate) fn taken(old: &str, new: &str, text: &str) -> bool {
    let old: Vec<&str> = old.split_inclusive('\n').collect();
    let new: Vec<&str> = new.split_inclusive('\n').collect();
    let lines = matched(&old, &new);
    spans(&lines).into_iter().all(|(start, end)| {
        let hunk = lines.get(start..end).unwrap_or_default();
        let removes = hunk.iter().any(|(sign, _)| *sign == '-');
        text.contains(&side(hunk, '-')) && !(removes && text.contains(&side(hunk, '+')))
    })
}

/// The text of `hunk`'s lines not signed `other`: its new side for `-`, its
/// old for `+`.
fn side(hunk: &[(char, &str)], other: char) -> String {
    let mut text = String::new();
    for (sign, line) in hunk {
        if *sign != other {
            text.push_str(line);
        }
    }
    text
}

/// The lines each hunk of `lines` spans, from its first to past its last:
/// each change with its context, merged where their context meets.
fn spans(lines: &[(char, &str)]) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for (at, (sign, _)) in lines.iter().enumerate() {
        if *sign == ' ' {
            continue;
        }
        let start = at.saturating_sub(CONTEXT);
        let end = at.saturating_add(CONTEXT + 1).min(lines.len());
        match spans.last_mut() {
            Some(last) if start <= last.1 => last.1 = end,
            _ => spans.push((start, end)),
        }
    }
    spans
}

/// The unified diff of `path` whose lines, in order, are `lines`, each
/// signed: none when none is added or removed.
fn hunks(path: &str, lines: &[(char, &str)]) -> Option<String> {
    let spans = spans(lines);
    if spans.is_empty() {
        return None;
    }
    let mut diff = format!("--- a/{path}\n+++ b/{path}\n");
    for (start, end) in spans {
        let earlier = lines.get(..start).unwrap_or_default();
        let hunk = lines.get(start..end).unwrap_or_default();
        diff.push_str(&format!(
            "@@ -{} +{} @@\n",
            range(earlier, hunk, '+'),
            range(earlier, hunk, '-')
        ));
        for (sign, line) in hunk {
            diff.push(*sign);
            diff.push_str(line);
        }
    }
    Some(diff)
}

/// Where `hunk` starts on one side and how many lines it spans there, as
/// its header writes it, `earlier` the lines before it: the side's lines
/// are those not signed `other`. A side it spans no line of starts, as
/// `diff -u` writes it, at the line before.
fn range(earlier: &[(char, &str)], hunk: &[(char, &str)], other: char) -> String {
    let side = |lines: &[(char, &str)]| lines.iter().filter(|(sign, _)| *sign != other).count();
    let len = side(hunk);
    let start = side(earlier).saturating_add(if len == 0 { 0 } else { 1 });
    format!("{start},{len}")
}

#[cfg(test)]
mod tests {
    use super::{between, taken, unified};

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

    /// Two texts matched line by line, as `diff -u` matches them: a line
    /// removed, one changed and one added each a change against the lines
    /// the two share, one hunk where their context meets; the same texts
    /// none.
    #[test]
    fn two_texts_differ_where_they_share_no_line() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
        let new = "a\nc\nd\ne\nf\ng\nh\nI\nj\nk\n";
        assert_eq!(
            between("f", old, new).unwrap(),
            "--- a/f\n+++ b/f\n@@ -1,10 +1,10 @@\n a\n-b\n c\n d\n e\n f\n g\n h\n-i\n+I\n j\n+k\n"
        );
        assert_eq!(between("f", old, old), None);
        assert_eq!(
            between("f", "", "x\n").unwrap(),
            "--- a/f\n+++ b/f\n@@ -0,0 +1,1 @@\n+x\n"
        );
    }

    /// A text still as the old one holds no change; one that took each
    /// hunk, with lines of its own around them, holds it; one that took a
    /// hunk but not another, or added a line the old removed but kept the
    /// old line too, does not.
    #[test]
    fn a_text_holds_a_change_once_it_holds_each_hunk_s_new_side() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n";
        let new = "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\n";
        assert!(!taken(old, new, old));
        assert!(taken(old, new, new));
        assert!(taken(old, new, &format!("own\n{new}own\n")));
        let first_only = "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n";
        assert!(!taken(old, new, first_only));
        let both = "a\nb\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\n";
        assert!(!taken(old, new, both));
        // A removal is taken once the removed line is gone.
        assert!(taken(new, old, old));
        assert!(!taken(new, old, new));
    }
}
