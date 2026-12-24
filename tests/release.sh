#!/bin/sh
# Exercises packaging/release.sh with a stand-in cargo, rustup and lipo: its
# check and its builds take the all-in-one build, every feature of the binary
# crate, and for a tool with `serve` the universal binary is refused unless
# its --help lists `<name> serve`, as a default-features build does not.
# Then its cut, with a stand-in gh: which of the tap's runs it runs again,
# what it undoes, when it exits 75 for want of a runner, that the tap's release serves the archives before, what each
# of its two parts does alone, and TERM in the second. Nothing is fetched or
# built.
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
# cargo-xwin: the cache it runs with, that cache's MSVC CRT and SDK, and the
# clang PATH finds for it; $CC_FAILS fails it as cc-rs does when the C
# compiler fails.
if [ "$1" = xwin ]; then
    echo "xwin cache $XWIN_CACHE_DIR, its xwin $(readlink "$XWIN_CACHE_DIR/xwin"), clang $(readlink "$(command -v clang)")" >>"$LOG"
    [ -z "${CC_FAILS:-}" ] || {
        printf '  --- stderr\n\n\n  error occurred in cc-rs: command did not execute successfully (status code exit status: 1): "clang-cl" "-nologo" "-c" "sqlite3/sqlite3.c"\n\n' >&2
        exit 101
    }
fi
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

# The Windows check's C compiler is the clang xcrun finds, even when a clang
# that fails (mise's shim of a clang it does not have) comes first on PATH,
# and cargo-xwin's link to it is in this tree's own cache, not the host's,
# whose MSVC CRT and SDK it shares: no other run's PATH repoints it.
mkdir -p "$tmp/shims" "$tmp/xcode"
printf '#!/bin/sh\necho "mise ERROR clang-cl is not a valid shim" >&2\nexit 1\n' >"$tmp/shims/clang"
printf '#!/bin/sh\nexit 0\n' >"$tmp/xcode/clang"
printf '#!/bin/sh\n[ "$*" = "--find clang" ] && echo %s/xcode/clang\n' "$tmp" >"$tmp/bin/xcrun"
chmod +x "$tmp/shims/clang" "$tmp/xcode/clang" "$tmp/bin/xcrun"
shimmed() {
    : >"$tmp/log"
    env HOME="$tmp/home" PATH="$tmp/shims:$tmp/bin:/usr/bin:/bin" LOG="$tmp/log" DEFAULT_ONLY= "$@" \
        sh "$repo/packaging/release.sh" check >"$tmp/out" 2>&1
}
shimmed || fail "check failed with a failing clang first on PATH"
grep -qx "xwin cache $repo/target/cargo-xwin, its xwin $tmp/home/Library/Caches/cargo-xwin/xwin, clang $tmp/xcode/clang" "$tmp/log" ||
    fail "the Windows check did not run in the tree's own cargo-xwin cache with xcrun's clang"

# A Windows check whose C compiler fails says so, not that unix code wants
# #[cfg(unix)].
shimmed CC_FAILS=yes && fail "check passed with a failing C compiler"
grep -q "^release: demo does not compile for windows-x86_64 (x86_64-pc-windows-msvc): its C compiler failed" "$tmp/out" ||
    fail "check did not say the C compiler failed"
grep -q 'cfg(unix)' "$tmp/out" && fail "check blamed #[cfg(unix)] for a failing C compiler"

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

# The dry run refuses a desc that says nothing of what the tool does, naming
# the rule each breaks, and builds nothing.
desc() {
    printf '[package]\nname = "demo"\ndescription = "%s"\n' "$1" >"$repo/crates/demo/Cargo.toml"
}
long=$(printf 'Keeps entries%070d' 0)
for bad in "|is empty" "$long|more than Homebrew's 80" "Demo keeps entries|starts with the tool's name" \
    "Keeps the binary's entries|says how the tool is built" "Parses a command into entries|says how the tool is built" \
    "Keeps entries.|ends with a period"; do
    desc "${bad%%|*}"
    release DEFAULT_ONLY= dry-run v1.2.3 && fail "the dry run took the desc '${bad%%|*}'"
    grep -qF "${bad#*|}" "$tmp/out" || fail "the dry run refused '${bad%%|*}' without saying it ${bad#*|}"
    grep -q '^cargo ' "$tmp/log" && fail "the dry run built"
    release DEFAULT_ONLY= build v1.2.3 "$tmp/out-dir" && fail "build took the desc '${bad%%|*}'"
    grep -q '^cargo ' "$tmp/log" && fail "build built before refusing the desc '${bad%%|*}'"
