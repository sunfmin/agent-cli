# `new` sets a tool up whole, and its seeds are the tool's own

The owner asked for one tool an agent learns how a CLI is made from (Felix, 2026-12-03, control-center session: "我想做一个创建 CLI 工具的命令行工具 … 他把我的 3 个 fit 都自动集成进来。把我的 rolesmith 里面的 rust CLI 那些角色也搞进来。目的是让 AI 只通过这一个工具，就知道按照我的方式怎么创建一个 CLI 工具"), every design question after it answered with the recommended option. So `agent-cli new` is the one home of a new Rust CLI's setup: the skeleton, its gate with the three fits, `factorium.toml`, the CI workflow, the release, and its agents' role.

Besides the files of the skeleton, `new` writes seeds: the tool's agent-cli.toml, .gitignore, factorium.toml, slimfit.toml, truefit.toml and CI workflow. A seed is written unheaded, the tool's own from the start, and `upgrade` and `add` never write it, since the tool, a fit or rolesmith goes on editing it: the owner sets `fast_limit` and moves `TAP_REV`, truefit's promises are registered, rolesmith writes its lines into .gitignore.

`packaging/release.sh` is this repo's own script, as `verify.sh` is, and the same for every tool: it reads the tool's name from `agent-cli.toml`, so a released tool gets it headed, as the skeleton's, and a tool made with `--no-release` gets neither it nor `[cut]`.

`new` then runs, in the new tool's directory, each program in a module of its own (`crates/agent-cli/src/`): `git init` and `git add`, `rolesmith use`, `docfit init`, `slimfit init` and `truefit promise`; and before it plans, `brew tap-info` for the tap's commit.

What a program records, it writes in its own format: the role's revision is the one this machine's rolesmith source has when `new` runs, never one fixed in a template. A program that fails or is missing is a finding with what to run by hand, and the files are written whatever it answers. `new` takes no step outside the machine: the repository, the push and the factorium checkout stay the tech lead's.

The tests run each program but git by a stand-in first on their PATH, and `truefit.toml`'s `[contract]` holds each stand-in to its real program by the parts `new` reads. The gate's samples run the real ones, so the sample's own gate holds what they wrote.

## Considered Options

- **Seeds headed like the rest of the skeleton**: each would be `edited` drift the day a person, a fit or rolesmith wrote to it, as each is meant to.
- **rolesmith.toml written by `new` with the revision read from `rolesmith source list`**: a second writer of rolesmith's record, and no CLAUDE.md section telling a fresh clone's agent to sync it.
- **slimfit.toml left to `slimfit init`, `mutants_target` added after**: an edit of the fit's file by text. Seeded, slimfit keeps it as it is and measures by it.
- **The fits' inits left as findings for the agent to run**: the setup would have a second home, the agent's memory of the steps.
- **CLAUDE.md a truefit source**: rolesmith's instructions to agents, not promises.
