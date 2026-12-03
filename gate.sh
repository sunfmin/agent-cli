#!/usr/bin/env bash
# The definition of "may land": the same for a person and for factorium, whose
# fast gate it is (factorium.toml).
set -euo pipefail
cd "$(dirname "$0")"

# The whole gate runs on this rustup nightly, whatever the shell that started
# it has on its PATH: a Homebrew `cargo` ahead of rustup's lacks rustup's
# components. Flux itself runs on the nightly its cargo-flux names, whatever
# this one is. Flux's attributes expand to nothing elsewhere, so a release
# still builds on stable.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=nightly-2026-09-25
export PATH RUSTUP_TOOLCHAIN

cargo fmt --all --check

# What verify.sh does with the toolchain, with a stand-in brew and cargo-flux.
sh tests/verify.sh

# Flux runs first, alone, before anything else is built: run beside the tests
# it shares the cores with every one of them, and how long it took says more of
# them than of it. verify.sh stops a solver query of one function past twenty
# seconds as an error naming it, checks on past an error so one run names every
# slow function, and times each function.
#
# Every function of every Flux crate is checked: none is taken on trust. Flux
# says so itself, in the summary that ends its run on a crate, so an exemption
# counts however it is written. Flux summarises each dependency too: verify.sh
# checks one crate per cargo run, so a crate's summary is the last one before
# that run's `build-finished`, the crate being the last one compiled.
#
# The gate holds back each crate's report of its slowest functions and says it
# once Flux has ended, green or red.
flux_log=$(mktemp)
sample=$(mktemp -d)
trap 'rm -rf "$flux_log" "$flux_log".* "$sample"' EXIT
./verify.sh --message-format=json-render-diagnostics >"$flux_log" 2>&1 && flux_status=0 || flux_status=$?
awk -v summaries="$flux_log.summaries" -v timings="$flux_log.timings" '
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
' "$flux_log"
slowest() {
    echo "gate: what Flux took longest to check, by crate:" >&2
    cat "$flux_log.timings" >&2 2>/dev/null || echo "Flux reported no timings." >&2
}
[ "$flux_status" -eq 0 ] || {
    slowest
    exit "$flux_status"
}
exempt=$(awk -F'\t' '$2 !~ /; 0 trusted; 0 ignored\./ { print "  " $1 ": " ($2 == "" ? "no summary" : $2) }' "$flux_log.summaries")
[ -z "$exempt" ] || {
    echo "gate: a Flux crate must not exempt anything from Flux (no trusted, no ignored), and Flux reports:" >&2
    echo "$exempt" >&2
    slowest
    exit 1
}
slowest

cargo clippy --workspace --all-targets --quiet -- -D warnings

# The documents: each registered under its kind, within its budget, and what
# it points at there (`docfit check --help`).
docfit check

# Each declared stand-in answers its cases (`truefit --help`, "truefit
# contract"); none is declared yet, so the first one declared is held here.
truefit contract

# The tests, run by slimfit in place of the repo's own test command: it runs
# them with nextest and holds the change to its baseline (`slimfit help
# factorium`).
slimfit check

# The skeleton `agent-cli new` writes, with no capability, passes its own
# gate as written, so a broken template cannot land. Its agent-help is this
# tree's: the commit the skeleton pins it to is not on GitHub until it lands,
# and cargo fetches a pinned commit even when it is patched.
cargo build --quiet -p agent-cli
target/debug/agent-cli new demo --dir "$sample/demo" >/dev/null
pinned='^agent-help = { git = "https://github.com/sunfmin/agent-cli", rev = "[0-9a-f]*" }$'
grep -q "$pinned" "$sample/demo/Cargo.toml" || {
    echo "gate: the skeleton's Cargo.toml no longer pins agent-help as $pinned: say here how the sample takes this tree's agent-help" >&2
    exit 1
}
sed -i.pinned "s|$pinned|agent-help = { path = \"$PWD/crates/agent-help\" }|" "$sample/demo/Cargo.toml"
CARGO_TARGET_DIR="$PWD/target/sample" "$sample/demo/gate.sh"