done
good="Rules and generator for Rust CLIs whose help is the manual agents read first"
desc "$good"

# Without a skill the formula has no audience; with one it is marked a tool
# for agents, with when to reach for it, the skill's description on one
# line; a skill whose description does not begin `Use when` is refused.
release DEFAULT_ONLY= dry-run v1.2.3 || fail "the dry run refused the desc '$good'"
grep -qx "  desc \"$good\"" "$tmp/out" || fail "the dry run's formula has not the desc"
grep -q 'audience' "$tmp/out" && fail "the formula of a tool without a skill is marked for agents"
if command -v ruby >/dev/null; then ruby -c "$tmp/out" >/dev/null || fail "the formula is not Ruby"; fi
mkdir -p "$repo/skills/demo"
printf -- '---\nname: demo\ndescription: Use when a task keeps entries\n---\n\n# demo\n' >"$repo/skills/demo/SKILL.md"
release DEFAULT_ONLY= dry-run v1.2.3 || fail "the dry run refused a tool with a skill"
[ "$(sed -n 2,3p "$tmp/out")" = "$(printf '  # audience: agent\n  # agent-when: Use when a task keeps entries')" ] ||
    fail "the formula of a tool with a skill is not marked for agents first in its class"
printf -- '---\nname: demo\ndescription: >\n  Use when a task\n  keeps entries\n---\n' >"$repo/skills/demo/SKILL.md"
release DEFAULT_ONLY= dry-run v1.2.3 || fail "the dry run refused a folded skill description"
grep -qx '  # agent-when: Use when a task keeps entries' "$tmp/out" || fail "the folded description is not on one line"
printf -- '---\nname: demo\ndescription: "Keeps entries. Use when a task needs it"\n---\n' >"$repo/skills/demo/SKILL.md"
release DEFAULT_ONLY= dry-run v1.2.3 && fail "the dry run took a skill description not beginning Use when"
grep -q "skills/demo/SKILL.md's description does not begin with \`Use when\`" "$tmp/out" ||
    fail "the dry run refused the skill without naming the rule"
rm -r "$repo/skills"

# The cut, against a git origin of its own and a stand-in gh that answers as
# GitHub does and applies --jq with jq. $GH/plan names how each dispatched run
# goes, a line a run, the last line again for every run after it, and
# $GH/release how the tap's release is before the cut, `draft` or `published`
# (no file: not there); an archive named in $GH/lost is never served:
#   ok      its step runs, and it ends green 195s after its dispatch
#   red     its step fails, 60s after
#   lost    GitHub gives it no runner, and fails it 903s after, as it does
#   partly  as lost, but only its macOS job: one beside it ran, green, and one
#           was skipped, as in the runs of a tool the tap tests elsewhere first
#   mixed   as partly, but the job that ran failed
#   busy    as partly, but the job beside the macOS one goes on until the end
#   skipped it fails with no job but a skipped one
#   stopped someone cancels it in the queue, 60s after
#   nojobs  its workflow does not start, so it has no job
#   approval it waits for someone to approve it, and has had no runner
#   unsent  TERM comes as it is dispatched, and GitHub never has it
#   unanswered GitHub makes it, and `gh workflow run` fails, its answer lost
# Time is $GH/clock: `sleep` moves it and `date +%s` reads it, so a cut waits
# its real limits in no time. TERM comes in the first sleep that ends at
# $GH/term or later: factorium sends it to every process of the session, so to
# the sleep and the script both.
cat >"$tmp/bin/gh" <<'MOCK'
#!/bin/sh
echo "gh $*" >>"$LOG"
jq= last=
for a in "$@"; do
    [ "$last" = --jq ] && jq=$a
    last=$a
