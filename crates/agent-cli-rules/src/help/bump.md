Moving a tool to a newer agent-cli: what can reach the tool, the commands in order, and how to read what changed between two pins.

Nothing here needs a checkout of agent-cli: cargo's clone holds both commits, and the installed binary holds the rules and the skeleton.

## What reaches a tool

- **Its libraries**, at the commit its manifests pin: agent-help, with `agent-help-derive`, and, for a tool that takes it, agent-cli-runtime, with `agent-cli-runtime-pure`. Only a change to these crates' sources can change how the tool builds or runs.
- **The rules and the skeleton**, through the installed `agent-cli`: `agent-cli upgrade` writes the skeleton's files, and `agent-cli doctor` names the drift it can read from the new rules, each with its fix.
- **The release**, by hand, for a released tool whose `packaging/release.sh` is its own, not headed as the skeleton's: a landing that changes [release](help:release) or agent-cli's `packaging/release.sh`, the one the skeleton gives, changes what that script must do. `upgrade` never writes it, and `doctor` reads only which modes it has, not what they do, so no finding is no sign that it is current: read the change, below, and write the same behaviour into the tool's script.
- A landing that changes only agent-cli's own tests, gate, records of mutants or decision records leaves the tool nothing to adapt: move the pin and say so in the commit.

## The steps

1. Have the cut installed: `agent-cli --version` names it, else `brew upgrade sunfmin/tap/agent-cli`. `upgrade` writes, and `doctor` holds the tool to, the commit the installed binary was built from, so an older one gives the wrong commit.
2. Move the pin:
   - A tool whose `agent-cli.toml` records a `skeleton`: `agent-cli upgrade`, which writes each manifest still the skeleton's, pins and header both, and answers what the tool's own files need. Edit no pin under a header by hand.
   - A tool made by hand, which `upgrade` refuses `no_skeleton`, and each manifest `upgrade` answers as the tool's own: set `rev` to the full commit on every line that pins agent-help or agent-cli-runtime, all to the same one.
3. Move the lock file: `cargo update --workspace`, with or without agent-cli-runtime. It fetches the commit. Between two commits whose libraries do not differ, it was seen to change only the `source` lines of agent-cli's crates; `cargo update -p agent-help` was seen to also move unrelated packages to another version of a dependency, which its output does not name and `git diff Cargo.lock` shows.
4. Read what changed in the libraries, below. No change: no code of the tool's to adapt to them.
5. For a released tool whose `packaging/release.sh` is its own, read what changed in the release, below, and take each behaviour it lacks into that script.
6. `agent-cli doctor`: a `pin` finding is a manifest step 2 missed; do the fix of each finding the bump brought. One that is wrong about the tool is agent-cli's to fix: report it there, with the finding and the code it misreads.
7. Run the checks of [hand-in](help:hand-in): the compiler names each call of the libraries that changed.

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
- What changed in the release, for a tool whose `packaging/release.sh` is its own, with the `d`, `old` and `new` above, in the same shell; it prints nothing when nothing did. `help/release.md` says the behaviour, `packaging/release.sh` is one way to write it, and `tests/release.sh` holds the cases to try the tool's own on:

  ```sh
  git -C "$d" diff "$old" "$new" -- crates/agent-cli-rules/src/help/release.md packaging/release.sh tests/release.sh
  ```
- The rules that changed are the same `diff` of `'crates/agent-cli-rules/src/help/*'`: a generator for another language, which pins the rules that hold in any language, reads `'crates/agent-cli-rules/src/help/common/*'`.
