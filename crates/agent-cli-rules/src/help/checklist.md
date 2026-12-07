## In Rust

- [ ] Flux says `0 trusted; 0 ignored`
- [ ] `agent_help::check` passes in a test
- [ ] `packaging/release.sh build` is the release build: run on a Mac at the tag's commit, it builds all five platforms, or macOS alone where `agent-cli.toml` says `release = "macos"`, and the tap's release workflow publishes them