done
answer() { if [ -n "$jq" ]; then jq -r "$jq"; else cat; fi; }
now=$(cat "$GH/clock")
runs=$(ls "$GH/runs" | sort -n)
# of <run>: its kind, and its status and conclusion now.
of() {
    read -r kind at <"$GH/runs/$1"
    case $kind in
    ok) ends=195 conclusion=success ;;
    red) ends=60 conclusion=failure ;;
    lost | partly | mixed | busy | skipped) ends=903 conclusion=failure ;;
    stopped) ends=60 conclusion=cancelled ;;
    nojobs) ends=0 conclusion=startup_failure ;;
    approval) ends=99999 conclusion=cancelled ;;
    esac
    status=completed
    [ $((now - at)) -ge "$ends" ] || {
        conclusion=
        case $kind in ok | red | partly | mixed | busy) status=in_progress ;; approval) status=waiting ;; *) status=queued ;; esac
    }
}
# went <conclusion>: a job's, as JSON: null while its run goes on.
went() { if [ "$status" = completed ]; then echo "\"$1\""; else echo null; fi; }
case "$1 $2" in
"release view")
    [ -f "$GH/release" ] || {
        echo "release not found" >&2
        exit 1
    }
    if [ "$(cat "$GH/release")" = draft ]; then d=true; else d=false; fi
    echo "{\"isDraft\": $d}" | answer
    ;;
# What the release holds, in $GH/assets: a draft's too, served only once it is
# published.
"release create" | "release upload")
    [ "$2" = upload ] || [ ! -f "$GH/release" ] || {
        echo "a release with the same tag name already exists" >&2
        exit 1
    }
    [ -f "$GH/release" ] || echo published >"$GH/release"
    mkdir -p "$GH/assets"
    for a in "$@"; do
        [ -f "$a" ] || continue
        grep -qxF "$(basename "$a")" "$GH/lost" 2>/dev/null || cp "$a" "$GH/assets/"
    done
    ;;
"release edit")
    case " $* " in *" --draft=false "*) echo published >"$GH/release" ;; esac
    ;;
"run cancel") ;;
"workflow run")
    n=$(($(echo "$runs" | grep -c .) + 1))
    kind=$(sed -n "${n}p" "$GH/plan")
    [ "$kind" != unsent ] || {
        kill -TERM "$PPID"
        exit 143
    }
    echo "${kind:-$(tail -n1 "$GH/plan")} $now" >"$GH/runs/$n"
    [ "$kind" != unanswered ] || {
        echo "HTTP 502: Server Error" >&2
        exit 1
    }
    ;;
"run list")
    for r in $runs; do echo "{\"databaseId\": $r, \"displayTitle\": \"demo v1.2.3\"}"; done | jq -s . | answer
    ;;
"run view")
    of "$3"
    case " $* " in
    *" --log-failed "*) [ "$kind" != red ] || echo "the failed step's log" ;;
    *) echo "{\"status\": \"$status\", \"conclusion\": \"$conclusion\"}" | answer ;;
    esac
    ;;
"api repos/sunfmin/homebrew-tap/actions/runs/"*)
    r=${2%/jobs}
    r=${r##*/}
    # The first read of each run's jobs fails, as GitHub's API at times does:
    # gh prints the error's body on stdout, --jq not applied, here with a
    # newline after it for an odd run and none for an even one.
    [ -f "$GH/read-$r" ] || {
        : >"$GH/read-$r"
        printf '{"message":"Server Error","status":"502"}'
        [ $((r % 2)) = 0 ] || echo
        echo "gh: Server Error (HTTP 502)" >&2
        exit 1
    }
    of "$r"
    case $kind in
    nojobs) echo '{"jobs": []}' ;;
    partly | mixed | busy)
        case $kind in mixed) ran='"failure"' ;; busy) ran=$(went success) ;; *) ran='"success"' ;; esac
        cat <<JOBS
{"jobs": [{"id": 80$r, "conclusion": $ran, "steps": [{"name": "Test"}], "runner_id": 7, "runner_name": "GitHub Actions 7"},
    {"id": 81$r, "conclusion": "skipped", "steps": [], "runner_id": null, "runner_name": null},
    {"id": 90$r, "conclusion": $(went cancelled), "steps": [], "runner_id": 0, "runner_name": ""}]}
JOBS
        ;;
    skipped) echo "{\"jobs\": [{\"id\": 81$r, \"conclusion\": \"skipped\", \"steps\": [], \"runner_id\": null, \"runner_name\": null}]}" ;;
    lost | stopped | approval) echo "{\"jobs\": [{\"id\": 81$r, \"conclusion\": \"skipped\", \"steps\": [], \"runner_id\": null, \"runner_name\": null},
        {\"id\": 90$r, \"conclusion\": $(went cancelled), \"steps\": [], \"runner_id\": 0, \"runner_name\": \"\"}]}" ;;
    *) echo "{\"jobs\": [{\"id\": 90$r, \"conclusion\": $(went "$conclusion"), \"steps\": [{\"name\": \"Build\"}], \"runner_id\": 7, \"runner_name\": \"GitHub Actions 7\"}]}" ;;
    esac | answer
    ;;
