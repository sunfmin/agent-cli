# An older skeleton's templates are read from cargo's clone of agent-cli

Bumping a tool with no capability two skeletons, `upgrade` named six of its own files as ones the new skeleton "may change", with no diff. Two changed, by one dependency line each; four not at all. Telling them apart took extracting the templates at both commits and diffing them by hand.

So, for a file of the tool's own at an older skeleton, `upgrade` diffs what this skeleton writes there against what the older one wrote, both for the tool's capabilities and at the pins it holds, and answers the diff beside the finding. A file the two write the same is no finding.

The older templates are those of the agent-cli commit the tool's `Cargo.toml` pins agent-help to: the commit whose binary wrote the files. They are read from cargo's clones of agent-cli's repository, `$CARGO_HOME/git/db/agent-cli-*`, with `git show <commit>:<path>`. Cargo made the clone when it first built the tool on this machine, so a tool being upgraded has it.

Without that commit, the finding stays as it was: the file is named, with the `agent-cli new` that writes it now. The pure crate takes the history as a trait, `History`, so its tests hold one in memory.

## Considered Options

- **Each past skeleton's templates embedded in the binary**: a copy per version, already turned down in ADR 0014.
- **Fetching the commit from GitHub**: a tool reaches no other machine itself (ADR 0018), and the clone is already here.
- **Cargo's checkouts, `git/checkouts/agent-cli-*/<short commit>`**: plain files, but named by a short commit, and only for each commit built, where the bare clone holds every commit fetched.

## Consequences

The older templates are filled and their sections kept by this skeleton's rules. A placeholder an older template had and this one dropped would show in the diff as written.
