A release is a pushed version tag: `packaging/release.sh` builds all five platforms on a Mac, and the tap's release workflow signs and publishes the macOS binary.

- A release ships the all-in-one build: every capability the tool chose, local, server and client in one binary ([serve](help:serve)). `release.sh` builds and checks every platform with `-p <name> --all-features`, never the default features, which are `local` alone; for a tool with `serve`, it refuses the universal binary unless its `--help` lists `<name> serve`, as it checks `--version`, and `release.sh serves <file>` runs that check alone.
- Pushing tag `v<version>` marks a release. The tag must equal `Cargo.toml`'s version.
- `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms on stable: the macOS universal binary (arm64 and x86_64) natively, Linux (arm64, x86_64; musl) with `cargo-zigbuild`, Windows (x86_64; msvc) with `cargo-xwin`. It refuses before building when a tool or target is missing, and names the line that installs it. It signs nothing and needs no secret.
- The macOS universal binary is signed, notarized and published only by `sunfmin/homebrew-tap`'s release workflow. The repo publishes the Linux and Windows archives unsigned beside it: Linux in the same Homebrew formula, Windows through `sunfmin/scoop-bucket`.
- A release's tests run on the Mac, in `release.sh`.
- `packaging/release.sh check` runs `cargo check -p <name> --all-features --locked`, the all-in-one build the cut compiles, for each platform built besides macOS, on the release's pinned toolchain, which it installs with those targets; nothing links, so it needs neither zig nor `cargo-xwin`. The gate of a released tool runs it ([gate](help:gate)), so code that compiles only for macOS, such as `std::os::unix` unguarded by `#[cfg(unix)]`, fails before it lands, not at the cut. `release.sh` is the one home of the platforms and the toolchain.
- Before packaging, check every binary's arch, and that `--version` says the release for each one the Mac can run.
- Install is one line per platform:
  - macOS, Linux: `brew install <owner>/tap/<name>`
  - Windows: `scoop bucket add <owner> https://github.com/<owner>/scoop-bucket`, then `scoop install <name>`
- The Homebrew formula and the Scoop manifest are both generated from the built archives (url, hash, version), never written by hand, and pushed to the tap and the bucket; the tap's release workflow fills in the macOS binary's url and hash once it has signed it.
- Each says the same three things in its own words: the CLIs the tool runs (`depends_on` / `depends`), what the installer cannot install (`caveats` / `notes`), and a check that `--version` is the release (`test do`; for Scoop, in `release.sh` before packaging).
