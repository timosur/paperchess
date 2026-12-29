#!/bin/sh
# Write the resource list of the app to stdout: the QML and JS files and the piece pictures (*.png)
# of frontend/, and nothing below it. frontend/tests/ holds a stub of AppLoad's own QML module (`net.asivery.AppLoad`);
# inside resources.rcc it would shadow the real one, so no file from a subfolder is ever listed.
# The paths are relative to the folder given as argv[1] (where the .qrc is written).
set -eu
cd "$(dirname "$0")/.."
out=${1:?usage: make-qrc.sh <folder of the qrc>}
frontend=$(cd frontend && pwd)
echo '<RCC>'
echo '    <qresource prefix="/">'
for f in "$frontend"/*.qml "$frontend"/*.js "$frontend"/*.png; do
    [ -f "$f" ] || continue
    name=$(basename "$f")
    echo "        <file alias=\"$name\">$f</file>"
done
echo '    </qresource>'
echo '</RCC>'
: "$out"
