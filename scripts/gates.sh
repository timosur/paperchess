#!/usr/bin/env bash
# The individual gate commands. `make check` runs them in order; `scripts/test-gates.sh` runs
# them one by one on a damaged copy of the tree. Usage: scripts/gates.sh <gate>
set -euo pipefail
cd "$(dirname "$0")/.."

QT_BIN=${QT_BIN:-/usr/lib/qt6/bin}
export PATH="$QT_BIN:$PATH"
TABLET=armv7-unknown-linux-gnueabihf
TABLET64=aarch64-unknown-linux-gnu

gate=${1:?usage: gates.sh fmt|clippy|test|qmllint|qmltest|package|entry|armv7|aarch64|native}
case "$gate" in
  fmt)     (cd backend && cargo fmt --check) ;;
  clippy)  (cd backend && cargo clippy --all-targets -- -D warnings) ;;
  test)    (cd backend && cargo test -- --nocapture) ;;
  qmllint) qmllint --max-warnings 0 -I frontend/tests/stubs frontend/*.qml frontend/tests/*.qml frontend/tests/stubs/net/asivery/AppLoad/*.qml ;;
  qmltest) QT_QPA_PLATFORM=offscreen qmltestrunner -import frontend/tests/stubs -input frontend/tests ;;
  package) scripts/package-test.sh --sources ;;
  entry)   scripts/test-entry.sh ;;
  armv7)   (cd backend && cargo build --release --target "$TABLET") ;;
  aarch64) (cd backend && cargo build --release --target "$TABLET64") ;;
  native)  (cd backend && cargo build) ;;
  *) echo "unknown gate: $gate" >&2; exit 2 ;;
esac
