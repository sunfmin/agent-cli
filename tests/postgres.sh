#!/bin/sh
# The Postgres agent-cli-runtime's `postgres` tests run: prints the directory
# of its initdb, pg_ctl and postgres, the major version below, found on the
# PATH or where pixi installs it, or refuses naming the line that installs it.
# The tests start a throwaway cluster of their own with it, on a unix socket
# in a temp dir; gate.sh runs this first so a host without it is told so once.
set -e
major=18
install="pixi global install postgresql=$major"
for dir in "$(dirname "$(command -v initdb 2>/dev/null || echo /none/initdb)")" "$HOME/.pixi/bin"; do
    [ -x "$dir/initdb" ] && [ -x "$dir/pg_ctl" ] && [ -x "$dir/postgres" ] || continue
    have=$("$dir/postgres" --version | sed -n 's/^postgres (PostgreSQL) \([0-9]*\).*/\1/p')
    if [ "$have" != "$major" ]; then
        echo "postgres: the tests run PostgreSQL $major, and $dir/postgres is ${have:-of no version it says}. Install it: $install" >&2
        exit 1
    fi
    echo "$dir"
    exit 0
done
echo "postgres: the tests run PostgreSQL $major, and no initdb, pg_ctl and postgres are on the PATH or in ~/.pixi/bin. Install it: $install" >&2
exit 1