"api repos/sunfmin/homebrew-tap/check-runs/90"*)
    r=${2%/annotations}
    of "${r##*/90}"
    case $kind in
    lost | partly | mixed) echo '[{"annotation_level": "failure", "message": "The job was not acquired by Runner of type hosted even after multiple attempts"}]' ;;
    red) echo '[{"annotation_level": "failure", "message": "Process completed with exit code 1."}]' ;;
    *) echo '[]' ;;
    esac | answer
    ;;
"api repos/sunfmin/homebrew-tap/check-runs/8"*) echo '[]' | answer ;;
"api repos/sunfmin/homebrew-tap/contents/Formula/demo.rb")
    printf '  version "1.2.3"\n    url "https://tap/macos.tar.gz"\n    sha256 "%s"\n' \
        "$(shasum -a 256 "$GH/macos.tar.gz" | cut -d' ' -f1)"
    ;;
"repo clone") git clone --quiet "$GH/bucket.git" "$4" ;;
*)
    echo "the stand-in gh has no: $*" >&2
    exit 1
    ;;
esac
MOCK
cat >"$tmp/bin/sleep" <<'MOCK'
#!/bin/sh
echo $(($(cat "$GH/clock") + $1)) >"$GH/clock"
[ -f "$GH/term" ] && [ "$(cat "$GH/clock")" -ge "$(cat "$GH/term")" ] || exit 0
kill -TERM "$PPID"
exit 143
MOCK
cat >"$tmp/bin/date" <<'MOCK'
#!/bin/sh
cat "$GH/clock"
MOCK
# The Linux and Windows builds, as `file` says them, and their archives; the
# published macOS archive, signed.
cat >"$tmp/bin/file" <<'MOCK'
#!/bin/sh
case "$2" in
*aarch64-unknown-linux*) echo "ELF 64-bit LSB executable, ARM aarch64, statically linked" ;;
*x86_64-unknown-linux*) echo "ELF 64-bit LSB executable, x86-64, statically linked" ;;
*windows*) echo "PE32+ executable (console) x86-64" ;;
*) echo "Mach-O universal binary" ;;
esac
MOCK
# The stand-in cargo writes only what `build` builds, so the cross builds'
# binaries are there before.
for t in aarch64-unknown-linux-musl x86_64-unknown-linux-musl; do
    mkdir -p "$repo/target/$t/release"
    echo linux >"$repo/target/$t/release/demo"
