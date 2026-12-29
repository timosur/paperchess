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
  tar -C "$root" --exclude=./backend/target --exclude=./.git --exclude=./dist -cf - . | tar -C "$work/tree" -xf -
  # Share the build cache so the copies do not rebuild every dependency.
  export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/backend/target}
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
for g in fmt clippy qmllint qmltest armv7 native test; do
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

# (c) compiles for the host, not for the tablet
fresh_copy
printf '\n#[cfg(target_arch = "arm")]\ncompile_error!("injected tablet-only failure");\n' >> "$work/tree/backend/src/lib.rs"
if ! "$work/tree/scripts/gates.sh" native >/dev/null 2>&1; then
  echo "FAIL  (c) tablet compile: the injected code must still build natively"; failed=1
fi
expect_fail "(c) tablet compile" armv7 "injected tablet-only failure"

# (d) engine hidden: the engine test says so
fresh_copy
if out=$(PAPERCHESS_NO_ENGINE=1 "$work/tree/scripts/gates.sh" test 2>&1) && grep -q 'SKIPPED: engine missing' <<<"$out" && grep -q 'test result: ok' <<<"$out"; then
  echo "ok    (d) engine missing: tests pass and print 'SKIPPED: engine missing'"
else
  echo "FAIL  (d) engine missing: no explicit skip message"; echo "$out" | tail -15; failed=1
fi

exit $failed
