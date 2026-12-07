Check each of these before a tool ships.

- [ ] No pure package does I/O; the prover proves every function of each, none exempted
- [ ] Each pure package refines the tool's own decisions, each refinement seen to refuse a broken body, past the trip-ups [the prover](help:flux) names
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] The help library's `check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] Running a write's `undo` restores the world as it was before the write, and no `undo` line carries a secret value
- [ ] Every command is a `Request` answered by `handle`; run locally and through `serve`, it answers the same JSON and exit code
- [ ] Each command's help says which machine it reads, and, with `jobs` or `stream`, whether it is a job or a stream
- [ ] The generator's `doctor` finds no drift, or each departure is declared in the tool file
- [ ] The release build, at the tag's commit, builds each platform the tool ships, and the release publishes them
- [ ] The installed `--version` equals the tag
