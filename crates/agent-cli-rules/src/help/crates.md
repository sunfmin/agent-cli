## In Rust

The workspace is one cargo workspace in Rust, and each package a crate: the pure crates, each `publish = false`, the effect crate and the binary crate, whose cargo features choose the build. `main.rs` is one line calling `main(args) -> ExitCode`. A workspace split otherwise is drift, `crates` ([alignment](help:alignment)).

- A reader fed a chunk at a time never calls `read_to_end` on stdin.
- The answer is written with `writeln!` on `stdout().lock()`, a broken pipe a quiet end: `println!` panics, exit 101, when the reader closes early.
- The dependencies are `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`, and, for a tool that chose a capability, `agent-cli-runtime` with that capability's feature, which brings `rusqlite` and `ureq`. No async runtime: no `tokio`. A small format's reader is owned rather than taken from a crate Flux cannot check.
- The module that runs another CLI needs no trait: a trait or generic with one filler is indirection.
