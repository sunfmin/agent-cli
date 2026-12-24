#!/usr/bin/env bash
# The definition of "may land": the same for a person and for factorium, whose
# fast gate it is (factorium.toml).
set -euo pipefail
cd "$(dirname "$0")"

# Every step runs with a TMPDIR of the run's own, removed as it ends
# (scratch.sh): the gate leaves nothing in the host's temp dir.
[ -n "${SCRATCH_HOST:-}" ] || exec ./scratch.sh ./gate.sh "$@"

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

# No build script reads CARGO_MANIFEST_DIR with env!, whose path is stale in a
# tree moved with its target/.
sh tests/build-scripts.sh

# That scratch.sh leaves nothing in the host's temp dir, as a run passes,
# fails or is stopped.
sh tests/scratch.sh

# What verify.sh does with the toolchain, with a stand-in brew and cargo-flux.
sh tests/verify.sh

# What release.sh builds and checks, the all-in-one build, the binary it
# refuses, and which of the tap's runs its cut runs again, with a stand-in
# cargo, rustup, lipo and gh.
sh tests/release.sh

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

# The all-in-one build compiles for every platform release.sh builds besides
# macOS, on the release's toolchain: code only a Mac compiles fails here, not
# at the cut.
packaging/release.sh check >/dev/null

# The documents: each registered under its kind, within its budget, and what
# it points at there (`docfit check --help`).
docfit check

# Every tie truefit judges without the real system, in one run (`truefit
# check --help`): each stand-in under tests/standins/ (crates' too) declared
# and answering its cases, each promise of the ADRs checked by its test. Real
# runs are `truefit next --all`'s, at idle, never this gate's.
truefit check

# Each model of the design passes TLC within its limit, with its committed
# traces (`truefit --help`, "truefit model"); its record is regenerated.
truefit model >/dev/null

# The tests, run by slimfit in place of the repo's own test command: it runs
# them with nextest and holds the change to its baseline (`slimfit help
# factorium`).
slimfit check

# The skeleton `agent-cli new` writes passes its own gate as written, so a
# broken template cannot land: the bare sample, with no capability, and the
# full one on each store, SQLite's `db` and `postgres`, with the other three
# and `support`, which brings `session` and `operators`, whose gate also runs
# its tests against a server, from its client build and from its all-in-one
# build; the Postgres one's on throwaway clusters, as the runtime's tests
# are; its server guarded, each served test sent with a session and an
# operator's credential issued in its own process, and support's served as a
# user and as each role. Their agent-help and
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
# of those directories behind. So they are in the host's temp dir, not the
# run's (scratch.sh), and this gate removes them itself.
#
# Each sample is a repository of its own, which lacks the commit factorium says
# this landing was merged onto: slimfit refuses one its repository lacks.
unset FACTORIUM_MERGED_ONTO
samples="$SCRATCH_HOST/agent-cli-gate-$(printf %s "$PWD" | shasum | cut -c1-12)"
rm -rf "$samples"
mkdir -p "$samples"
trap 'rm -rf "$samples"' EXIT
cargo build --quiet -p agent-cli
pinned='^\([a-z-]*\) = { git = "https://github.com/sunfmin/agent-cli", rev = "[0-9a-f]*" }$'
# Writes the sample at $1, pinning the crates $2, with the rest as `new`'s
# arguments, and runs its gate.
sample() {
    sample=$1
    expected=$2
    shift 2
    CARGO_TARGET_DIR="$PWD/target/sample" CARGO_NET_GIT_FETCH_WITH_CLI=true \
        GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0="url.file://$PWD.insteadOf" \
        GIT_CONFIG_VALUE_0=https://github.com/sunfmin/agent-cli \
        target/debug/agent-cli new demo --desc "Keeps a demo's entries for an agent" \
        --when "Use when a task keeps a demo's entries" --dir "$sample" "$@" >"$samples/new.json"
    # Each program it runs ran: a run that failed is a finding naming it.
    if grep -q 'failed in' "$samples/new.json"; then
        echo "gate: agent-cli new left a program's run undone: $(cat "$samples/new.json")" >&2
        exit 1
    fi
    found=$(sed -n "s|$pinned|\1|p" "$sample/Cargo.toml" | paste -sd, -)
    if [ "$found" != "$expected" ]; then
        echo "gate: the sample's Cargo.toml pins $found, not $expected, as $pinned: say here how the sample takes this tree's crates" >&2
        exit 1
    fi
    sed -i.pinned "s|$pinned|\1 = { path = \"$PWD/crates/\1\" }|" "$sample/Cargo.toml"
    CARGO_TARGET_DIR="$PWD/target/sample" "$sample/gate.sh"
    # A released sample's desc and skill pass the release's checks, and its
    # formula is marked as a tool for agents.
    if [ -f "$sample/packaging/release.sh" ]; then
        formula=$(sh "$sample/packaging/release.sh" dry-run v0.0.0)
        echo "$formula" | grep -qx '  # audience: agent' || {
            echo "gate: the sample's release.sh dry-run does not mark its formula \`# audience: agent\`" >&2
            exit 1
        }
    fi
}
for with in "" db,serve,jobs,stream,support postgres,serve,jobs,stream,session,operators,support; do
    sample "$samples/demo${with:+-${with%%,*}}" agent-help${with:+,agent-cli-runtime} ${with:+--with "$with"}
done

# `new --in-repo` writes a tool into `server/` of an existing repository: its
# gate is green alone there, and it writes nothing at the repository's root.
repo="$samples/product"
git init --quiet "$repo"
sample "$repo/server" agent-help,agent-cli-runtime --in-repo --with db,serve
if [ "$(ls -A "$repo" | paste -sd, -)" != .git,server ]; then
    echo "gate: agent-cli new --in-repo wrote at the repository's root: $(ls -A "$repo")" >&2
    exit 1
fi
