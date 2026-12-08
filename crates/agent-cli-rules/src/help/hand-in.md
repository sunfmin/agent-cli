## In Rust

- Read the gate's toolchain from `gate.sh`. Where it sets `RUSTUP_TOOLCHAIN`, as a skeleton's does to `$(./verify.sh --toolchain)`, export the same value. Where it sets none, run `unset RUSTUP_TOOLCHAIN`: the repo's `rust-toolchain.toml` names it, and `./verify.sh --toolchain` prints only Flux's.
- The checks, on that toolchain: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; for each crate touched, `cargo nextest run -p <crate>` and, where it has a library, its doctests, `cargo test --doc -p <crate>`; `docfit check`.
- The lock file is `Cargo.lock`. After taking the base's, `cargo metadata --offline --format-version 1 >/dev/null` adds only your crates' entries; `cargo generate-lockfile` resolves every package again.
