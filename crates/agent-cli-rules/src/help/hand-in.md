## In Rust

- The checks, on the gate's toolchain (`export RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`): `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; for each crate touched, `cargo nextest run -p <crate>` and, where it has a library, its doctests, `cargo test --doc -p <crate>`; `docfit check`.
- The lock file is `Cargo.lock`. After taking the base's, `cargo metadata --offline --format-version 1 >/dev/null` adds only your crates' entries; `cargo generate-lockfile` resolves every package again.
