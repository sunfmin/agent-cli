Moving a tool to a newer agent-cli: what can reach the tool, the commands in order, and how to read what changed between two pins.

Nothing here needs a checkout of agent-cli: cargo's clone holds both commits, and the installed binary holds the rules and the skeleton.

## What reaches a tool

- **Its libraries**, at the commit its manifests pin: agent-help, with `agent-help-derive`, and, for a tool that takes it, agent-cli-runtime, with `agent-cli-runtime-pure`. Only a change to these crates' sources can change how the tool builds or runs, and one more pin: they depend on Flux's crates (`flux-rs`, `flux-core`, `flux-alloc`) at the revision agent-cli's root `Cargo.toml` pins under `[workspace.dependencies]` at that commit, which the tool's own Flux pin must equal, or its `Cargo.lock` holds two of each. The tool's pin follows the installed flux-toolchain ([flux](help:flux)), and agent-cli moves its own with the same toolchain, so they differ only while one of the two lags: `grep -c 'name = "flux-rs"' Cargo.lock` answers `1` when they agree. No other pin of agent-cli's reaches the tool.
- **The rules and the skeleton**, through the installed `agent-cli`: `agent-cli upgrade` writes the skeleton's files, and `agent-cli doctor` names the drift it can read from the new rules, each with its fix.
- **The release**, by hand, for a released tool whose `packaging/release.sh` is its own, not headed as the skeleton's: a landing that changes [release](help:release) or agent-cli's `packaging/release.sh`, the one the skeleton gives, changes what that script must do. `upgrade` never writes it, and `doctor` reads only which modes it has, not what they do, so no finding is no sign that it is current: read the change, below, and write the same behaviour into the tool's script, and into `factorium.toml`'s `[cut]` what runs it there, such as the `wait` that a cut split in two modes takes. A cut that waits for no run on GitHub is not split and takes no `wait` ("What a cut does" there).
- A landing that changes only agent-cli's own tests, gate, records of mutants or decision records leaves the tool nothing to adapt: move the pin and say so in the commit.

## The steps

1. Have the cut installed: `agent-cli --version` names it, else `brew upgrade sunfmin/tap/agent-cli`. `upgrade` writes, and `doctor` holds the tool to, the commit the installed binary was built from, so any other gives the wrong commit. When the installed one is newer than the cut asked for, the pin still goes to the cut's commit: run the cut's own binary in steps 2 and 6, as "A cut older than the installed one" below says.
2. Move the pin:
   - A tool whose `agent-cli.toml` records a `skeleton`: `agent-cli upgrade`, which writes each manifest still the skeleton's, pins and header both, and answers what the tool's own files need. Edit no pin under a header by hand.
   - A tool made by hand, which `upgrade` refuses `no_skeleton`, and each manifest `upgrade` answers as the tool's own: set `rev` to the full commit on every line that pins agent-help or agent-cli-runtime, all to the same one.
3. Move the lock file: `cargo update --workspace`, with or without agent-cli-runtime. It fetches the commit. Between two commits whose libraries do not differ, it was seen to change only the `source` lines of agent-cli's crates; `cargo update -p agent-help` was seen to also move unrelated packages to another version of a dependency, which its output does not name and `git diff Cargo.lock` shows.
4. Read what changed in the libraries, below. No change: no code of the tool's to adapt to them.
5. For a released tool whose `packaging/release.sh` is its own, read what changed in the release, below, and take each behaviour it lacks into that script.
6. `agent-cli doctor`, the cut's, until it answers no finding the bump brought: a `pin` finding is a manifest step 2 missed; do the fix of each. One that is wrong about the tool is agent-cli's to fix: report it there, with the finding and the code it misreads.
7. Run the checks of [hand-in](help:hand-in): the compiler names each call of the libraries that changed.

## A cut older than the installed one

`brew upgrade` only goes forward, so take the cut's binary from its release, beside the installed one, which stays as it is. With `v` the cut's version and `p` this machine's platform, `macos-universal`, `linux-arm64` or `linux-x86_64`, this checks the archive against the sha256 the tap's formula gave at that version, and prints `agent-cli <version>`:

```sh
v=<version> p=<platform>
f=agent-cli-$v-$p.tar.gz cut=$(mktemp -d) tap=$(brew --repository sunfmin/tap)
at=$(git -C "$tap" log -1 --format=%H --grep="^agent-cli $v\$")
sum=$(git -C "$tap" show "$at:Formula/agent-cli.rb" | grep -A1 "/$f\"" | sed -n 's/.*sha256 "\(.*\)".*/\1/p')
curl -fsSL -o "$cut/$f" "https://github.com/sunfmin/homebrew-tap/releases/download/agent-cli-v$v/$f" &&
  echo "$sum  $cut/$f" | shasum -a 256 -c - && tar -xzf "$cut/$f" -C "$cut" && "$cut/agent-cli" --version
```

Then step 2 is `"$cut/agent-cli" upgrade` and step 6 `"$cut/agent-cli" doctor`, in the same shell, or by the path the check printed. The bump is held to that `doctor`, not the installed one's: what only the installed one finds comes from a later cut, and is the next bump's.

## What changed between two pins

Cargo keeps a clone of agent-cli with its history, there once step 3 has fetched the new commit. With `old` and `new` the two full commits, this prints the library files that differ, and nothing when none does:

```sh
old=<commit> new=<commit>
for d in "${CARGO_HOME:-$HOME/.cargo}"/git/db/agent-cli-*; do
  git -C "$d" cat-file -e "$new" 2>/dev/null || continue
  git -C "$d" diff --stat "$old" "$new" -- 'crates/agent-help*/*' 'crates/agent-cli-runtime*/*' ':!*/tests/*'
  break
done
```

- Without `--stat` it is the change itself; `git -C "$d" log --first-parent --oneline "$old..$new"` lists the landings, one line each.
- What changed in the release, for a tool whose `packaging/release.sh` is its own, with the `d`, `old` and `new` above, in the same shell; it prints nothing when nothing did. `help/release.md` says the behaviour, `packaging/release.sh` is one way to write it, and `tests/release.sh` holds the cases to try the tool's own on, and the template `factorium.toml` how `[cut]` runs it:

  ```sh
  git -C "$d" diff "$old" "$new" -- crates/agent-cli-rules/src/help/release.md packaging/release.sh tests/release.sh crates/agent-cli-skeleton/templates/factorium.toml
  ```
- Whether the libraries' Flux revision moved is the same `diff` of `Cargo.toml`, agent-cli's root manifest: a moved `rev` on the `flux-rs.git` lines asks the tool's own Flux pin to move with it, as `agent-cli upgrade` does for a tool `new` made, after `brew upgrade sunfmin/tap/flux-toolchain`.
- Whether the skeleton's number moved: `agent-cli --help` names the installed one's beside `agent-cli upgrade` ("this agent-cli's skeleton, <n>"), `agent-cli.toml`'s `skeleton` the tool's. It asks nothing by itself: what `upgrade` and `doctor` answer, steps 2 and 6, is all it brings, and a tool made by hand has none.
- A rule of `doctor` added or changed: the cut's `agent-cli doctor --help` names each rule and what it reads, and whether one applies to the tool is the cut's `doctor` itself, step 6: its source under `crates/agent-cli-skeleton/src/drift/` needs no reading.
- The rules that changed are the same `diff` of `'crates/agent-cli-rules/src/help/*'`: a generator for another language, which pins the rules that hold in any language, reads `'crates/agent-cli-rules/src/help/common/*'`.
- The skeleton that changed is the same `diff` of `crates/agent-cli-skeleton/templates`, each template named for the file it becomes (`skill/SKILL.md` is `skills/<name>/SKILL.md`, `gitignore` is `.gitignore`, `core/` is `crates/<name>-core/`), and of `packaging/release.sh` and `tests/postgres.sh`, which the skeleton copies whole. A seed, a file `new` writes unheaded (`README.md`, `skills/<name>/SKILL.md`, `.gitignore`, the gate's workflow), is the tool's own from then on: no bump writes it, and `upgrade` answers what the newer skeleton writes there as a finding with its `diff`. A tool made by hand reads that `diff` here instead, and takes into its own file what it lacks.
