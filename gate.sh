#!/usr/bin/env bash
# The definition of "may land": the same for a person and for factorium, whose
# fast gate it is (factorium.toml).
set -euo pipefail
cd "$(dirname "$0")"

# The whole gate runs on rustup's nightly that the installed flux-toolchain
# names, the one Flux runs on, whatever the shell that started it has on its
# PATH: a Homebrew `cargo` ahead of rustup's lacks rustup's components. It
# moves when the toolchain moves; verify.sh refuses one rustup lacks, naming
# the line that installs it. Flux's attributes expand to nothing elsewhere, so
# a release still builds on stable.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)
export PATH RUSTUP_TOOLCHAIN

cargo fmt --all --check

# Every tracked Cargo.toml is a workspace member's manifest: cargo parses
# every file so named in a git dependency, a template too.
sh tests/manifests.sh

# What verify.sh does with the toolchain, with a stand-in brew and cargo-flux.
sh tests/verify.sh

# The Postgres agent-cli-runtime's `postgres` tests start clusters of: the
# major version tests/postgres.sh names, or it refuses naming the install.
sh tests/postgres.sh >/dev/null

# Flux runs first, alone, before anything else is built: run beside the tests
# it shares the cores with every one of them, and how long it took says more of
# them than of it. verify.sh stops a solver query of one function past twenty
# seconds as an error naming it, checks on past an error so one run names every
# slow function, and times each function; with --gate it fails unless every
# function of every Flux crate is checked, none trusted or ignored.
./verify.sh --gate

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

# The skeleton `agent-cli new` writes passes its own gate as written, so a
# broken template cannot land: the bare sample, with no capability, and the
# full one on each store, SQLite's `db` and `postgres`, with the other three,
# whose gate also runs its tests against a server, from its client build and
# from its all-in-one build; the Postgres one's on throwaway clusters, as the
# runtime's tests are. Their agent-help and
# agent-cli-runtime are this tree's: the commit the skeleton pins them to is
# not on GitHub until it lands, and cargo fetches a pinned commit even when
# it is patched.
#
# `new` itself runs slimfit init in the sample, which builds it as written,
# pinned to this tree's commit: git fetches it from this checkout instead of
# GitHub. It runs the real rolesmith, slimfit, docfit and truefit, and the
# sample's gate holds what they wrote.
#
# The samples are made at the same path on every run, one per checkout: the
# cargo cargo-flux runs keeps its build directory under ~/.cargo/targets by
# the workspace's path, whatever CARGO_TARGET_DIR says, so a sample at a new
# path each run builds every dependency again under Flux, and leaves one more
# of those directories behind.
samples="${TMPDIR:-/tmp}/agent-cli-gate-$(printf %s "$PWD" | shasum | cut -c1-12)"
rm -rf "$samples"
mkdir -p "$samples"
trap 'rm -rf "$samples"' EXIT
cargo build --quiet -p agent-cli
pinned='^\([a-z-]*\) = { git = "https://github.com/sunfmin/agent-cli", rev = "[0-9a-f]*" }$'
# Writes the sample at $1 with the rest as `new`'s arguments.
make_sample() {
    sample=$1
    shift
    CARGO_TARGET_DIR="$PWD/target/sample" CARGO_NET_GIT_FETCH_WITH_CLI=true \
        GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.file://$PWD.insteadOf" \
        GIT_CONFIG_VALUE_0=https://github.com/sunfmin/agent-cli \
        target/debug/agent-cli new demo --dir "$sample" "$@" >"$samples/new.json"
    # Each program it runs ran: a run that failed is a finding naming it.
    if grep -q 'failed in' "$samples/new.json"; then
        echo "gate: agent-cli new left a program's run undone: $(cat "$samples/new.json")" >&2
        exit 1
    fi
}
# Runs the gate of the sample at $1, whose Cargo.toml pins the crates $2.
gate_sample() {
    found=$(sed -n "s|$pinned|\1|p" "$1/Cargo.toml" | paste -sd, -)
    if [ "$found" != "$2" ]; then
        echo "gate: the sample's Cargo.toml pins $found, not $2, as $pinned: say here how the sample takes this tree's crates" >&2
        exit 1
    fi
    sed -i.pinned "s|$pinned|\1 = { path = \"$PWD/crates/\1\" }|" "$1/Cargo.toml"
    CARGO_TARGET_DIR="$PWD/target/sample" "$1/gate.sh"
}
for with in "" db,serve,jobs,stream postgres,serve,jobs,stream; do
    sample="$samples/demo${with:+-${with%%,*}}"
    make_sample "$sample" ${with:+--with "$with"}
    gate_sample "$sample" agent-help${with:+,agent-cli-runtime}
done

# `new --in-repo` writes a tool into `server/` of an existing repository: it
# writes nothing at the repository's root, `doctor` finds nothing missing but
# what it finds in any new tool (the core's refinements), and the tool's gate
# is green alone there.
repo="$samples/product"
git init --quiet "$repo"
make_sample "$repo/server" --in-repo --with db,serve
if [ "$(ls -A "$repo" | paste -sd, -)" != .git,server ]; then
    echo "gate: agent-cli new --in-repo wrote at the repository's root: $(ls -A "$repo")" >&2
    exit 1
fi
target/debug/agent-cli doctor "$repo/server" >"$samples/doctor.json"
if ! grep -q '"counts":{"refinement":1}' "$samples/doctor.json"; then
    echo "gate: agent-cli doctor finds drift in a tool new --in-repo wrote: $(cat "$samples/doctor.json")" >&2
    exit 1
fi
gate_sample "$repo/server" agent-help,agent-cli-runtime
