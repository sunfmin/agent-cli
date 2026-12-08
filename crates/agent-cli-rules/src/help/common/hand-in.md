Handing a change in: the checks of what it touched, the scripts, README, dependencies and lock file it carries.

## Green gate

The repo's `gate.sh` defines "may land" ([gate](help:gate)). Where you run it, run it whole. Where the process that runs you runs it on the landing (factorium does), run the checks of what the change touched: the formatter's check, the language's checks with every warning an error, the tests of each package touched, its documentation's examples among them, and `docfit check`.

## What the change carries

- A script it adds is committed executable (`100755` in `git ls-files -s`).
- The README says how to install the tool and sends the reader to `--help` for the rest. A change to an install line or a requirement changes the README with it.
- A dependency it adds is named in the hand-in with its version, its licence and why no package already in the lock file does the work.
- The lock file is the whole workspace's: commit it with the change that moves it, even where the change is to one package. On a merge conflict only in it, take the base's whole and let the build tool add only what your packages need; never resolve every package again, which moves versions the change has nothing to do with.
