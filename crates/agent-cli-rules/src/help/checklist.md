Check each of these before a tool ships.

- [ ] No pure crate does I/O; Flux says `0 trusted; 0 ignored`
- [ ] Each pure crate refines the tool's own decisions, each refinement seen to refuse a broken body; `str::len` has no Flux spec, so a text's bound is a type whose only constructor checks it, and a loop keeps one counter, the other derived ([flux](help:flux))
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] `agent_help::check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] Every command is a `Request` answered by `handle`; run locally and through `serve`, it answers the same JSON and exit code
- [ ] Each command's help says which machine it reads, and, with `jobs` or `stream`, whether it is a job or a stream
- [ ] `agent-cli doctor` finds no drift, or each departure is declared in `agent-cli.toml`
- [ ] `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms, and the tap's release workflow publishes them
- [ ] The installed `--version` equals the tag
