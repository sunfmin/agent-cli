//! The part of the rule `release` that reads how a `packaging/release.sh` of
//! the tool's own runs cargo-xwin: with a cache of the tree's own, as the
//! skeleton's `xwin()` gives it. cargo-xwin's clang-cl is a link in its
//! cache to the first clang on the caller's PATH, rewritten by each run; in
//! the cache every tree on the host shares, one PATH that finds a clang
//! failing as clang-cl (mise's shim) breaks every tree's Windows C. What a
//! run, a function and a cache of its own look like in a shell script is
//! known only here.

use super::{Drift, RELEASE, Rule};

/// The variable that gives cargo-xwin its cache.
const CACHE: &str = "XWIN_CACHE_DIR";

/// The drift of a `script` that runs `cargo xwin` on a line that is no
/// comment outside a function that sets `XWIN_CACHE_DIR`, naming each such
/// line by its number. A function is read from its header (`name()`,
/// `function name`) until its braces close again; it sets the cache when a
/// line of it, no comment, names `XWIN_CACHE_DIR`.
pub fn unsheltered(script: &str) -> Option<Drift> {
    let mut bare = Vec::new();
    let mut depth = 0usize;
    let mut function: Option<Function> = None;
    for (at, line) in script.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with('#') {
            continue;
        }
        if function.is_none() && header(code) {
            function = Some(Function {
                depth,
                opened: false,
                cached: false,
                runs: Vec::new(),
            });
        }
        let runs = runs_xwin(code).then_some(at + 1);
        let opens = code.matches('{').count();
        depth = (depth + opens).saturating_sub(code.matches('}').count());
        let Some(open) = function.as_mut() else {
            bare.extend(runs);
            continue;
        };
        open.cached |= code.contains(CACHE);
        open.runs.extend(runs);
        open.opened |= opens > 0;
        if open.opened && depth <= open.depth {
            if !open.cached {
                bare.append(&mut open.runs);
            }
            function = None;
        }
    }
    if let Some(open) = function
        && !open.cached
    {
        bare.extend(open.runs);
    }
    if bare.is_empty() {
        return None;
    }
    let lines: Vec<String> = bare.iter().map(ToString::to_string).collect();
    Some(Drift::new(
        Rule::Release,
        format!(
            "{RELEASE} runs `cargo xwin` with the cache every tree on the host shares (no {CACHE} of the tree's own), on line {}: whichever run's PATH finds a clang that fails as clang-cl breaks every tree's Windows C",
            lines.join(", ")
        ),
        format!(
            "run cargo-xwin through a function like `xwin()` in the skeleton's {RELEASE} (agent-cli's own), which sets {CACHE} to the tree's target/cargo-xwin with xcrun's clang first on PATH, as `agent-cli help release` says"
        ),
        &[RELEASE],
    ))
}

/// A function being read: the brace depth at its header, whether its braces
/// opened yet, whether it sets the cache, and the lines it runs cargo-xwin.
struct Function {
    depth: usize,
    opened: bool,
    cached: bool,
    runs: Vec<usize>,
}

/// Whether `code` is a shell function's header: `name()` or `function name`.
fn header(code: &str) -> bool {
    if let Some(rest) = code.strip_prefix("function ") {
        return rest.trim_start().starts_with(named);
    }
    let end = code.find(|c: char| !named(c)).unwrap_or(code.len());
    end > 0 && code[end..].trim_start().starts_with("()")
}

/// Whether `c` may be in a shell function's name.
fn named(c: char) -> bool {
    c.is_ascii_alphanumeric() || ['_', '-', '.', ':'].contains(&c)
}

