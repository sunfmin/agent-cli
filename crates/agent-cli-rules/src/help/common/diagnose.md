When a tool is reported broken, build the loop before any theory: one command that goes red on the symptom.

- First one command, already run, that goes red on the symptom as reported (its JSON key, its exit code, a stand-in's recorded call), the same each run, in seconds, unattended: a failing test, the binary on a fixture input, a property test, or `git bisect run` when it once worked. Reading source for a cause before that command exists is the failure the loop prevents.
- A failure that comes and goes: pin the clock and seed passed in, loop it, run it in parallel, until it goes red often enough to chase. With no loop after trying, say so, naming what you tried.
- Minimise: cut the input, the flags and the stand-in's state one at a time, rerunning the loop after each cut, until every part left is needed for red; for a property, its test's shrinking does it.
- Rank three to five causes, each with what it predicts, and test them in order, one change at a time. A probe writes to stderr under one tag, never to stdout, whose one JSON object it would break.
- The minimised repro becomes the regression test at the seam where the bug happens, red before the fix and green after; then the first loop runs again. Where no seam reaches it, that is the finding: the change says so, never a test faked nearby.
- Done when the first loop is green, the regression test is in, a search for the probe's tag finds nothing, and the change names the cause found.
