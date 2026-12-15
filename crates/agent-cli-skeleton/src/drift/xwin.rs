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
/// line of it, no comment, names `XWIN_CACHE_DIR`. A run is spelled
/// `cargo xwin`, or composed: `cargo $b` or `cargo $(f …)`, where the script
/// gives that variable or function the word `xwin` ([`gives`]). One composed
/// any other way (`cargo "$@"`, a variable set from another) is not read.
pub fn unsheltered(script: &str) -> Option<Drift> {
    let mut bare: Vec<Run> = Vec::new();
    let mut given: Vec<Source> = Vec::new();
    let mut depth = 0usize;
    let mut function: Option<Function> = None;
    for (at, line) in script.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with('#') {
            continue;
        }
        if function.is_none()
            && let Some(name) = header(code)
        {
            function = Some(Function {
                name,
                depth,
                opened: false,
                cached: false,
                runs: Vec::new(),
            });
        }
        given.extend(gives(code, function.as_ref().map(|open| open.name)));
        let runs = runs(code, at + 1);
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
    let mut lines = Vec::new();
    for run in bare {
        let certain = match run.of {
            None => true,
            Some(source) => given.contains(&source),
        };
        if certain {
            lines.push(run.line.to_string());
        }
    }
    lines.dedup();
    if lines.is_empty() {
        return None;
    }
    Some(Drift::new(
        Rule::Release,
        format!(
            "{RELEASE} runs `cargo xwin` with the cache every tree on the host shares (no {CACHE} of the tree's own), on line {}: whichever run's PATH finds a clang that fails as clang-cl breaks every tree's Windows C",
            lines.join(", ")
        ),
        format!(
            "run cargo-xwin through a function like `xwin()` in the skeleton's {RELEASE} (agent-cli's own), which sets {CACHE} to the tree's target/cargo-xwin with xcrun's clang first on PATH, as `agent-cli help release` says; a line that does not spell `cargo xwin` composes it (`cargo $b` with `b=\"xwin build\"`), so look for other composed runs too, as through `cargo \"$@\"`, which doctor does not read"
        ),
        &[RELEASE],
    ))
}

/// A function being read: its name, the brace depth at its header, whether
/// its braces opened yet, whether it sets the cache, and its runs.
struct Function<'a> {
    name: &'a str,
    depth: usize,
    opened: bool,
    cached: bool,
    runs: Vec<Run<'a>>,
}

/// A line that runs cargo-xwin: for certain, or when the script gives `of`,
/// what the line takes cargo's subcommand from, the word `xwin`.
struct Run<'a> {
    line: usize,
    of: Option<Source<'a>>,
}

/// What a script composes a command from, by its name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source<'a> {
    Variable(&'a str),
    Function(&'a str),
}

/// The name in a shell function's header, `name()` or `function name`.
fn header(code: &str) -> Option<&str> {
    if let Some(rest) = code.strip_prefix("function ") {
        return Some(leading(rest.trim_start(), named)).filter(|name| !name.is_empty());
    }
    let name = leading(code, named);
    let rest = code.strip_prefix(name)?;
    (!name.is_empty() && rest.trim_start().starts_with("()")).then_some(name)
}

/// The longest head of `text` whose every character is `of`.
fn leading(text: &str, of: fn(char) -> bool) -> &str {
    text.split(|c: char| !of(c)).next().unwrap_or("")
}

/// Whether `c` may be in a shell function's name.
fn named(c: char) -> bool {
    c.is_ascii_alphanumeric() || ['_', '-', '.', ':'].contains(&c)
}

/// Whether `c` may be in a shell variable's name.
fn variable(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// What stands before and after each `word` in `code` that is no part of a
/// longer one (`cargo-xwin`, `xwin-cache`).
fn around<'a>(code: &'a str, word: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    code.match_indices(word).filter_map(move |(at, _)| {
        let (before, from) = code.split_at_checked(at)?;
        let after = from.strip_prefix(word)?;
        (!before.ends_with(named) && !after.starts_with(named)).then_some((before, after))
    })
}

/// The runs of cargo-xwin in `code`, the script's `line`: each
/// `cargo xwin`, and each `cargo` whose subcommand is a variable's
/// (`cargo $b`, `cargo "${b[@]}"`) or a function's answer (`cargo $(f …)`).
fn runs(code: &str, line: usize) -> Vec<Run<'_>> {
    let mut runs = Vec::new();
    for (_, after) in around(code, "cargo") {
        let word = after.trim_start();
        let of = if leading(word, named) == "xwin" {
            None
        } else if let Some(from) = word.strip_prefix('"').unwrap_or(word).strip_prefix('$') {
            Some(match from.strip_prefix('(') {
                Some(call) => Source::Function(leading(call.trim_start(), named)),
                None => Source::Variable(leading(from.strip_prefix('{').unwrap_or(from), variable)),
            })
        } else {
            continue;
        };
        runs.push(Run { line, of });
    }
    runs
}

