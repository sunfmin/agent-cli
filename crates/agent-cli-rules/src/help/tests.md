A tool is tested by running its real binary against stand-ins for the CLIs it runs.

Test on every change, and before anything else when something is reported broken: then the diagnosis loop comes first ([diagnose](help:diagnose)).

## Where tests go

- A test crosses the seam a caller crosses: a pure crate's public functions, or the binary's arguments, stdout and exit code. One that reaches a private part, or breaks on a refactor that kept behaviour, tests past the interface: move it to the seam.
- Run the real binary, the one cargo built for the test at `env!("CARGO_BIN_EXE_<name>")`, with std's `Command`; assert its JSON and its exit code.
- An expected value comes from outside the code: a literal worked by hand, the spec's example, the other CLI's real output. A `proptest` states a property (a round trip, an order, a bound); one that recomputes the answer the code's way passes by construction.
- A refusal has a test asserting its fix; a write, one that runs it twice, one that kills it midway, and, where it locks, one of many processes at once.
- With `serve` the gate runs the binary's tests twice: in the process, and against one server on one store, in parallel ([serve](help:serve)). So no test counts on a store of its own: it writes values no other test writes, and reads back the ids it was answered, never ids from 1 or an empty list. That server, and each command the gate runs to issue the tests' credentials, runs with `HOME` an empty directory of the gate's own, so nothing installed for whoever runs the gate (a LaunchAgent, a config file) reaches its answers.
- Where the tool can check something of its own repo (its README), the gate runs it there.

## Stand-ins

- Stand in for each external CLI with a cargo example placed first on `PATH` (or a script, where the tool's siblings use one). Its state is one JSON file; it records calls and injects failures.
- Stand-ins and real code share the same constants.
- Run under `env_clear` with only its own directory on `PATH`, a script stand-in has no coreutils: it reads stdin with the shell's `read`, or the test adds `/bin`.
- That stand-in, a temp directory, and the clock and seed passed in are the only fakes; a crate of your own runs as it is.
- A stand-in is as awkward as the real system where the tool depends on it: unique ids, pages, an order its docs do not promise. What the tool relies on (an order, a filter) it does itself in a pure crate, and the stand-in serves out of order to prove it.
- A stand-in for a metered system (a budget of requests an hour or a day, reads, writes, money) carries a table of what each call costs, measured on the real system, in one place the tests and the docs both read, and sums what each run spends. Each command's test asserts what it spent beside the calls it made, and a test writes the repo's `docs/budget.md` (command, calls, each cost) and fails when the file differs, so the gate fails a change that spends more without the table saying so. A batch call the real system offers is used, and its row shows it.

## Fixtures

- A fixture that is itself a cargo project carries its own empty `[workspace]` table and committed `Cargo.lock`, and runs from a copy under `std::env::temp_dir()`, its target dir there too: in the source tree it joins the enclosing workspace and leaves build output, and under `target/` a walker honouring `.gitignore` never sees it.
- A fixture git repo inside the source tree finds the enclosing repo and the user's config: its test sets `GIT_CEILING_DIRECTORIES` to the fixture's parent, `GIT_CONFIG_GLOBAL=/dev/null` and `GIT_CONFIG_NOSYSTEM=1`.

## Red, green, refactor

- One behaviour per cycle, a tracer bullet: one failing test at one seam, the least code that passes it, then the next. Tests written all ahead test a shape you imagined.
- Red is seen, not assumed: run it and read it fail on its own assertion, not on a compile error or a missing stand-in. Where the test or check already exists, break the code or its input once (a constant, a format width, a scratch copy of a file it reads) and watch that one go red, naming what you broke. In a pure crate the red may be a refinement Flux refuses ([flux](help:flux)).
- Refactor only on green, with the tests as they are; the gate runs after.
