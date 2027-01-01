// One side's bar above or below the board (game-screen-players, design decision 1): a drawn avatar,
// the name and the rating text, the pieces this side has captured and its material lead, and at a
// fixed place a clock box that exists only while the state has a clock text. 1404×96 px. It shows
// what `player` (one entry of the sanitised `players` of the state) says and nothing else: no
// chess rules, no touch (a tap on a bar does nothing), nothing animated.
pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: root

    // `{ name, kind, rating, captured, lead, clock, clockRunning }` from State.js, or null.
    property var player: null

    readonly property string name: player ? player.name : ""
    readonly property string rating: player ? player.rating : ""
    readonly property string captured: player ? player.captured : ""
    readonly property int lead: player ? player.lead : 0
    readonly property string clock: player ? player.clock : ""
    readonly property bool clockRunning: player ? player.clockRunning : false
    readonly property bool hasClock: clock !== ""
    // Where line 1 must end: before the clock box, or at the right margin.
    readonly property int textRight: hasClock ? 1000 : 1380

    // The picture of a captured piece: an upper-case letter is a white piece.
    function pieceFile(letter: string): string {
        return "small-" + (letter === letter.toUpperCase() ? "w" : "b") + letter.toUpperCase() + ".png";
    }

    // Where captured piece `i` stands: pieces of one kind overlap (26 px step), a new kind follows
    // with a small gap. At most 15 pieces, so the row is under 480 px wide.
    function pieceX(i: int): int {
        let x = 0;
        for (let k = 1; k <= i; k++)
            x += captured.charAt(k) === captured.charAt(k - 1) ? 26 : 42;
        return x;
    }

    width: 1404
    height: 96

    Image {
        objectName: "barAvatar"
        x: 24
        y: 12
        width: 72
        height: 72
        source: root.player && root.player.kind === "engine" ? "avatar-engine.png" : "avatar-person.png"
        fillMode: Image.Pad
    }

    // The frame of the avatar, drawn over the picture.
    Rectangle {
        x: 24
        y: 12
        width: 72
        height: 72
        radius: 36
        color: "transparent"
        border.width: 3
        border.color: "black"
    }

    // Line 1: the name and, after a gap of 16 px, the rating text.
    Text {
        id: nameText

        objectName: "barName"
        x: 112
        y: 6
        height: 44
        width: Math.min(implicitWidth, root.textRight - 112 - (root.rating !== "" ? ratingText.implicitWidth + 16 : 0))
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 36
        font.bold: true
        text: root.name
    }

    Text {
        id: ratingText

        objectName: "barRating"
        visible: root.rating !== ""
        x: nameText.x + nameText.width + 16
        y: 6
        height: 44
        width: Math.min(implicitWidth, root.textRight - x)
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 30
        text: root.rating
    }

    // Line 2: what this side has captured, queen first, and its lead.
    Item {
        id: capturedRow

        objectName: "barCaptured"
        x: 112
        y: 52
        height: 40
        width: root.pieceX(Math.max(0, root.captured.length - 1)) + 36

        Repeater {
            model: root.captured.length

            Image {
                required property int index

                x: root.pieceX(index)
                y: 2
                width: 36
                height: 36
                source: root.pieceFile(root.captured.charAt(index))
                fillMode: Image.Pad
            }
        }
    }

    Text {
        objectName: "barLead"
        visible: root.lead > 0
        x: 112 + (root.captured.length > 0 ? capturedRow.width + 16 : 0)
        y: 52
        height: 40
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 30
        font.bold: true
        text: "+" + root.lead
    }

    // The clock box: drawn only for a clock text; white on black while this side's clock runs, so
    // the turn is visible without colour.
    Rectangle {
        objectName: "barClock"
        visible: root.hasClock
        x: 1020
        y: 0
        width: 360
        height: 96
        color: root.clockRunning ? "black" : "white"
        border.width: 3
        border.color: "black"

        Text {
            objectName: "barClockText"
            anchors.fill: parent
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 56
            font.bold: true
            color: root.clockRunning ? "white" : "black"
            text: root.clock
        }
    }
}
