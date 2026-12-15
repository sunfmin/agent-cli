#!/bin/sh
# Exercises ./verify.sh with a stand-in brew and a stand-in cargo-flux: it
# checks only with Homebrew's sunfmin/tap/flux-toolchain installed and the
# newest the tap has, the tap read fresh, and it runs the tap's cargo-flux,
# ahead of any an older install left in ~/.cargo/bin, once per Flux crate,
# only while the tree pins the Flux crates at the revision it was built from.
# It also holds the tree to what that Flux reads: no `check_overflow`, and no
# pin of cargo-flux, fixpoint or z3 left to read. Nothing is fetched or built.
set -eu
root=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fail() {
    echo "tests/verify.sh: $1" >&2
    echo "--- log" >&2
    cat "$tmp/log" >&2
    echo "--- stderr" >&2
    cat "$tmp/err" >&2
    exit 1
}
: >"$tmp/log"
: >"$tmp/err"

# The tree, as the tap's Flux reads it.
grep -n 'check_overflow' "$root/Cargo.toml" "$root"/crates/*/Cargo.toml &&
    fail "a Cargo.toml says check_overflow, which the tap's Flux rejects: it is check-overflow"
grep -qE '^\[workspace\.metadata\.checker\]|^(z3|fixpoint) = ' "$root/Cargo.toml" &&
    fail "Cargo.toml still pins fixpoint or z3"
grep -qE 'git clone|xtask|fixpoint --version|z3 --version' "$root/verify.sh" &&
    fail "verify.sh still pins or builds a tool itself"

mkdir -p "$tmp/repo/crates/one" "$tmp/repo/crates/two" "$tmp/repo/crates/plain" \
    "$tmp/home/.cargo/bin" "$tmp/bin" "$tmp/brew/bin" "$tmp/prefix/bin"
cp "$root/verify.sh" "$tmp/repo/verify.sh"
printf '[package]\nname = "one"\n\n[package.metadata.flux]\nenabled = true\n' >"$tmp/repo/crates/one/Cargo.toml"
printf '[package]\nname = "two"\n\n[package.metadata.flux]\nenabled = true\n' >"$tmp/repo/crates/two/Cargo.toml"
printf '[package]\nname = "plain"\n' >"$tmp/repo/crates/plain/Cargo.toml"
# The toolchain was built from Flux 4444…, the revision the tree pins.
built=$(printf '4%.0s' $(seq 40))
mkdir -p "$tmp/prefix/share/flux-toolchain"
printf '{\n  "nightly": "nightly-2026-11-28",\n  "flux": "%s",\n  "rust": "nightly-2026-11-23"\n}\n' "$built" >"$tmp/prefix/share/flux-toolchain/inputs.json"
pin() {
    printf '[workspace.dependencies]\nflux-core = { git = "https://github.com/flux-rs/flux.git", rev = "%s" }\nflux-rs = { git = "https://github.com/flux-rs/flux.git", rev = "%s" }\n' "$1" "$2" >"$tmp/repo/Cargo.toml"
}
pin "$built" "$built"

# The stand-in brew keeps what is installed in $BREW/installed, and the newest
# the tap has, as last read, in $BREW/newest; `update` reads the tap's newest
# from $BREW/tap, or fails when $BREW/offline exists.
cat >"$tmp/brew/bin/brew" <<'MOCK'
#!/bin/sh
echo "brew $*" >>"$LOG"
f=sunfmin/tap/flux-toolchain
case "$*" in
"update --quiet") [ ! -f "$BREW/offline" ] && cp "$BREW/tap" "$BREW/newest" ;;
"list --versions $f") [ -f "$BREW/installed" ] && echo "flux-toolchain $(cat "$BREW/installed")" ;;
"outdated --quiet $f")
    [ -f "$BREW/installed" ] && [ "$(cat "$BREW/installed")" != "$(cat "$BREW/newest")" ] && echo "$f"
    exit 0
    ;;
"--prefix $f") echo "$PREFIX" ;;
*) exit 1 ;;
esac
MOCK
# The stand-in rustup has the components $RUSTUP_HAS names, of any nightly
# but the one $RUSTUP_LACKS names.
cat >"$tmp/bin/rustup" <<'MOCK'
#!/bin/sh
case "$*" in
"component list --installed --toolchain "*)
    [ "$5" = "${RUSTUP_LACKS:-}" ] && exit 1
    for c in ${RUSTUP_HAS:-}; do echo "$c-aarch64-apple-darwin"; done
    ;;
*) echo stand-in-toolchain ;;
esac
MOCK
# Cargo runs `cargo flux` as the first cargo-flux on the PATH, as rustup's does.
printf '#!/bin/sh\n[ "$1" = flux ] && exec cargo-flux "$@"\n' >"$tmp/home/.cargo/bin/cargo"
printf '#!/bin/sh\necho "the cargo-flux of an older install ran" >&2\nexit 1\n' >"$tmp/home/.cargo/bin/cargo-flux"
# The tap's cargo-flux summarises a dependency first, then ends each run with
# Flux's summary of the crate, $SUMMARY, when it is set; with $REFUTED it fails on crate one,
# as on a refinement error, after its summary.
cat >"$tmp/prefix/bin/cargo-flux" <<'MOCK'
#!/bin/sh
echo "tap cargo-flux $*" >>"$LOG"
[ -z "${SUMMARY:-}" ] || {
    echo "summary. 60 functions processed: 2 checked; 58 trusted; 0 ignored. 9 constraints solved. Finished in 1.2ms"
    echo "$SUMMARY"
}
case "$*" in *crates/one/*) [ -n "${REFUTED:-}" ] && {
    echo "error[E0999]: refinement type error"
    echo '{"reason":"build-finished","success":false}'
    exit 1
} ;; esac
echo '{"reason":"build-finished","success":true}'
MOCK
chmod +x "$tmp/brew/bin/brew" "$tmp/bin/"* "$tmp/home/.cargo/bin/"* "$tmp/prefix/bin/"*
echo 2026.11.12 >"$tmp/brew/tap"
: >"$tmp/brew/newest"
verify() {
    : >"$tmp/log"
    env -u RUSTUP_TOOLCHAIN -u FLUXFLAGS HOME="$tmp/home" BREW="$tmp/brew" PREFIX="$tmp/prefix" LOG="$tmp/log" \
        PATH="$tmp/home/.cargo/bin:$tmp/brew/bin:$tmp/bin:/usr/bin:/bin" \
        sh "$tmp/repo/verify.sh" "$@" >"$tmp/out" 2>"$tmp/err"
}
asked() { grep -qxF -- "$1" "$tmp/log" || fail "never asked: $1"; }
said() { grep -qF -- "$1" "$tmp/err" || fail "did not say: $1"; }

verify && fail "a run without the toolchain checked something"
said "sunfmin/tap/flux-toolchain is not installed"
said "brew install sunfmin/tap/flux-toolchain"

verify --toolchain && fail "--toolchain named a nightly with no toolchain installed"
said "brew install sunfmin/tap/flux-toolchain"

echo 2026.11.12 >"$tmp/brew/installed"
# --toolchain: the nightly the installed toolchain names, the one the gate
# runs on, read without the tap; refused while rustup lacks it or a component
# the gate runs, with the line that installs it.
install="rustup toolchain install nightly-2026-11-23 --profile minimal --component rustfmt,clippy,llvm-tools-preview"
export RUSTUP_HAS="rustfmt clippy llvm-tools"
verify --toolchain || fail "--toolchain refused a nightly rustup has"
[ "$(cat "$tmp/out")" = nightly-2026-11-23 ] || fail "--toolchain printed $(cat "$tmp/out"), not nightly-2026-11-23"
grep -q "brew update" "$tmp/log" && fail "--toolchain read the tap"
export RUSTUP_LACKS=nightly-2026-11-23
verify --toolchain && fail "--toolchain passed a nightly rustup lacks"
said "$install"
unset RUSTUP_LACKS
export RUSTUP_HAS="rustfmt llvm-tools"
verify --toolchain && fail "--toolchain passed a nightly without clippy"
said "$install"
export RUSTUP_HAS="rustfmt clippy llvm-tools"
verify || fail "a run with the newest toolchain failed"
asked "brew update --quiet"
asked "tap cargo-flux flux --message-format=json-render-diagnostics --manifest-path crates/one/Cargo.toml"
asked "tap cargo-flux flux --message-format=json-render-diagnostics --manifest-path crates/two/Cargo.toml"
grep -q plain "$tmp/log" && fail "a crate that does not enable Flux was checked"
grep -qxF "verify: checking crates/one" "$tmp/out" || fail "did not say which crate it checks"

# A tree that pins a Flux crate at another revision than the toolchain was
# built from: the run names both and the fix, and checks nothing.
other=$(printf '5%.0s' $(seq 40))
pin "$built" "$other"
verify && fail "a run checked a tree that pins Flux at another revision than the toolchain's"
said "Cargo.toml pins Flux at $other, and sunfmin/tap/flux-toolchain was built from $built"
said "rev = \"$built\""
# upgrade rewrites only a manifest headed as the skeleton's: the run says
# so, naming the finding of one of the tool's own.
said "rewrites only a manifest still headed as the skeleton's; for one of the tool's own, its \`pin\` finding names the rev to write"
grep -q "tap cargo-flux" "$tmp/log" && fail "a tree pinned at another Flux was checked"
pin "$built" "$built"
# A toolchain that records no revision is compared with nothing: the run
# says so, and checks nothing.
mv "$tmp/prefix/share/flux-toolchain/inputs.json" "$tmp/inputs.json"
verify && fail "a run checked with a toolchain that names no Flux revision"
said "names no Flux revision"
verify --toolchain && fail "--toolchain named a nightly with no inputs.json"
said "names no Rust nightly"
mv "$tmp/inputs.json" "$tmp/prefix/share/flux-toolchain/inputs.json"

verify first || fail "a run of one name failed"
asked "tap cargo-flux flux check --only-check=def:first --message-format=json-render-diagnostics --manifest-path crates/one/Cargo.toml"

# --gate: every function of every Flux crate checked, none trusted or ignored.
# Each run ends with each Flux crate's own verdict, never a dependency's.
ends() {
    tail -n 2 "$tmp/err" >"$tmp/last"
    printf 'verify: crates/one: %s\nverify: crates/two: %s\n' "$1" "$2" | cmp -s - "$tmp/last" ||
        fail "did not end with the crates' verdicts: $1 / $2"
    grep -q '58 trusted' "$tmp/err" "$tmp/out" && fail "printed a dependency's summary"
    return 0
}
export SUMMARY="summary. 3 functions processed: 3 checked; 0 trusted; 0 ignored. 4 constraints solved. Finished in 9.1ms"
verify --gate || fail "a gate run with nothing exempt failed"
asked "tap cargo-flux flux --message-format=json-render-diagnostics --manifest-path crates/two/Cargo.toml"
ends "3 checked; 0 trusted; 0 ignored" "3 checked; 0 trusted; 0 ignored"
verify || fail "a run by hand with nothing exempt failed"
ends "3 checked; 0 trusted; 0 ignored" "3 checked; 0 trusted; 0 ignored"
export SUMMARY="summary. 3 functions processed: 2 checked; 1 trusted; 0 ignored. 4 constraints solved. Finished in 9.1ms"
verify --gate && fail "a gate run passed a crate that trusts a function"
said "Flux reports otherwise for: crates/one crates/two"
ends "2 checked; 1 trusted; 0 ignored" "2 checked; 1 trusted; 0 ignored"
# Code hidden from Flux behind not(flux) is refused, but a JsonSchema derive.
export SUMMARY="summary. 3 functions processed: 3 checked; 0 trusted; 0 ignored. 4 constraints solved. Finished in 9.1ms"
mkdir -p "$tmp/repo/crates/one/src"
printf '#[cfg(not(flux))]\nfn hidden() {}\n' >"$tmp/repo/crates/one/src/lib.rs"
verify --gate && fail "a gate run passed a function hidden from Flux"
said "must not hide code from Flux"
said "crates/one/src/lib.rs:1"
verify || fail "a run by hand refused a function hidden from Flux"
printf '//! A comment may say not(flux).\n#[cfg_attr(not(flux), derive(schemars::JsonSchema))]\npub struct Request;\n' >"$tmp/repo/crates/one/src/lib.rs"
verify --gate || fail "a gate run refused a JsonSchema derive outside Flux"
rm -r "$tmp/repo/crates/one/src"
# A refinement error on crate one stops the run: crate two is not checked.
export REFUTED=1 SUMMARY="summary. 3 functions processed: 3 checked; 0 trusted; 0 ignored. 4 constraints solved. Finished in 9.1ms"
verify --gate && fail "a gate run passed a refinement error"
said "refinement type error"
ends "3 checked; 0 trusted; 0 ignored" "not checked: the run stopped before it"
export SUMMARY=
verify --gate && fail "a gate run passed a refinement error without a summary"
ends "Flux printed no summary" "not checked: the run stopped before it"
unset REFUTED

# The tap moves on: the run reads it fresh and refuses the older one.
echo 2026.11.13 >"$tmp/brew/tap"
verify && fail "a run checked with an older toolchain than the tap's newest"
said "sunfmin/tap/flux-toolchain 2026.11.12 is not the newest the tap has"
said "brew upgrade sunfmin/tap/flux-toolchain"
grep -q "tap cargo-flux" "$tmp/log" && fail "the older toolchain checked something"

# A host that cannot reach the tap compares with what it last read, and says so.
echo 2026.11.13 >"$tmp/brew/installed"
touch "$tmp/brew/offline"
echo 2026.11.14 >"$tmp/brew/tap"
verify || fail "a run that could not reach the tap failed with the newest it last read"
said "brew update failed"

# Without brew, the run says where it looked; a host with one in
# /opt/homebrew cannot be without it.
if [ ! -x /opt/homebrew/bin/brew ]; then
    mv "$tmp/brew/bin/brew" "$tmp/brew/brew"
    verify && fail "a run with no brew checked something"
    said "no brew is on the PATH"
fi
echo "tests/verify.sh: ok"
