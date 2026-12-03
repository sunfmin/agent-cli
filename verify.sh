#!/bin/sh
# Checks the refinement types of every crate that enables Flux (its
# Cargo.toml has `[package.metadata.flux]`), one crate at a time, so the last
# summary Flux prints in each run is that crate's. Needs Homebrew's
# `sunfmin/tap/flux-toolchain`, the newest the tap has: its `cargo-flux`
# brings the `fixpoint`, `z3` and Flux sysroot it was built with, and nothing
# here pins or builds any of them.
#
#   ./verify.sh                 check every Flux crate whole
#   ./verify.sh first           check the functions whose path contains a name
#   ./verify.sh <cargo flux arguments>
#   ./verify.sh --gate          check every Flux crate whole, as gate.sh does
#
# Before each crate it prints `verify: checking <its directory>` on stdout.
#
# With --gate, every function of every Flux crate must be checked: none is
# taken on trust. Flux says so itself, in the summary that ends its run on a
# crate, so an exemption counts however it is written. Flux summarises each
# dependency too: a crate's summary is the last one before its run's
# `build-finished`, the crate being the last one compiled. It holds back each
# crate's report of its slowest functions and says it once Flux has ended,
# green or red.
set -e
cd "$(dirname "$0")"
formula=sunfmin/tap/flux-toolchain
# brew where the PATH has it, or in either place it installs to.
brew=$(command -v brew 2>/dev/null) || brew=
[ -n "$brew" ] || for b in "$HOME/homebrew/bin/brew" /opt/homebrew/bin/brew; do
    [ -x "$b" ] && brew=$b && break
done
if [ -z "$brew" ]; then
    echo "verify: Flux comes from Homebrew's $formula, and no brew is on the PATH, in ~/homebrew or in /opt/homebrew: install Homebrew, then: brew install $formula" >&2
    exit 1
fi
# The tap is read fresh before it is compared with: the newest is the newest
# the tap has now. A host that cannot reach it compares with what it last read.
"$brew" update --quiet >/dev/null 2>&1 ||
    echo "verify: brew update failed: $formula is compared with the tap as this host last read it" >&2
if ! "$brew" list --versions "$formula" 2>/dev/null | grep -q .; then
    echo "verify: $formula is not installed. Install it: brew install $formula" >&2
    exit 1
fi
if "$brew" outdated --quiet "$formula" 2>/dev/null | grep -q .; then
    echo "verify: $formula $("$brew" list --versions "$formula" | cut -d' ' -f2-) is not the newest the tap has. Upgrade it: brew upgrade $formula" >&2
    exit 1
fi
# The tap's cargo-flux comes first, so no cargo-flux an older install left in
# ~/.cargo/bin is the one run: it puts its own fixpoint and z3 first.
# cargo-flux re-invokes `cargo +<its nightly>`, which only rustup's cargo
# understands, and rustup needs some toolchain to start from.
PATH="$("$brew" --prefix "$formula")/bin:$HOME/.cargo/bin:$PATH"
: "${RUSTUP_TOOLCHAIN:=$(rustup toolchain list | head -1 | cut -d' ' -f1)}"
export PATH RUSTUP_TOOLCHAIN
# Every run, the gate's or a hand's, stops a solver query of one function past
# twenty seconds as an error naming it, checks on past it so one run names
# every slow function, and times each, the file of timings kept out of the
# tree: a run is never held up by one query.
FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs -Flog-dir=$PWD/target/flux-log${FLUXFLAGS:+ $FLUXFLAGS}"
export FLUXFLAGS
gate=
[ "${1:-}" != --gate ] || { gate=1 && shift; }
case "${1:-}" in
"" | -* | check) ;;
*) set -- check --only-check="def:$1" ;;
esac
crates=$(LC_ALL=C grep -l '^\[package\.metadata\.flux\]' crates/*/Cargo.toml)
if [ -z "$crates" ]; then
    echo "verify: no crate enables Flux: a pure crate's Cargo.toml has [package.metadata.flux] with enabled = true" >&2
    exit 1
fi
check() {
    for manifest in $crates; do
        echo "verify: checking ${manifest%/Cargo.toml}"
        cargo flux "$@" --manifest-path "$manifest" || return
    done
}
[ -n "$gate" ] || {
    check "$@"
    exit
}
log=$(mktemp)
trap 'rm -f "$log" "$log".*' EXIT
check --message-format=json-render-diagnostics "$@" >"$log" 2>&1 && status=0 || status=$?
awk -v summaries="$log.summaries" -v timings="$log.timings" '
    /^verify: checking / { crate = substr($0, 18); summary = ""; report = ""; next }
    /^\{/ {
        if (/"reason":"build-finished"/) {
            print crate "\t" summary > summaries
            printf "%s:\n%s", crate, (report == "" ? "Flux reported no timings.\n" : report) > timings
        }
        next
    }
    /Timing Report/ { report = ""; in_report = 1 }
    in_report && !/^(───|Total running time:|Functions checked:|Min:|Max:|Mean:|Std\. Dev\.:|Top 5 Functions|• )/ { in_report = 0 }
    in_report { report = report $0 "\n"; next }
    { print > "/dev/stderr" }
    /^summary\./ { summary = $0 }
' "$log"
slowest() {
    echo "verify: what Flux took longest to check, by crate:" >&2
    cat "$log.timings" >&2 2>/dev/null || echo "Flux reported no timings." >&2
}
[ "$status" -eq 0 ] || {
    slowest
    exit "$status"
}
exempt=$(awk -F'\t' '$2 !~ /; 0 trusted; 0 ignored\./ { print "  " $1 ": " ($2 == "" ? "no summary" : $2) }' "$log.summaries")
[ -z "$exempt" ] || {
    echo "verify: a Flux crate must not exempt anything from Flux (no trusted, no ignored), and Flux reports:" >&2
    echo "$exempt" >&2
    slowest
    exit 1
}
slowest
