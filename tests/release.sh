#!/bin/sh
# Exercises packaging/release.sh with a stand-in cargo, rustup and lipo: its
# check and its builds take the all-in-one build, every feature of the binary
# crate, and for a tool with `serve` the universal binary is refused unless
# its --help lists `<name> serve`, as a default-features build does not.
# Nothing is fetched or built.
set -eu
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail() {
    echo "tests/release.sh: $1" >&2
    echo "--- log" >&2
    cat "$tmp/log" >&2
    echo "--- out" >&2
    cat "$tmp/out" >&2
    exit 1
}
: >"$tmp/log"
: >"$tmp/out"

repo=$tmp/repo
mkdir -p "$repo/packaging" "$repo/crates/demo" "$tmp/bin" "$tmp/home"
cp "$root/packaging/release.sh" "$repo/packaging/release.sh"
printf '[package]\nname = "demo"\ndescription = "A demo"\n' >"$repo/crates/demo/Cargo.toml"
printf '[workspace]\n' >"$repo/Cargo.toml"
tool() {
    printf 'name = "demo"\nskeleton = 16\nwith = [%s]\nrelease = true\n' "$1" >"$repo/agent-cli.toml"
}

# The stand-in cargo logs each command; `build --target <t>` writes a binary
# whose --version says $DEMO_RELEASE and whose --help lists `demo serve` only
# when it was built with --all-features, unless $DEFAULT_ONLY drops them.
cat >"$tmp/bin/cargo" <<'MOCK'
#!/bin/sh
echo "cargo $*" >>"$LOG"
[ "$1" = build ] || exit 0
serve=
case " $* " in *" --all-features "*) [ -n "${DEFAULT_ONLY:-}" ] || serve=yes ;; esac
while [ $# -gt 0 ]; do
    [ "$1" = --target ] && t=$2
    shift
done
mkdir -p "target/$t/release"
{
    echo '#!/bin/sh'
    echo "[ \"\$1\" = --version ] && { echo 'demo $DEMO_RELEASE'; exit 0; }"
    echo "echo '- \`demo add\`: Adds one.'"
    [ -z "$serve" ] || echo "echo '- \`demo serve\`: Serves handle over HTTP.'"
} >"target/$t/release/demo"
chmod +x "target/$t/release/demo"
MOCK
cat >"$tmp/bin/rustup" <<MOCK
#!/bin/sh
[ "\$1" = which ] && { echo "$tmp/bin/cargo"; exit 0; }
exit 0
MOCK
# lipo: -create copies the first slice; -archs says both.
cat >"$tmp/bin/lipo" <<'MOCK'
#!/bin/sh
case "$1" in
-create) cp "$4" "$3" ;;
-archs) echo "x86_64 arm64" ;;
esac
MOCK
# What `doctor` asks for, so check runs; curl fails, so a build stops after
# the universal binary, at the Linux archives it cannot download.
for t in zig cargo-zigbuild cargo-xwin file zip ruby gh lipo codesign; do
    [ -f "$tmp/bin/$t" ] || printf '#!/bin/sh\nexit 0\n' >"$tmp/bin/$t"
done
printf '#!/bin/sh\nexit 22\n' >"$tmp/bin/curl"
chmod +x "$tmp/bin"/*
# release <VAR=value> <argument>...: release.sh run with the stand-ins and
# the one variable more.
release() {
    : >"$tmp/log"
    with=$1
    shift
    env HOME="$tmp/home" PATH="$tmp/bin:/usr/bin:/bin" LOG="$tmp/log" "$with" \
        sh "$repo/packaging/release.sh" "$@" >"$tmp/out" 2>&1
}

# check checks the all-in-one build for each platform built here.
tool '"db", "serve"'
release DEFAULT_ONLY= check || fail "check failed"
[ "$(grep -c -- '^cargo .*check -p demo --all-features ' "$tmp/log")" = 3 ] ||
    fail "check did not check -p demo --all-features for each of the three platforms"

# check needs of the cut's tools only zig (Linux's C compiler) and cargo-xwin:
# without the others it checks; without either it refuses, naming it.
mkdir -p "$tmp/only"
for t in cargo rustup zig cargo-xwin; do cp "$tmp/bin/$t" "$tmp/only/$t"; done
# The shell's utilities, and nothing else of /usr/bin, which holds file, zip,
# curl, lipo and codesign on a Mac.
for t in sed tr awk dirname grep head cut uname cat env; do ln -s "$(command -v "$t")" "$tmp/only/$t"; done
only() {
    : >"$tmp/log"
    env HOME="$tmp/home" PATH="$tmp/only:/bin" LOG="$tmp/log" DEFAULT_ONLY= \
        /bin/sh "$repo/packaging/release.sh" check >"$tmp/out" 2>&1
}
only || fail "check refused with zig and cargo-xwin but not the rest of the cut's tools"
[ "$(grep -c -- '^cargo .*check -p demo --all-features ' "$tmp/log")" = 3 ] ||
    fail "check with only zig and cargo-xwin did not check the three platforms"
for t in zig cargo-xwin; do
    mv "$tmp/only/$t" "$tmp/$t.aside"
    only && fail "check passed without $t"
    grep -q "$t" "$tmp/out" || fail "check refused without $t without naming it"
    grep -q '^cargo ' "$tmp/log" && fail "check ran cargo without $t"
    mv "$tmp/$t.aside" "$tmp/only/$t"
done

# build builds both macOS slices with every feature, and takes the binary,
# which lists `demo serve`; it stops at the Linux archives curl cannot fetch.
release DEFAULT_ONLY= build v1.2.3 "$tmp/out-dir" && fail "build passed with no Linux archives to fetch"
[ "$(grep -c -- '^cargo build -p demo --all-features --release ' "$tmp/log")" = 2 ] ||
    fail "build did not build both macOS slices with -p demo --all-features"
grep -q '^release: macos-universal: .*demo 1.2.3$' "$tmp/out" ||
    fail "build did not take the all-in-one universal binary"
release DEFAULT_ONLY= serves "$tmp/out-dir/demo" || fail "serves refused the all-in-one build"

# A default-features binary has no `demo serve`: the build refuses it.
release DEFAULT_ONLY=yes build v1.2.3 "$tmp/out-dir" && fail "build took a default-features binary"
# shellcheck disable=SC2016 # the backquotes are the message's
grep -q 'is not the all-in-one build: its --help lists no `demo serve`' "$tmp/out" ||
    fail "build refused the default-features binary without saying why"
grep -q macos-universal "$tmp/out" && fail "build went on past a default-features binary"
release DEFAULT_ONLY= serves "$tmp/out-dir/demo" && fail "serves took a default-features binary"

# A tool without `serve` has nothing more to list.
tool '"db"'
release DEFAULT_ONLY= serves "$tmp/out-dir/demo" || fail "serves refused a tool without serve"
exit 0
