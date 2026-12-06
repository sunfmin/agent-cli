A tool is one workspace: pure packages decide, one effect package acts, a thin binary carries the command to it.

- **Pure packages**, as many as the domain has parts. No I/O. Clock, environment and randomness arrive as arguments. None is published.
- **One effect package**, a library holding `handle(Request) -> Answer` ([handle](help:handle)). It reads the world, asks the pure packages what to do, and does it.
- **One binary package**: parse, `Request`, the transport, `Answer`, print, exit code; its build options choose the build ([serve](help:serve)). Its entry point is one line calling `main(args) -> ExitCode`.
- A workspace that keeps not these is drift, `crates` ([alignment](help:alignment)): a binary package with no effect package apart from it holds the effect code, so `handle` and what reads and changes the world move into `<name>-service`, as `agent-cli new` names it.

## Pure and effect

- A package is pure or it is not: no package is mostly pure. When a change would put I/O in a pure package, the effect package reads it and passes what it read in as an argument.
- A bound is a type whose only constructor checks it (a key's length, a value's size, a version from 1); every later function takes the type, so nothing out of bounds gets past the edge.
- When a format is small (a file format, a number kind), own its reader in a pure package rather than depend on a library the prover cannot check ([the prover](help:flux)), and record why in a decision. Refuse past a fixed width (`too_large`) rather than add a big-number dependency or wrap.
- A reader the effect package feeds a chunk at a time lets it choose: whole below a threshold, streamed above, never stdin read to its end at once.
- The answer is written so that a broken pipe is a quiet end: a reader may close early, and the tool neither crashes nor prints to stderr then.

## Deep packages

- A pure package earns its place by depth: much deciding behind few functions, where its interface is all a caller must know, refinements, call order and refusals included.
- Run the deletion test: were the package gone, would every caller re-check what its refinements now carry? If not, it only passes through; fold it into its caller.
- When a package's shape is in question, design it twice: sketch two unlike interfaces (the fewest functions; the effect package's commonest call made one line) and keep the one whose refinements stay smallest while callers need nothing more.

## Dependencies

Dependencies stay few: the argument parser, the help library, JSON, and, for a tool that chose a capability, the runtime with that capability alone ([capabilities](help:capabilities)). No async runtime.

Reach other systems through their own CLIs, one module per command, the only place that builds its command line. No SDKs, no tokens handled. That module is a real seam, filled twice, by the command and by its stand-in on `PATH`, so it needs no interface: an interface or generic with one filler is indirection, not a seam.
