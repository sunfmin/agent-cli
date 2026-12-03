A tool is one cargo workspace in Rust: pure crates decide, one effect crate acts, a thin binary carries the command to it.

- **Pure crates**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. `publish = false`.
- **One effect crate**, a library holding `handle(Request) -> Answer` ([handle](help:handle)). It reads the world, asks the pure crates what to do, and does it.
- **One binary crate**: parse, `Request`, the transport, `Answer`, print, exit code; its cargo features choose the build ([serve](help:serve)). `main.rs` is one line calling `main(args) -> ExitCode`.

## Pure and effect

- A crate is pure or it is not: no crate is mostly pure. When a change would put I/O in a pure crate, the effect crate reads it and passes what it read in as an argument.
- A bound is a type whose only constructor checks it (a key's length, a value's size, a version from 1); every later function takes the type, so nothing out of bounds gets past the edge.
- When a format is small (a file format, a number kind), own its reader in a pure crate rather than depend on a crate Flux cannot check, and record why in a decision. Refuse past a fixed width (`too_large`) rather than add a big-number dependency or wrap.
- A reader the effect crate feeds a chunk at a time lets it choose: whole below a threshold, streamed above, never `read_to_end` on stdin.
- The answer is written with `writeln!` on `stdout().lock()`, a broken pipe a quiet end: `println!` panics, exit 101, when the reader closes early.

## Deep crates

- A pure crate earns its place by depth: much deciding behind few functions, where its interface is all a caller must know, refinements, call order and refusals included.
- Run the deletion test: were the crate gone, would every caller re-check what its refinements now carry? If not, it only passes through; fold it into its caller.
- When a crate's shape is in question, design it twice: sketch two unlike interfaces (the fewest functions; the effect crate's commonest call made one line) and keep the one whose refinements stay smallest while callers need nothing more.

## Dependencies

Dependencies stay few: `clap` (derive, env), `agent-help`, `anyhow`, `serde`, `serde_json`, and, for a tool that chose a capability, `agent-cli-runtime` with that capability's feature ([capabilities](help:capabilities)), which brings `rusqlite`, `tiny_http` and `ureq`. No async runtime.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled. That module is a real seam, filled twice, by the command and by its stand-in on `PATH`, so it needs no trait: a trait or generic with one filler is indirection, not a seam.