/// Whether `code` runs `cargo xwin`: the words `cargo` and `xwin`, neither
/// part of a longer word (`cargo-xwin`, `xwin-cache`).
fn runs_xwin(code: &str) -> bool {
    const RUN: &str = "cargo xwin";
    code.match_indices(RUN).any(|(at, _)| {
        let before = code.get(..at).and_then(|head| head.chars().next_back());
        let after = code
            .get(at..)
            .and_then(|from| from.strip_prefix(RUN))
            .and_then(|rest| rest.chars().next());
        before.is_none_or(|c| !named(c)) && after.is_none_or(|c| !named(c))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(script: &str) -> Option<String> {
        unsheltered(script).map(|drift| drift.finding)
    }

    /// dsh-usales-cli's, before its #157: bare `cargo xwin check` and
    /// `build`, each named by its line.
    #[test]
    fn a_bare_cargo_xwin_is_named_by_its_lines() {
        let script = "#!/bin/bash\n# cargo xwin is Windows' builder\ncheck() {\n    cargo xwin check \"${all_in_one[@]}\" --target x86_64-pc-windows-msvc\n}\nfor t in $targets; do\n  cargo xwin build --release\ndone\n";
        let finding = lines(script).unwrap();
        assert!(finding.contains("on line 4, 7:"), "{finding}");
        assert!(
            unsheltered(script)
                .unwrap()
                .fix
                .contains("`agent-cli help release`")
        );
    }

    /// The same runs through a wrapper that gives cargo-xwin a cache of the
    /// tree's own, in either header and brace layout.
    #[test]
    fn a_cargo_xwin_inside_a_function_that_sets_the_cache_is_none() {
        for wrapper in [
            "xwin() {\n    XWIN_CACHE_DIR=$PWD/target/cargo-xwin cargo xwin \"$@\"\n}\n",
            "function xwin\n{\n    export XWIN_CACHE_DIR=\"$PWD/target/cargo-xwin\"\n    if true; then\n        cargo xwin \"$@\"\n    fi\n}\n",
            "xwin() { env XWIN_CACHE_DIR=\"$PWD/target/x\" cargo xwin \"$@\"; }\n",
        ] {
            let script = format!("#!/bin/sh\n{wrapper}xwin check --target \"${{t}}\"\n");
            assert_eq!(lines(&script), None, "{wrapper}");
        }
        // A function that sets no cache shelters nothing, and the next
        // function after one that does is read afresh.
        let script =
            "a() {\n  XWIN_CACHE_DIR=x cargo xwin \"$@\"\n}\nb() {\n  cargo xwin build\n}\n";
        assert!(lines(script).unwrap().contains("on line 5:"));
        // A comment naming the cache sets none.
        let script = "b() {\n  # XWIN_CACHE_DIR is shared\n  cargo xwin build\n}\n";
        assert!(lines(script).unwrap().contains("on line 3:"));
        // A function the script never closes still names its runs.
        assert!(
            lines("b() {\n  cargo xwin build\n")
                .unwrap()
                .contains("on line 2:")
        );
    }

    /// Words that are not a run of cargo-xwin.
    #[test]
    fn cargo_xwin_s_name_is_no_run() {
        let script = "command -v cargo-xwin || cargo install cargo-xwin\n# cargo xwin build\nmycargo xwinx\nmycargo xwin\ncargo xwin-cache\n";
        assert_eq!(lines(script), None);
        // A run after another word on the line is still a run.
        assert!(
            lines("env cargo xwin build\n")
                .unwrap()
                .contains("on line 1:")
        );
    }

    /// Lines that are no function's header open none, so a cache named
    /// outside any function shelters no run after it.
    #[test]
    fn a_cache_outside_a_function_shelters_nothing() {
        for head in ["XWIN_CACHE_DIR=x", "() XWIN_CACHE_DIR=x"] {
            let script = format!("{head}\ncargo xwin build\n");
            assert!(lines(&script).unwrap().contains("on line 2:"), "{head}");
        }
    }

    /// The skeleton's own release.sh, as `new` writes it.
    #[test]
    fn the_skeleton_s_release_sh_is_none() {
        let (.., script, _) = crate::TEMPLATES
            .iter()
            .find(|(path, ..)| *path == RELEASE)
            .unwrap();
        assert!(script.contains("cargo xwin \"$@\""));
        assert_eq!(lines(script), None);
    }
}
