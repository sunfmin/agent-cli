## In Rust

`gate.sh` runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, for a tool released for more than macOS `packaging/release.sh check`, which compiles the all-in-one build for Linux and Windows on the release's toolchain ([release](help:release)), then the fits, `truefit check` after a check that `truefit --version` is {const:TRUEFIT} or newer, `slimfit check` running the tests with `cargo nextest run`, then `cargo test --doc --workspace`, the doctests, which nextest does not run. It runs on the nightly the installed flux-toolchain names ([the prover](help:flux)), and `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`: a solver query's limit is twenty seconds. A cold run has no `target/` and none of the workspace's directory under `~/.cargo/targets`, where `cargo flux` builds.

That directory, `$CARGO_HOME/targets/<name>-<hash>`, is named by the workspace, not its path, so every tree of the repo on the host shares it; and Flux's cargo ignores `CARGO_TARGET_DIR` and `build.build-dir`. Never empty it to time a run: a build in another tree reads it. Time the gate cold from a tree with no `target/` and a `CARGO_HOME` of the run's own, which moves that directory into it and leaves the shared one as it was. That `CARGO_HOME` links `~/.cargo`'s `registry` and `git`, so no crate is downloaded, and not its `bin`: cargo looks for a subcommand in `$CARGO_HOME/bin` before the `PATH`, where an older `cargo-flux` in `~/.cargo/bin` would come before the tap's, which `verify.sh` puts first:

```sh
home=$(mktemp -d) && ln -s ~/.cargo/registry ~/.cargo/git "$home"/
factorium worker exclusive -- env CARGO_HOME="$home" ./gate.sh
rm -rf "$home"
```

A gate made by hand runs `truefit check` behind the same check, these lines, filled as the skeleton's gate has them; `agent-cli doctor` asks a gate that runs truefit for `truefit check`, not for these lines, since an older truefit fails `truefit check` anyway, only less plainly; but where the lines are there, a floor older than {const:TRUEFIT} is a finding of `doctor`, whose fix is to paste them again, so a raised floor reaches a gate made by hand as `upgrade` brings it to the skeleton's:

```sh
{const:TRUEFIT_GUARD}
truefit check
```

`truefit.toml`'s `[promises] tests`, as the skeleton writes it, assigns nextest's list to a variable before `sed` reads it, so a suite that does not build fails it.

`fast_limit` in `factorium.toml`, its measurement beside it:

```toml
# About twice what `./gate.sh` took cold under `factorium worker exclusive`:
# 301s at a load of 150% to 230% of the 18 cores (factorium's `load`). The
# slowest green gate of the last 26 landings took 349s.
fast_limit = 600
```
