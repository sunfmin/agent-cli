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

# Every tracked Cargo.toml is a workspace member's manifest: cargo parses
# every file so named in a git dependency, a template too.
sh tests/manifests.sh

# What verify.sh does with the toolchain, with a stand-in brew and cargo-flux.
sh tests/verify.sh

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

# The skeleton `agent-cli new` writes, with no capability, passes its own
# gate as written, so a broken template cannot land. Its agent-help is this
# tree's: the commit the skeleton pins it to is not on GitHub until it lands,
# and cargo fetches a pinned commit even when it is patched.
sample=$(mktemp -d)
trap 'rm -rf "$sample"' EXIT
cargo build --quiet -p agent-cli
target/debug/agent-cli new demo --dir "$sample/demo" >/dev/null
pinned='^agent-help = { git = "https://github.com/sunfmin/agent-cli", rev = "[0-9a-f]*" }$'
grep -q "$pinned" "$sample/demo/Cargo.toml" || {
    echo "gate: the skeleton's Cargo.toml no longer pins agent-help as $pinned: say here how the sample takes this tree's agent-help" >&2
    exit 1
}
sed -i.pinned "s|$pinned|agent-help = { path = \"$PWD/crates/agent-help\" }|" "$sample/demo/Cargo.toml"
CARGO_TARGET_DIR="$PWD/target/sample" "$sample/demo/gate.sh"
