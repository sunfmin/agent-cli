# The gate runs on the nightly the flux-toolchain names

A tool's `gate.sh` ran fmt, clippy and the tests on `RUSTUP_TOOLCHAIN=nightly-2026-09-25`, a date set once in agent-cli's own `gate.sh` and copied into each new tool, while Flux in the same gate ran on the nightly `sunfmin/tap/flux-toolchain` names (nightly-2026-11-23 with 2026.11.29). The toolchain moves to Flux's newest nightly and `verify.sh` refuses any but the newest toolchain, so the gap only grew: two nightlies in one gate, the older one kept by hand.

The decision, for the owner: "follow the toolchain's nightly rather than pin a newer date by hand", because one fact gets one home and the toolchain's version is already what `verify.sh` requires.

So the nightly has one home, the `"rust"` of the installed toolchain's share/flux-toolchain/inputs.json. `./verify.sh --toolchain` prints it, without reading the tap, and refuses while rustup lacks it or rustfmt, clippy or llvm-tools, naming the `rustup toolchain install` line. `gate.sh` sets `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`; the CI workflow runs the line it names.

No file of agent-cli or of a tool holds a date, so `new` pins none, and a gate stays reproducible per toolchain version. A tool whose `gate.sh` is still the skeleton's is rewritten by `upgrade`; one whose `gate.sh` is its own and sets a date is drift, `nightly`, naming both.

## Considered Options

- **Bump the date by hand now**: the same copy, two months fresher, drifting again from the next day.
- **Bump it from an idle task**: a second home kept in step by a task, which lags the toolchain by however long the task waits.
