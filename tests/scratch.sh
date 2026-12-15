#!/bin/sh
# What scratch.sh does with TMPDIR: a run's own directory under the host's,
# gone as the run ends, passed, failed or stopped, with the run's status.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
host=$(mktemp -d)
trap 'rm -rf "$host"' EXIT
fail() {
    echo "tests/scratch.sh: $1" >&2
    exit 1
}
left() {
    [ -z "$(ls -A "$host")" ] || fail "$1 left $(ls -A "$host") in the host's temp dir"
}

# A run that writes into its TMPDIR: it is under the host's, SCRATCH_HOST
# names the host's, and nothing stays.
said=$(TMPDIR=$host/ "$root/scratch.sh" sh -c 'touch "$TMPDIR/made" && mktemp >/dev/null && echo "$TMPDIR $SCRATCH_HOST"')
case $said in
"$host/ac."*" $host") ;;
*) fail "the run saw TMPDIR and SCRATCH_HOST as $said, not $host/ac.* and $host" ;;
esac
left "a run that passed"

# A failing run's status is scratch.sh's, and it too leaves nothing.
status=0
TMPDIR=$host "$root/scratch.sh" sh -c 'touch "$TMPDIR/made"; exit 3' || status=$?
[ "$status" = 3 ] || fail "a run that exited 3 ended scratch.sh with $status"
left "a run that failed"

# A run stopped by TERM, its process group whole, as a gate past its limit
# is: job control gives the run a group of its own.
set -m
TMPDIR=$host "$root/scratch.sh" sh -c 'touch "$TMPDIR/made"; sleep 30' &
pid=$!
set +m
while [ -z "$(find "$host" -name made 2>/dev/null)" ]; do sleep 0.1; done
kill -TERM -- "-$pid"
{ wait "$pid" || true; } 2>/dev/null
left "a run stopped by TERM"
