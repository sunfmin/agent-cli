A release is a pushed version tag: `packaging/release.sh` builds all five platforms on a Mac, and the tap's release workflow signs and publishes the macOS binary.

- A release ships the all-in-one build: every capability the tool chose, local, server and client in one binary ([serve](help:serve)). `release.sh` builds and checks every platform with `-p <name> --all-features`, never the default features, which are `local` alone; for a tool with `serve`, it refuses the universal binary unless its `--help` lists `<name> serve`, as it checks `--version`, and `release.sh serves <file>` runs that check alone.
- Pushing tag `v<version>` marks a release. `release.sh` stamps its version into the binary as it builds, in the variable `<NAME>_RELEASE` (`MY_TOOL_RELEASE` for `my-tool`), which `--version` then says; `Cargo.toml` is not edited.
- `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms on stable: the macOS universal binary (arm64 and x86_64) natively, Linux (arm64, x86_64; musl) with `cargo-zigbuild`, Windows (x86_64; msvc) with `cargo-xwin`. It refuses before building when a tool or target is missing, and names the line that installs it. It signs nothing and needs no secret.
- The macOS universal binary is signed, notarized and published only by `sunfmin/homebrew-tap`'s release workflow. The repo publishes the Linux and Windows archives unsigned beside it: Linux in the same Homebrew formula, Windows through `sunfmin/scoop-bucket`.
- A release's tests run on the Mac, in `release.sh`.
- `packaging/release.sh check` runs `cargo check -p <name> --all-features --locked`, the all-in-one build the cut compiles, for each platform built besides macOS, on the release's pinned toolchain, which it installs with those targets. Nothing links, but of the cut's tools it needs zig, Linux's C compiler for a crate that builds C, and `cargo-xwin`, Windows' check, and nothing else, refusing with the line that installs either one it lacks. The gate of a released tool runs it ([gate](help:gate)), so code that compiles only for macOS, such as `std::os::unix` unguarded by `#[cfg(unix)]`, fails before it lands, not at the cut. `release.sh` is the one home of the platforms and the toolchain.
- A tool that releases the macOS universal binary alone declares `release = "macos"` in its `agent-cli.toml`, where `true` is all five platforms and `false` is no release. `check` then has no platform to compile, so `agent-cli doctor` asks neither for that mode nor for a gate that runs it; it still asks for `packaging/release.sh`, its `build`, and `serves` with `serve`. The tool keeps a `release.sh` and a `gate.sh` of its own: the skeleton's build and check all five whatever `release` says.
- Before packaging, check every binary's arch, and that `--version` says the release for each one the Mac can run.
- Install is one line per platform:
  - macOS, Linux: `brew install <owner>/tap/<name>`
  - Windows: `scoop bucket add <owner> https://github.com/<owner>/scoop-bucket`, then `scoop install <name>`
- The Homebrew formula and the Scoop manifest are both generated from the built archives (url, hash, version), never written by hand, and pushed to the tap and the bucket; the tap's release workflow fills in the macOS binary's url and hash once it has signed it.
- Each says the same three things in its own words: the CLIs the tool runs (`depends_on` / `depends`), what the installer cannot install (`caveats` / `notes`), and a check that `--version` is the release (`test do`; for Scoop, in `release.sh` before packaging).

## What a cut does

`packaging/release.sh cut <vX.Y.Z>` makes the release. `agent-cli new` writes it; a tool whose `release.sh` is its own writes a `cut` that does the same, leaving out Linux, Windows and Scoop where it releases macOS alone.

factorium runs it, as the step of `factorium.toml`'s `[cut]`, in a tree at the base's tip: `packaging/release.sh cut $FACTORIUM_VERSION`. `[cut]`'s keys, where the version comes from and who tags it are in `factorium help factorium-toml`.

In order, the first failure ending the cut:

1. Refuse when this Mac lacks a tool the build needs, naming the line that installs it.
2. Run `build` at the version, every platform built and checked as above: a tag goes out only on a commit that builds.
3. Put the Linux and Windows archives on the tap's release `<name>-v<version>`, made if it is not there, replacing archives of the same name, and published if it is there as a draft (a `gh release create` that failed uploading leaves one, and a draft's archives have no public URL). Then download each archive back from the release's public URL: one that does not download, or is not the archive built, fails the cut, naming the URL. This comes before the tap's run, whose `build` downloads Linux's from there to write the formula.
4. Push the tag to origin, on `HEAD`: the tap's run checks the tool out at it. A tag origin already has on another commit fails the cut.
5. Run the tap's workflow on the tag, `gh workflow run release.yml -R sunfmin/homebrew-tap -f repo=<name> -f tag=<vX.Y.Z>`, and wait for that run: the newest one titled `<name> <vX.Y.Z>`, and not the one that was newest before the dispatch. A run GitHub never started, one that ended in failure with no runner given to any of its jobs and no step run, is dispatched again on the same tag and archives, as long as the limit leaves time. Any other run that ends in anything but success fails the cut at once: one whose step ran, one cancelled, one with no job. Of every run that ends red the cut prints its jobs' annotations, the only reason there is for a job that never ran, and of one that fails the cut its failed log.
6. Check what the tap published: its formula says the version, the macOS archive the formula names downloads at the formula's sha256, and the binary in it is universal with a valid Developer ID Application signature (`release.sh signed <file>` runs that last check alone).
7. Push the Scoop manifest to the bucket.

- **The wait is bounded**: `RELEASE_WAIT_LIMIT` seconds, counted from the cut's start, so the builds and every run dispatched again are in it. A run still queued is waited for until then: GitHub has given a runner after 973 seconds, and gives up by itself, at 900 or later. The default, 2400, holds builds of 200 seconds, two runs never started and a green one. `[cut]`'s `limit` must be longer, with room for steps 6 and 7: the cut then gives up by itself and undoes what it did, before factorium ends it.
- **A cut that ends early undoes**, in this order: it cancels the run it last dispatched, if that has not completed, then takes away the tag it pushed, so no run is left building a tag that is gone. The archives on the tap's release stay; the cut run again replaces them.
- **A cut that succeeds takes away the tag it pushed too**: factorium tags `HEAD` after the cut, and fails on a tag origin already has.
- **`gh` must be allowed** to push the tool's tags, upload to the tap's releases, run the tap's workflow and push to the bucket. This Mac holds no signing secret: the tap's are the only copies.
