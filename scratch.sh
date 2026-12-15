#!/bin/sh
# Runs its arguments with TMPDIR a directory of their own, made under the
# host's temp dir and removed as they end, passed, failed or stopped: what a
# test, a mktemp or a fit makes there never outlives the run, even when the
# step that made it forgot it: a gate run of 2026-12-15 left 180 entries
# of its tests in TMPDIR, and 24,654 had piled up there. gate.sh runs itself
# under it, and so do factorium's idle tasks (factorium.toml). SCRATCH_HOST
# is the host's temp dir, for what a run keeps at one path across runs and
# removes itself.
#
# The name is short: a test's Postgres cluster keeps its unix socket under
# TMPDIR, and its path is at most 103 bytes on macOS.
set -eu
host=${TMPDIR:-/tmp}
host=${host%/}
dir=$(mktemp -d "$host/ac.XXXXXX")
trap 'rm -rf "$dir"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
SCRATCH_HOST=$host TMPDIR=$dir "$@"