/// What `code` gives a command that begins with the word `xwin`: the
/// variable it assigns it to (`b="xwin build"`, `b=(xwin build)`), or the
/// `function` it is in, which answers it (`echo "xwin build"`, or any other
/// string that begins so).
fn gives<'a>(code: &'a str, function: Option<&'a str>) -> impl Iterator<Item = Source<'a>> {
    around(code, "xwin").filter_map(move |(before, _)| {
        let head = before.strip_suffix(['"', '\'']).unwrap_or(before);
        let value = head.strip_suffix('(').unwrap_or(head);
        if let Some(target) = value.strip_suffix('=') {
            let name = target.rsplit(|c: char| !variable(c)).next()?;
            (!name.is_empty()).then_some(Source::Variable(name))
        } else if head.len() < before.len() || head.trim_end().ends_with("echo") {
            function.map(Source::Function)
        } else {
            None
        }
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

    /// Runs that never spell `cargo xwin`: lightbox's, whose subcommand is a
    /// variable's, and inspectvideo's, a function's answer. Each is named by
    /// the line that says `cargo`, and the fix says what to look for there.
    #[test]
    fn a_composed_run_is_named_by_its_cargo_line() {
        let script = "build_line() {\n    case \"$1\" in\n    *-linux-*) b=zigbuild ;;\n    *-windows-*) b=\"xwin build\" ;;\n    *) b=build ;;\n    esac\n    echo \"cargo $b --release --locked --quiet -p $NAME $FEATURES --target $1\"\n}\n$(build_line \"$(target \"$p\")\")\n";
        let drift = unsheltered(script).unwrap();
        assert!(drift.finding.contains("on line 7:"), "{}", drift.finding);
        assert!(drift.fix.contains("`cargo $b`"), "{}", drift.fix);
        let builder = "builder() {\n    case \"$1\" in\n    linux-*) echo zigbuild ;;\n    windows-*) echo \"xwin build\" ;;\n    esac\n}\n";
        let script = format!("{builder}cargo $(builder \"$p\") --release\n");
        assert!(lines(&script).unwrap().contains("on line 7:"));
        for composed in [
            "b=xwin\ncargo \"$b\" build\n",
            "b='xwin build'\ncargo ${b} --release\n",
            "b=(xwin build)\ncargo \"${b[@]}\"\n",
            "b() { echo xwin; }\ncargo \"$(b)\" build\n",
        ] {
            assert!(
                lines(composed).unwrap().contains("on line 2:"),
                "{composed}"
            );
        }
        // A line that runs it twice is named once.
        let script = "b=xwin\ncargo xwin check && cargo $b build\n";
        assert!(lines(script).unwrap().contains("on line 2:"));
    }

    /// A `cargo $…` that is given no `xwin`, beside the words of a script
    /// moved to an `xwin()` as the fix says; and a composed run in a
    /// function that sets the cache.
    #[test]
    fn a_cargo_of_another_subcommand_is_no_run() {
        let builder = "builder() {\n    case \"$1\" in\n    windows-*) echo \"xwin build\" ;;\n    *) b=build; echo \"cargo $b\" ;;\n    esac\n}\n";
        for other in [
            "$(builder \"$p\") --release\n",
            "cargo $(target) build\n",
            "cargo $builder build\n",
            "cargo \"$@\"\n",
            "b[0]=xwin\ncargo \"$@\"\n",
            "c=\"xwin-cache\"\ncargo $c\n",
        ] {
            assert_eq!(lines(&format!("{builder}{other}")), None, "{other}");
        }
        let cached = "x() {\n  b=\"xwin build\"\n  XWIN_CACHE_DIR=$PWD/target/x cargo $b\n}\n";
        assert_eq!(lines(cached), None);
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
