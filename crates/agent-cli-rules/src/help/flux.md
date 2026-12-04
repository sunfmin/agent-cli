Every function of every pure crate is checked by Flux refinement types.

A pure crate opts in with `[package.metadata.flux]`, and the gate requires every function of every such crate proved: `0 trusted; 0 ignored`. A tool that does not use Flux yet is moved onto it by a change of its own, never as a side effect of another.

## What to refine

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- Know its edge. Flux proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value.
- The proof starts at what the effect crate reports, not at the world: refine what crosses into the pure crate, and let the effect crate refuse what does not fit.
- Let the type that knows a limit make what depends on it: an index refined by a row's width, made only by the header that has that width, needs no bounds check where it is used; a conversion that takes a value refined by its kind cannot be written across kinds.
- State a struct's rule as its invariant (an id below the next id, a version that moves up by exactly one) and let only one method change it.
- What Flux cannot say, say with `proptest`, its strategy started at the edges random input rarely reaches (a bound, a DST transition found from the zone's offsets), or a broken rule stays green.
- Write the refinement before the body that meets it, and run Flux to see it refuse the code as it stands, or a broken body (a limit one past, an empty value let through, swapped arms, a missing item answered `Ok`): a refinement never seen to fail proves nothing new.
- Refine the tool's own decisions, not only the skeleton's exit code: a pure crate whose every `#[flux_rs::sig]`, `spec`, `refined_by` and `invariant` is the skeleton's is drift, `refinement`, which `agent-cli doctor` names with the crate's public functions. "Every function checked" then proves only that nothing overflows. Refine what the tool decides: a limit, a count, a transition, a refusal. A tool that keeps this rule otherwise declares it as a `[[departure]]` ([alignment](help:alignment)).
- `str::len` has no Flux spec: bound a text by a type whose only constructor checks it, refined by its length (`#[flux_rs::refined_by(len: int)]`, an invariant on `len`, and a `usize[len]` field beside the text).
- Flux may not infer a relation between two counters a loop moves (`open + done == i`): keep one counter and derive the other (`len - finished`).

## When a function does not verify

No exemptions. Never add `#[flux::trusted]`, `#[flux::ignore]` or their equivalents, never move a function out of a pure crate to escape the check, and never edit the gate or `verify.sh` to accept a non-zero count: an exempted function is unproved while the count says otherwise. Never hide code behind `cfg(not(flux))` either: `verify.sh --gate` refuses it, but for `#[cfg_attr(not(flux), derive(schemars::JsonSchema))]`, whose generated code unwraps a JSON literal Flux cannot prove and which the crate itself never calls.

- Read the failing obligation: which refinement, at which call.
- Strengthen the precondition the caller can prove, split the function so each part states what it needs, or change the type so the bad case cannot be built.
- Flux cannot see through `RangeInclusive::contains`, and clippy refuses the comparison written out: state a bound as a range pattern (`let 1..=12 = m else`, `Some(k @ 1..=5)`) or a helper refined `-> bool[lo <= x && x <= hi]`, which both accept.
- Under strict overflow checking, prefer `saturating_sub`, `saturating_add` and `split_once` to index arithmetic in loop and string code (a `-= 1` under `while x > 0` with a `?` in the body is refused): they pass with no refinement work and loosen nothing.
- Where Flux crashes or cannot read a construct (an iterator chain with closures, a slice pattern, a macro that unwraps such as `json!`, a derive on a struct with an invariant), write it plainly: a loop, `Map::insert`, a hand-written impl.
- A query past its timeout is split or re-stated, never given more time.

## The toolchain

- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest the tap has: it brings its own `fixpoint` and `z3`, so pin and build none of them. Depend on the Flux crates at the revision the installed toolchain was built from, which `brew info sunfmin/tap/flux-toolchain` names: `agent-cli new` and `upgrade` pin it (this agent-cli's own, a finding, when no toolchain is installed).
- `verify.sh` reads the tap fresh and refuses a missing or older toolchain, naming the `brew` command that fixes it, and a Flux crate pinned at any revision but the one it was built from, naming both. A missing toolchain is never a reason to skip Flux.
- The gate runs on the Rust nightly the installed toolchain names, so it moves when the toolchain moves: `./verify.sh --toolchain` prints it and refuses one rustup lacks, naming the `rustup toolchain install` line that installs it, and `gate.sh` sets `RUSTUP_TOOLCHAIN=$(./verify.sh --toolchain)`, never a date. A gate that sets its own is drift, `nightly`.
- Flux's flags live in `verify.sh`, the same for a run by hand as for the gate ([gate](help:gate)).
- A run of `verify.sh` ends, green or red, with each Flux crate's own verdict, one line each: `verify: crates/<name>-core: <n> checked; <n> trusted; <n> ignored`, or why it has none. Read those lines: Flux's summaries of the dependencies are not the crate's, and `verify.sh` keeps them back.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.
