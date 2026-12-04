//! What a capability's sections change in a file of the skeleton, as a
//! unified diff a tool that made the file its own applies (`git apply`, or
//! `patch -p1`, from its root) or reads. Both sides come from one template,
//! so its lines need no matching: each is kept by both choices, by one or by
//! neither.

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
    // The lines each hunk spans, from its first to past its last: each
    // change with its context, merged where their context meets.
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
