#!/usr/bin/env bash
# Render the app's screens to PNGs for review (icon-set): saves <dir>/<screen>.png when
# PAPERCHESS_SHOTS names a directory, and otherwise only renders, so the qmltest gate is
# unchanged. Usage:
#   PAPERCHESS_SHOTS=/tmp/shots scripts/screenshots.sh
# The directory reaches the QML test as argv[0] (this Qt has no Qt.getenv in QML).
set -eu
cd "$(dirname "$0")/.."
: "${PAPERCHESS_SHOTS:?set PAPERCHESS_SHOTS=<dir> to save the screenshots}"
mkdir -p "$PAPERCHESS_SHOTS"
QT_BIN=${QT_BIN:-/usr/lib/qt6/bin}
export QT_QPA_PLATFORM=offscreen
exec -a "$PAPERCHESS_SHOTS" "$QT_BIN/qmltestrunner" -import frontend/tests/stubs -input frontend/tests/tst_screenshots.qml
