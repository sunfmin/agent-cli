## In Rust

- The real binary is the one cargo built for the test, at `env!("CARGO_BIN_EXE_<name>")`, run with std's `Command`.
- A property test is a `proptest`.
- A stand-in is a cargo example of the tool's own.
- A fixture that is itself a cargo project carries its own empty `[workspace]` table and committed `Cargo.lock`, and runs from a copy under `std::env::temp_dir()`, its target dir there too: under `target/` a walker never sees it.
- In a pure crate the red may be a refinement Flux refuses.
