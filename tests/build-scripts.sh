#!/bin/sh
# No build script reads CARGO_MANIFEST_DIR with env!: env! fixes the path when
# the script is compiled, and cargo reuses the compiled script in a tree moved
# or copied with its target/, which then reads the old path. Read it when the
# script runs: std::env::var_os("CARGO_MANIFEST_DIR").
set -eu
cd "$(dirname "$0")/.."
found=$(git ls-files -- 'build.rs' '*/build.rs' | xargs grep -n 'env!("CARGO_MANIFEST_DIR")' || true)
if [ -n "$found" ]; then
    echo "build-scripts: env!(\"CARGO_MANIFEST_DIR\") in a build script reads the path it was compiled at, wrong in a tree moved with its target/: read it at run time, std::env::var_os(\"CARGO_MANIFEST_DIR\"):" >&2
    echo "$found" >&2
    exit 1
fi
