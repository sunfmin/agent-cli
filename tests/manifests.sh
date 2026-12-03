#!/bin/sh
# Every tracked file named Cargo.toml is the workspace's or a member's
# manifest. Cargo, fetching this repo as a git dependency, parses every file
# so named to find the package by name, and prints an error for each that is
# not a manifest (a template, say), in every build of every consumer: name
# such a file otherwise (`Cargo.toml.tmpl`).
set -eu
cd "$(dirname "$0")/.."
members=$(cargo metadata --no-deps --format-version 1 |
    grep -o '"manifest_path":"[^"]*"' | sed 's|^"manifest_path":"||; s|"$||; s|^'"$PWD"'/||')
stray=$(git ls-files -- 'Cargo.toml' '*/Cargo.toml' |
    grep -vxF -e Cargo.toml -e "$members" || true)
if [ -n "$stray" ]; then
    echo "manifests: tracked files named Cargo.toml that are no workspace member's manifest; cargo reads each as one in every git consumer's build: rename them (a template to Cargo.toml.tmpl):" >&2
    echo "$stray" >&2
    exit 1
fi
