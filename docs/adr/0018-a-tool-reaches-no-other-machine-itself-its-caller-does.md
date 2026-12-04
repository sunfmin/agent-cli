# A tool reaches no other machine itself: its caller does

A tool ran `ssh` inside one of its commands to move work to another host. That made the tool's tests need a stand-in for `ssh` whose real run needs passwordless ssh to localhost, which no host here has, and it fixed in the tool how bytes reach the other machine: a choice its caller is better placed to make. The owner decided the tool should carry no transport of its own and take its input on a pipe instead.

TAOUP names the principle, "Separate policy from mechanism" (ch. 4.3, http://www.catb.org/esr/writings/taoup/html/ch04s03.html), and asks that programs be written so they can be "hijacked cleanly" by others (ch. 7.2): which machine, which account, which tunnel are policy, the caller's. The rules already said `handle` reads only the machine it runs on, and that a tool's own way to another machine is its `serve`.

So a tool reads and writes the machine it runs on, and another machine is reached by its caller: through a pipe, `a | ssh host b -`, or the tool's own `serve`. A tool never runs a remote shell or copy program (`ssh`, `scp`, `sftp`, `rsync` and the like). `agent-cli doctor` holds it: rule `remote_shell` finds a line of a source, its tests and comments aside, that names one of them as the program a call or a list runs, `Command::new("ssh")` or `run(&["rsync", …])`, by file and line. It reads text, so a tool that must run one declares a `[[departure]]` with its own decision record.

The rule is narrow. TAOUP praises a tool that speaks HTTP itself (imgsizer, ch. 14.4: "this eliminated a dependency on an external page-fetching utility") and is against fragile coupling between programs, "complex, fragile remote procedure call (RPC) methods… a rich source of bugs" (ch. 3.2), not against network access. A tool whose job is to call a service's API over HTTP is not caught.

## Considered Options

- **A rule in the help alone**: nothing holds it, and the next tool that needs another host runs `ssh` again.
- **Name the rule `transport`**: `transport` already names how a `Request` reaches `handle`, in-process or HTTP (`help handle`), which a tool may carry. `remote_shell` names only what it may not, and `remote` is already the feature of a tool's client build.
- **Forbid all network access**: it would catch a tool whose job is a service's API, which TAOUP holds up as good.

## Consequences

`doctor` has a rule `remote_shell`, after `compose`; the rule is a section of `help compose`.
