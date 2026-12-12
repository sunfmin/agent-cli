# The gate runs truefit check, and refuses an older truefit

Up to skeleton 22 a new tool's gate ran `truefit contract`, which judges only the stand-ins `truefit.toml` declares, and the skeleton declared none nor said where one goes: across this host's repositories nine stand-ins went unjudged. The owner answered the recommendation, one `truefit check` and the generators taking it by default, with "都按照你的推荐开票吧" (Felix, 2026-12-12, control-center session).

So the skeleton's `gate.sh` runs `truefit check` (`truefit check --help`), in place of `truefit contract` and never beside `truefit promise`. A stand-in found that no `[[standin]]` declares fails, and so does a promise no test keeps; a tool with neither passes. Real runs stay at idle, in `truefit next --all`.

The gate first refuses a `truefit --version` older than `agent_cli_skeleton::TRUEFIT`, the first release with `check`, naming the upgrade: an older truefit is never run in an older step's place. The common rule, read by other languages' generators, names no number.

`[promises] tests` takes nextest's list whole before `sed` reads it: truefit runs it with `sh -c`, where a pipe ending in `sed` turned a suite that did not build into an empty list and exit 0. `truefit.toml` is a seed, so a tool's own keeps its line until it changes it.

The rule `fit` reads commands, not comments, and asks a `gate.sh` the tool owns for `truefit check`; one still the skeleton's is `upgrade`'s.

A gate made by hand takes the guard's lines from `agent-cli help gate`, which prints them cut from the skeleton's `gate.sh` and filled from `TRUEFIT` (`agent_cli_skeleton::truefit_guard`); the rule's fix names the check, its version, and that topic. No tool copies the number. `doctor` does not ask a hand-made gate that runs `truefit check` for the guard: a truefit without `check` fails that step anyway, so the gate is red either way and the guard only names the upgrade more plainly.

agent-cli's own `[contract] standins` named a place truefit looks unasked, and truefit 0.1.44 then counted each stand-in twice and registered none, so the line is gone.

`factorium worker exclusive -- truefit check` in agent-cli's root: 53.0s cold, at factorium's load 63 to 75; 8s warm.

## Considered Options

- **A script of each tool's own beside its gate**: what a stand-in owes would live in every tool, not in truefit.
- **`truefit contract` and `truefit promise`, both**: two runs of what `check` runs once, still blind to an undeclared stand-in.
- **Falling back to `truefit contract` on an older truefit**: one tree, green on one machine and red on another.