done
mkdir -p "$repo/target/x86_64-pc-windows-msvc/release"
echo windows >"$repo/target/x86_64-pc-windows-msvc/release/demo.exe"
cat >"$tmp/bin/zip" <<'MOCK'
#!/bin/sh
echo zipped >"$2"
MOCK
# curl: an archive of the tap's release only once it is published, as GitHub
# serves it; any other URL, the published macOS archive.
cat >"$tmp/bin/curl" <<'MOCK'
#!/bin/sh
while [ "$1" != -o ]; do shift; done
case "$3" in
*/releases/download/demo-v1.2.3/*)
    a=$GH/assets/$(basename "$3")
    [ "$(cat "$GH/release" 2>/dev/null)" = published ] && [ -f "$a" ] || {
        echo "curl: (22) The requested URL returned error: 404" >&2
        exit 22
    }
    cp "$a" "$2"
    ;;
*) cp "$GH/macos.tar.gz" "$2" ;;
esac
MOCK
cat >"$tmp/bin/codesign" <<'MOCK'
#!/bin/sh
[ "$1" = -dv ] || exit 0
printf 'Authority=Developer ID Application: A Person (ABCDE12345)\nTeamIdentifier=ABCDE12345\n' >&2
MOCK
chmod +x "$tmp/bin"/*

# Git reads no config but this one; origin logs each push.
cat >"$tmp/home/.gitconfig" <<'CONFIG'
[user]
    name = demo
    email = demo@example.invalid
[init]
    defaultBranch = main
CONFIG
export GIT_CONFIG_GLOBAL="$tmp/home/.gitconfig" GIT_CONFIG_NOSYSTEM=1
git init --quiet --bare "$tmp/origin.git"
cat >"$tmp/origin.git/hooks/post-receive" <<'HOOK'
#!/bin/sh
while read -r old new ref; do
    case "$new" in *[!0]*) echo "pushed $ref" ;; *) echo "took away $ref" ;; esac >>"$LOG"
done
HOOK
chmod +x "$tmp/origin.git/hooks/post-receive"
git -C "$repo" init --quiet
git -C "$repo" add packaging crates Cargo.toml
git -C "$repo" commit --quiet -m demo
git -C "$repo" remote add origin "$tmp/origin.git"

# github <kind of run>...: GitHub before a cut, its runs to go as the kinds
# say, the tap's release as $RELEASE says (draft, published, or nothing: not
# there), the archive $LOST names never served.
GH=$tmp/gh
# A poll of a minute, not 15s: fewer stand-ins run.
export GH RELEASE_POLL=60
github() {
    rm -rf "$GH"
    mkdir -p "$GH/runs"
    echo 1000 >"$GH/clock"
    printf '%s\n' "$@" >"$GH/plan"
    [ -z "${RELEASE:-}" ] || echo "$RELEASE" >"$GH/release"
    [ -z "${LOST:-}" ] || echo "$LOST" >"$GH/lost"
    echo macos >"$GH/demo"
    tar -czf "$GH/macos.tar.gz" -C "$GH" demo
    git init --quiet --bare "$GH/bucket.git"
}
# cut_demo <RELEASE_WAIT_LIMIT, or nothing for the default> <kind of run>...:
# `release.sh cut v1.2.3` on that GitHub.
cut_demo() {
    wait=$1
    shift
    github "$@"
    release RELEASE_WAIT_LIMIT="$wait" cut v1.2.3
}
# exits <code> <RELEASE_WAIT_LIMIT, or nothing> <kind of run>...: cut_demo
# ends with that exit code: 75 tells factorium that the release host had no
# room, and to cut again by itself; 1, that something is wrong.
exits() {
    code=$1 got=0
    shift
    cut_demo "$@" || got=$?
    [ "$got" = "$code" ] || fail "the cut whose runs go '$*' (limit first) exited $got, not $code"
}
# logged <n> <pattern> <what>: the log holds <n> lines of <pattern>.
logged() {
    found=$(grep -c -- "$2" "$tmp/log") || true
    [ "$found" = "$1" ] || fail "$3: $found, not $1"
}
# undone: origin has no tag left, pushed once and taken away after.
undone() {
    logged 1 '^pushed refs/tags/v1.2.3$' "the tag's pushes"
    logged 1 '^took away refs/tags/v1.2.3$' "the times the tag was taken away"
}
# cancelled_first: the one run cancelled was, before the tag was taken away.
cancelled_first() {
    [ "$(grep -n "^gh run cancel " "$tmp/log" | cut -d: -f1)" -lt "$(grep -n "^took away " "$tmp/log" | cut -d: -f1)" ] ||
        fail "the tag was taken away before the run was cancelled"
}
NO_RUNNER='The job was not acquired by Runner of type hosted'

# Two runs GitHub never gave a runner, then a green one, fit in the default
# limit: one build, one tag push, and the reason said of each, though the
# first read of its jobs failed.
cut_demo '' lost lost ok || fail "the cut failed though its third run was green"
logged 3 '^gh workflow run ' "dispatches after two lost runs"
logged 2 '^cargo build ' "macOS slices built"
logged 2 '^cargo zigbuild ' "Linux builds"
logged 0 '^gh release upload ' "uploads to a release not there"
logged 1 '^gh release create ' "releases made"
logged 0 '^gh run cancel ' "cancelled runs"
undone
[ "$(grep -c "$NO_RUNNER" "$tmp/out")" = 2 ] || fail "the cut did not say why it repeated each run"
grep -q '^release: demo v1.2.3 is published' "$tmp/out" || fail "the cut did not say it published"

# So is a run whose macOS job alone was never given a runner, beside jobs that
# ran green or were skipped.
cut_demo '' partly ok || fail "the cut failed though only its macOS job had no runner, and its second run was green"
logged 2 '^gh workflow run ' "dispatches after a run whose macOS job had no runner"
undone
[ "$(grep -c "$NO_RUNNER" "$tmp/out")" = 1 ] || fail "the cut did not say why it repeated the run"

# A run with a job that ran and failed is not repeated, whatever another job
# lacked; nor is one none of whose jobs waited for a runner.
for kind in mixed skipped; do
    exits 1 '' "$kind" ok
    logged 1 '^gh workflow run ' "dispatches after a run that was $kind"
    undone
done

# A run whose step failed is red at once, with its log and its annotations.
exits 1 '' red ok
logged 1 '^gh workflow run ' "dispatches after a failed step"
logged 0 '^gh run cancel ' "cancelled runs"
undone
grep -q "the failed step's log" "$tmp/out" || fail "the cut did not print the failed log"
grep -q 'Process completed with exit code 1' "$tmp/out" || fail "the cut did not print the annotations"

# A run someone cancelled in the queue, or whose workflow did not start, had
# no runner either, and is not repeated.
for kind in stopped nojobs; do
    exits 1 '' "$kind" ok
    logged 1 '^gh workflow run ' "dispatches after a run that was $kind"
    undone
done

# So does one that ran and failed, or was cancelled, after a run that lacked a
# runner.
for kind in red mixed stopped; do
    exits 1 '' lost "$kind"
    logged 2 '^gh workflow run ' "dispatches of a lost run and one that was $kind"
    undone
done

# Runs never given a runner: the cut ends within its limit with exit 75, naming
# why, and cancels the run still queued before it takes the tag away.
exits 75 '' lost
[ "$(cat "$GH/clock")" -le 3460 ] || fail "the cut waited past its 2400s and a poll"
logged 3 '^gh workflow run ' "dispatches within the limit"
logged 1 '^gh run cancel 3 ' "cancels of the run still queued"
undone
cancelled_first
grep -q "still 'queued ' after 2400s: .*; GitHub gave no runner to run 1 2$" "$tmp/out" ||
    fail "the cut did not name the reason it gave up"

# A dispatch that fails though GitHub made its run, the first or one after a
# run never given a runner, fails the cut, which cancels that run before it
# takes the tag away.
unanswered() {
    cut_demo "" "$@" && fail "the cut passed a dispatch that failed"
    logged "$#" "^gh workflow run " "dispatches up to the one that failed"
    logged 1 "^gh run cancel " "cancelled runs after a dispatch that failed"
    logged 1 "^gh run cancel $# " "cancels of the run whose dispatch failed"
    undone
    cancelled_first
}
unanswered unanswered
unanswered lost unanswered

# The limit up on a run still going is want of a runner when a job waits for one
# and those that ran are green, or when a run before it lacked one, which took
# the time this one needed, and no job of it failed. It is none when a job
# failed, whatever another waits for or the run before lacked; nor, with no run
# lost before it, when a job has its runner and goes on; nor when the run waits
# for a person.
for case in "75 partly" "75 lost partly" "75 lost ok" "75 lost busy" \
    "1 ok" "1 busy" "1 mixed" "1 lost mixed" "1 approval" "1 lost approval"; do
    runs=${case#* }
    # shellcheck disable=SC2086 # a kind a word
    case $runs in lost*) exits "${case%% *}" 1100 $runs ;; *) exits "${case%% *}" 100 $runs ;; esac
    logged 1 '^gh run cancel ' "cancels of the run going at the limit"
    undone
    cancelled_first
done

# A lost run that ends past the limit is not repeated, and has nothing to cancel.
exits 75 905 lost
logged 1 '^gh workflow run ' "dispatches with the limit up"
logged 0 '^gh run cancel ' "cancels of a run that has ended"
undone
grep -q "ended 'completed failure'; GitHub gave no runner to run 1$" "$tmp/out" ||
    fail "the cut did not name the reason it gave up"

# A release a failed try left there as a draft takes the archives again and is
# published before the tap's run is dispatched; one there published is left
# published.
RELEASE=draft cut_demo '' ok || fail "the cut failed on a release left as a draft"
logged 1 '^gh release upload .* --clobber ' "uploads to the draft"
logged 0 '^gh release create ' "releases made over the draft"
logged 1 '^gh release edit demo-v1.2.3 -R sunfmin/homebrew-tap --draft=false$' "publishes of the draft"
[ "$(grep -n '^gh release edit ' "$tmp/log" | cut -d: -f1)" -lt "$(grep -n '^gh workflow run ' "$tmp/log" | cut -d: -f1)" ] ||
    fail "the draft was not published before the tap's run was dispatched"
RELEASE=published cut_demo '' ok || fail "the cut failed on a release already published"
logged 1 '^gh release upload .* --clobber ' "uploads to the published release"
logged 0 '^gh release edit ' "edits of a release already published"
[ "$(cat "$GH/release")" = published ] || fail "the published release did not stay published"

# An archive the tap's release does not serve fails the cut before the tap's
# run, naming its URL; nothing was pushed to undo.
LOST=demo-1.2.3-windows-x86_64.zip RELEASE=published cut_demo '' ok && fail "the cut passed with an archive not served"
logged 0 '^gh workflow run ' "dispatches with an archive not served"
logged 0 '^pushed ' "pushes with an archive not served"
grep -q 'https://github.com/sunfmin/homebrew-tap/releases/download/demo-v1.2.3/demo-1.2.3-windows-x86_64.zip cannot be downloaded' "$tmp/out" ||
    fail "the cut did not name the URL it could not download"

# The cut's two parts, as factorium.toml's [cut] runs them. prepare, its step,
# builds and puts the archives on the tap's release, and neither tags nor
# dispatches. An assignment before a function outlives its call in a POSIX sh.
unset LOST RELEASE
github lost lost ok
release DEFAULT_ONLY= prepare v1.2.3 || fail "prepare failed"
logged 2 '^cargo build ' "macOS slices prepare built"
logged 1 '^gh release create ' "releases prepare made"
logged 0 '^pushed ' "tags prepare pushed"
logged 0 '^gh workflow run ' "runs prepare dispatched"

# publish, its wait, builds nothing, and its limit counts from its own start,
# however long ago the cut's was.
echo 9000 >"$GH/clock"
release DEFAULT_ONLY= publish v1.2.3 || fail "publish failed after prepare"
logged 0 '^cargo ' "cargo runs of publish"
logged 0 '^gh release ' "changes publish made to the tap's release"
logged 3 '^gh workflow run ' "runs publish dispatched"
undone
git -C "$GH/bucket.git" show HEAD:bucket/demo.json | grep -q '"version": "1.2.3"' ||
    fail "publish did not push the Scoop manifest"

# publish hands factorium the 75 of a cut GitHub gave no runner.
github lost
release DEFAULT_ONLY= prepare v1.2.3 || fail "prepare failed"
got=0
release DEFAULT_ONLY= publish v1.2.3 || got=$?
[ "$got" = 75 ] || fail "publish with no run ever started exited $got, not 75"
undone

# publish takes only what prepare left for this version at this commit.
publish_refused() {
    release DEFAULT_ONLY= publish "$1" && fail "publish passed $2"
    grep -q "packaging/release.sh prepare $1" "$tmp/out" || fail "publish did not name prepare $2"
    logged 0 '^pushed ' "tags pushed $2"
}
publish_refused v1.2.4 "for a version not prepared"
git -C "$repo" commit --quiet --allow-empty -m later
publish_refused v1.2.3 "at a commit not prepared"

# terminated <clock, or nothing> <kind of run>...: publish, TERM sent at that
# time.
terminated() {
    at=$1
    shift
    github "$@"
    release DEFAULT_ONLY= prepare v1.2.3 || fail "prepare failed"
    [ -z "$at" ] || echo "$at" >"$GH/term"
    release DEFAULT_ONLY= publish v1.2.3 && fail "publish passed though TERM ended it"
    logged 0 '^gh run cancel ' "runs cancelled on TERM"
    logged 1 '^pushed refs/tags/v1.2.3$' "the tag's pushes before TERM"
}

# TERM with a run going leaves the tag and the run both, and says so.
terminated 1060 ok
logged 0 '^took away ' "the times TERM took away the tag of a run going"
grep -q "^release: stopped: .*v1.2.3.*/actions/runs/1" "$tmp/out" || fail "publish did not say what it left"
git -C "$tmp/origin.git" update-ref -d refs/tags/v1.2.3

# TERM with no run going, after one never given a runner or before the first
# was dispatched, takes the tag away: nothing would ever publish it.
terminated 2000 lost ok
logged 1 '^gh workflow run ' "dispatches before TERM"
undone
terminated '' unsent
undone
logged 1 "^gh run list " "looks for a run, the one before the dispatch alone, when TERM leaves 2s"
exit 0
