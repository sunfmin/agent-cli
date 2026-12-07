## In Rust

`gate.sh` runs `cargo fmt --check`, `./verify.sh`, `clippy -D warnings`, for a tool released for more than macOS `packaging/release.sh check`, which compiles the all-in-one build for Linux and Windows on the release's toolchain ([release](help:release)), then the fits, `slimfit check` running the tests with `cargo nextest run`. It runs on the nightly the installed flux-toolchain names ([the prover](help:flux)), and `./verify.sh` runs Flux with `FLUXFLAGS="-Ftimings -Ffixpoint-timeout=20 -Fcatch-bugs"`: a solver query's limit is twenty seconds.
