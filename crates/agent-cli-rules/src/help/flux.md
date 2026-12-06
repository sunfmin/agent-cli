## In Rust

The prover is Flux, and a pure crate opts in with `[package.metadata.flux]`: the gate requires `0 trusted; 0 ignored`.

- A refinement is a `#[flux_rs::sig]`, `spec`, `refined_by` or `invariant`; `agent-cli doctor`'s `refinement` names a pure crate whose every one is the skeleton's.
- `str::len` has no Flux spec: bound a text by a type refined by its length (`#[flux_rs::refined_by(len: int)]`, an invariant on `len`, and a `usize[len]` field beside the text).
- What Flux cannot say, say with `proptest`.

### When a function does not verify

- Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, and never hide code behind `cfg(not(flux))`: `verify.sh --gate` refuses it, but for `#[cfg_attr(not(flux), derive(schemars::JsonSchema))]`, whose generated code unwraps a JSON literal Flux cannot prove and which the crate itself never calls.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic (a `-= 1` under `while x > 0` with a `?` in the body is refused).
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write a loop, `Map::insert`, a hand-written impl.

### The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`: it brings its own `fixpoint` and `z3`. Depend on the Flux crates at the revision the installed toolchain was built from, which `brew info sunfmin/tap/flux-toolchain` names.
- The verify script is `verify.sh`. The gate runs on the Rust nightly the installed toolchain names: `./verify.sh --toolchain` prints it and refuses one rustup lacks, naming the `rustup toolchain install` line that installs it, and `gate.sh` sets `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`, never a date.
- Each Flux crate's verdict is one line: `verify: crates/<name>-core: <n> checked; <n> trusted; <n> ignored`.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.
