One `gate.sh` is the definition of "may land", the same wherever it runs.

In a private repository, that is only the machine the change is made on. It runs the formatter's check, the prover ([the prover](help:flux)), the language's checks with every warning an error, for a released tool the release's check, which builds the all-in-one build for each platform it ships, then the fits: `docfit check`, `truefit contract`, and `slimfit check`, which runs the tests and holds them to its baseline. It trusts nobody's `PATH`.

- The prover runs alone, before the tests: beside them it shares the cores, and its time measures them.
- The prover runs with the same flags by hand as in the gate, so a run by hand checks what the gate checks: a solver query past its time limit fails the gate naming its function, every slow one is named in one run, and the slowest are reported. No limit on the whole run: one cut short names nothing.
