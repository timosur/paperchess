// The QR code, drawn from rows of `0`/`1`: dark runs as plain rectangles (no Canvas, no image, no
// animation). The runs are computed from the joined rows as a string, so a state message with the
// same code changes nothing and the code is drawn once while the status around it changes.
pragma ComponentBehavior: Bound
import QtQuick
import "Qr.js" as Qr

Rectangle {
    id: code

    // 33 strings of 33 characters, or anything else for no code.
    property var rows: []
    readonly property string key: Array.isArray(rows) && rows.length === Qr.SIZE ? rows.join("") : ""
    readonly property var runs: Qr.runs(key)
    // How many rectangles were ever made (the tests check that a code is drawn once).
    property int made: 0

    width: Qr.EDGE
    height: Qr.EDGE
    color: "white"

    Repeater {
        model: code.runs

        Rectangle {
            required property var modelData

            x: (Qr.MARGIN + modelData.x) * Qr.MODULE
            y: (Qr.MARGIN + modelData.y) * Qr.MODULE
            width: modelData.w * Qr.MODULE
            height: Qr.MODULE
            color: "black"
        }

        onItemAdded: code.made++
    }
}
