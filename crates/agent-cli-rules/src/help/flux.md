## In Rust

The prover is Flux, and a pure crate opts in with `[package.metadata.flux]`: the gate requires `0 trusted; 0 ignored`.

- A refinement is a `#[flux_rs::sig]`, `spec`, `refined_by` or `invariant`, or the same written bare (`#[spec(…)]`) in a file that imports Flux's (`use flux_rs::attrs::*;`); `agent-cli doctor`'s `refinement` names a pure crate whose every one is the skeleton's.
- `str::len` has no Flux spec: bound a text by a type refined by its length (`#[flux_rs::refined_by(len: int)]`, an invariant on `len`, and a `usize[len]` field beside the text).
- What Flux cannot say, say with `proptest`.

### A tool not on Flux yet

It needs four things, each as the skeleton writes it ("To read the skeleton" in `agent-cli new --help`): a pure crate with `[package.metadata.flux]`, `enabled = true` and `check-overflow = "strict"`; `flux-rs`, `flux-core` and `flux-alloc` among its dependencies, pinned as below; `verify.sh` at the root, which finds each such crate itself; and in `gate.sh`, `./verify.sh --gate` before the tests. `doctor`'s `flux` asks for the crate and `verify.sh`, and its `refinement` for a decision of the tool's own refined in the crate.

### When a function does not verify

- Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, never hide code behind `cfg(not(flux))`, and never edit `gate.sh` or `verify.sh` to accept a non-zero count: `verify.sh --gate` refuses it, but for `#[cfg_attr(not(flux), derive(schemars::JsonSchema))]`, whose generated code unwraps a JSON literal Flux cannot prove and which the crate itself never calls.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic (a `-= 1` under `while x > 0` with a `?` in the body is refused).
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write a loop, `Map::insert`, a hand-written impl.

### When the toolchain moves

`verify.sh` refuses a tree whose Flux pins are not the installed toolchain's, so each move of it asks every tool this, in order:

1. The pins: a tool `agent-cli new` made runs `agent-cli upgrade`. One made by hand runs `agent-cli doctor`: each `pin` finding's fix is the `rev` to write, of Flux's crates and of agent-help and agent-cli-runtime, all to be moved together: the libraries bring Flux at a revision of their own ([bump](help:bump), "What reaches a tool"), so moving Flux's alone leaves `Cargo.lock` two. Then `cargo update --workspace`.
2. The key of `[package.metadata.flux]` is `check-overflow`, in every Flux crate: Flux 6f28665 (flux-toolchain 2026.12.06) and later refuse the older `check_overflow`, in a library still pinned at a commit that spells it so too.
3. `verify.sh` and the gate's nightly: a tool whose `verify.sh` pins or builds a `fixpoint`, `z3` or `cargo-flux` of its own, or whose `gate.sh` writes a nightly in, takes the skeleton's `verify.sh` whole, its header with it, and `gate.sh`'s lines that set `RUSTUP_TOOLCHAIN` and run `./verify.sh --gate`. A tool made by hand reads both in a skeleton written in a scratch directory ("To read the skeleton" in `agent-cli new --help`).
4. `./verify.sh`, then adapt what the new Flux finds, as "When a function does not verify" says.

### The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest: it brings its own `fixpoint` and `z3`, so pin and build none of them. Depend on the Flux crates at the revision the installed toolchain was built from, which `brew info sunfmin/tap/flux-toolchain` names: `agent-cli new` and `upgrade` pin it (this agent-cli's own, a finding, when no toolchain is installed).
- The verify script is `verify.sh`, and Flux's flags live in it. It reads the tap fresh and refuses a missing or older toolchain, naming the `brew` command that fixes it, and the Flux crates pinned at any revision but the one it was built from, naming both.
- To run Flux as a tool's gate does on code outside it (a minimal crate reproducing a crash), lay that code out as the tool is and run the tool's `verify.sh`, copied, from its root: a root `Cargo.toml` pinning `flux-rs`, `flux-core` and `flux-alloc` at the revision `brew info sunfmin/tap/flux-toolchain` names, the crate at `crates/<name>/Cargo.toml` (the only place `verify.sh` looks) with `[package.metadata.flux]`, `enabled = true` and `check-overflow = "strict"`, and `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`. It then runs with the gate's flags, toolchain and Flux, none of them copied by hand.
- The gate runs on the Rust nightly the installed toolchain names, so it moves when the toolchain moves, never on a date of the gate's own; a gate that sets its own is drift, `nightly`. `./verify.sh --toolchain` prints it and refuses one rustup lacks, naming the `rustup toolchain install` line that installs it, and `gate.sh` sets `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`, never a date.
- Each Flux crate's verdict is one line: `verify: crates/<name>-core: <n> checked; <n> trusted; <n> ignored`. Read those lines: Flux's summaries of the dependencies are not the crate's, and the script keeps them back.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.
