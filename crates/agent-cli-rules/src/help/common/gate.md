One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs the formatter's check, the verify script, which runs the prover ([the prover](help:flux)), the linter with every warning an error, for a released tool the release's check, which compiles the all-in-one build for Linux and Windows on the release's toolchain ([release](help:release)), then the fits: `docfit check`, `truefit contract`, and `slimfit check`, which runs the tests and holds them to its baseline. It runs on the compiler the installed prover's toolchain names ([the prover](help:flux)) and trusts nobody's `PATH`.

- The prover runs alone, before the tests: beside them it shares the cores, and its time measures them.
- The verify script runs the prover with its flags, so a run by hand checks what the gate checks: a solver query past twenty seconds fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.
