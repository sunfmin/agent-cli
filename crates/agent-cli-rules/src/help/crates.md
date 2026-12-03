A tool is one cargo workspace in Rust: pure crates decide, one effect crate acts.

- **Pure crates**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. `publish = false`.
- **One effect crate**, the binary. It reads the world, asks the pure crates what to do, and does it. `main.rs` is one line calling `main(args) -> ExitCode`.

A crate is pure or it is not: no crate is mostly pure.

## Dependencies

Dependencies stay few: `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled.
