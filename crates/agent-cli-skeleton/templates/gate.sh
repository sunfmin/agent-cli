#!/usr/bin/env bash
# The definition of "may land": the same wherever it runs.
set -euo pipefail
cd "$(dirname "$0")"

# The whole gate runs on this rustup nightly, whatever the shell that started
# it has on its PATH: a Homebrew `cargo` ahead of rustup's lacks rustup's
# components. Flux itself runs on the nightly its cargo-flux names, whatever
# this one is. Flux's attributes expand to nothing elsewhere, so a release
# still builds on stable.
PATH="$HOME/.cargo/bin:$PATH"
RUSTUP_TOOLCHAIN={{toolchain}}
export PATH RUSTUP_TOOLCHAIN

cargo fmt --all --check

# Flux runs first, alone, before anything else is built: run beside the tests
# it shares the cores with every one of them, and how long it took says more of
# them than of it. verify.sh stops a solver query of one function past twenty
# seconds as an error naming it, checks on past an error so one run names every
# slow function, and times each function; with --gate it fails unless every
# function of every Flux crate is checked, none trusted or ignored.
./verify.sh --gate

cargo clippy --workspace --all-targets --quiet -- -D warnings

# The tests, the real binary's among them.
cargo nextest run --workspace --no-tests=warn
