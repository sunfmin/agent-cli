One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, for a released tool `packaging/release.sh check`, which compiles the workspace for Linux and Windows on the release's toolchain ([release](help:release)), then the fits: `docfit check`, `truefit contract`, and `slimfit check`, which runs the tests with `cargo nextest run` and holds them to its baseline. It runs on the nightly the installed flux-toolchain names ([flux](help:flux)) and trusts nobody's `PATH`.

- Flux runs alone, before the tests: beside them it shares the cores, and its time measures them.
- `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`, so a run by hand checks what the gate checks: a solver query past twenty seconds fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.
