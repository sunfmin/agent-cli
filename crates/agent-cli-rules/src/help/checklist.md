Check each of these before a tool ships.

- [ ] No pure crate does I/O; Flux says `0 trusted; 0 ignored`
- [ ] One JSON object per command; failure is `{"error"}` and non-zero
- [ ] An agent that never saw the tool runs its first command from `--help` and that command's `--help` alone
- [ ] `agent_help::check` passes in a test, and help names nothing the reader cannot open
- [ ] Every error carries the line that fixes it
- [ ] Killing it mid-run and running it again loses nothing
- [ ] `packaging/release.sh build`, run on a Mac at the tag's commit, builds all five platforms, and the tap's release workflow publishes them
- [ ] The installed `--version` equals the tag
