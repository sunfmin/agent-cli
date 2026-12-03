Every function of every pure crate is checked by Flux refinement types.

- Refine two kinds of rule: **bounds** (never negative, never past a limit) and **order** (this step only after that one; this step last).
- No exemptions. The gate reads Flux's summary and requires `0 trusted; 0 ignored`.
- Check with Homebrew's `sunfmin/tap/flux-toolchain`, the newest the tap has: it brings its own `fixpoint` and `z3`, so pin and build none of them. `verify.sh` reads the tap fresh and refuses a missing or older one, naming the `brew` command that fixes it. Depend on the Flux crates at the revision `brew info sunfmin/tap/flux-toolchain` names.
- Flux attributes expand to nothing in a plain build: the gate runs nightly, the release builds on stable.
- Know its edge. Flux proves what a call requires, not that the call happens: make the last step the only thing that can produce the return value. And the proof starts at what the effect crate reports, not at the world.
- What Flux cannot say, say with `proptest`.
