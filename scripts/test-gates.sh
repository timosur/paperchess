#!/usr/bin/env bash
# Shows that the gates of `make check` catch what they should: copies the tree to a temporary
# directory, injects one fault at a time and calls the individual gate command on the copy.
# Never runs `make check` (no recursion).
set -uo pipefail
cd "$(dirname "$0")/.."
root=$PWD
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failed=0

fresh_copy() {
  rm -rf "$work/tree"
  mkdir "$work/tree"
  tar -C "$root" --exclude=./backend/target --exclude=./.git --exclude=./dist --exclude=./build -cf - . | tar -C "$work/tree" -xmf -
  # The copy builds into its own target directory, started from a copy of the warm one so that
  # the dependencies are not rebuilt. Nothing is ever written back: a shared target directory
  # would keep test binaries of this deleted copy (their CARGO_MANIFEST_DIR points here).
  if [ ! -d "$work/target" ]; then
    mkdir "$work/target"
    src=${CARGO_TARGET_DIR:-$root/backend/target}
    if [ -d "$src" ]; then cp -a "$src/." "$work/target/"; fi
  fi
  export CARGO_TARGET_DIR=$work/target
  # Cargo treats the copy as the same package and would reuse its binaries, with this tree's
  # path baked in: rebuild the package itself (keep the dependencies), in every fresh copy. The
  # files are extracted with fresh modification times (`-m`) for the same reason.
  if ! (cd "$work/tree/backend" && cargo clean -p paperchess >/dev/null 2>"$work/clean.log"); then
    echo "WARNING: cargo clean -p paperchess failed in the copy; stale test binaries are possible:"
    cat "$work/clean.log"
  fi
}

# expect_fail <name> <gate> <pattern in output>
expect_fail() {
  local name=$1 gate=$2 pattern=$3 out
  if out=$("$work/tree/scripts/gates.sh" "$gate" 2>&1); then
    echo "FAIL  $name: gate '$gate' passed but must fail"; failed=1
  elif ! grep -q -- "$pattern" <<<"$out"; then
    echo "FAIL  $name: gate '$gate' failed but did not name the fault ('$pattern')"; echo "$out" | tail -15; failed=1
  else
    echo "ok    $name: gate '$gate' failed and names it ('$pattern')"
  fi
}

# Baseline: every gate used below passes on the clean copy.
fresh_copy
for g in fmt clippy qmllint qmltest package entry armv7 aarch64 native test; do
  if ! out=$("$work/tree/scripts/gates.sh" "$g" 2>&1); then
    echo "FAIL  clean tree: gate '$g' fails"; echo "$out" | tail -20; exit 1
  fi
done
echo "ok    clean tree: all gates pass"

# (a) a clippy warning
fresh_copy
printf '\npub fn injected(v: &Vec<u8>) -> usize { v.len() }\n' >> "$work/tree/backend/src/lib.rs"
expect_fail "(a) clippy warning" clippy "ptr_arg"

# (b) a qmllint error
fresh_copy
printf 'import QtQuick\nItem { property int n: }\n' > "$work/tree/frontend/Broken.qml"
expect_fail "(b) qmllint error" qmllint "Broken.qml"

# (b2) a qmllint warning also fails ("any warning fails")
printf 'import QtQuick\nItem { property int n: undefinedName }\n' > "$work/tree/frontend/Broken.qml"
expect_fail "(b2) qmllint warning" qmllint "Broken.qml"

# (e) badly formatted Rust
fresh_copy
printf '\npub fn   ugly( ){ }\n' >> "$work/tree/backend/src/lib.rs"
expect_fail "(e) rustfmt difference" fmt "Diff in"

# (f) a failing QML test
fresh_copy
printf 'import QtQuick\nimport QtTest\nTestCase { name: "Injected"; function test_fails() { compare(1, 2) } }\n' > "$work/tree/frontend/tests/tst_injected.qml"
expect_fail "(f) failing QML test" qmltest "FAIL!"

# (g) the manifest names another app than the QML does
fresh_copy
sed -i 's/"id": "paperchess"/"id": "other"/' "$work/tree/package/manifest.json"
expect_fail "(g) manifest id" package "manifest id"

# (h) a wrapper that does not put the port back in gadget when the backend is killed
fresh_copy
perl -0pi -e 's/\ngadget\nexit/\nexit/' "$work/tree/backend/entry"
expect_fail "(h) wrapper exit path" entry "killed: the role is host"

# (c) compiles for the host, not for the tablet
fresh_copy
printf '\n#[cfg(target_arch = "arm")]\ncompile_error!("injected tablet-only failure");\n' >> "$work/tree/backend/src/lib.rs"
if ! "$work/tree/scripts/gates.sh" native >/dev/null 2>&1; then
  echo "FAIL  (c) tablet compile: the injected code must still build natively"; failed=1
fi
expect_fail "(c) tablet compile" armv7 "injected tablet-only failure"

# (c2) compiles for the host and for armv7, not for the 64-bit tablets
fresh_copy
printf '\n#[cfg(target_arch = "aarch64")]\ncompile_error!("injected aarch64-only failure");\n' >> "$work/tree/backend/src/lib.rs"
for g in native armv7; do
  if ! "$work/tree/scripts/gates.sh" "$g" >/dev/null 2>&1; then
    echo "FAIL  (c2) aarch64 compile: the injected code must still build for $g"; failed=1
  fi
done
expect_fail "(c2) aarch64 compile" aarch64 "injected aarch64-only failure"

# (d) engine hidden: the engine test says so
fresh_copy
if out=$(PAPERCHESS_NO_ENGINE=1 "$work/tree/scripts/gates.sh" test 2>&1) && grep -q 'SKIPPED: engine missing' <<<"$out" && grep -q 'test result: ok' <<<"$out"; then
  echo "ok    (d) engine missing: tests pass and print 'SKIPPED: engine missing'"
else
  echo "FAIL  (d) engine missing: no explicit skip message"; echo "$out" | tail -15; failed=1
fi

exit $failed
