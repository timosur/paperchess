// The move list: numbered pairs in SAN, in its own scrollable area. In the running game it is
// scrolled to the latest move; while the user looks at an earlier move (`current` is the ply
// shown, 1 for the first move) that move has an outline and the row is bold, not colour only, and
// the list scrolls only as far as it takes to keep it visible.
pragma ComponentBehavior: Bound
import QtQuick

Flickable {
    id: root

    // SAN moves in order: ["e4", "e5", "Nf3"].
    property var moves: []
    // The ply shown (1 is the first move), 0 for the start position, or -1 when none is marked.
    property int current: -1
    readonly property int rowHeight: 46

    clip: true
    contentWidth: width
    contentHeight: flow.height
    boundsBehavior: Flickable.StopAtBounds
    // No coasting after a flick: the e-ink screen would redraw the list for every frame of it.
    flickDeceleration: 1000000
    maximumFlickVelocity: 600

    function scrollToEnd(): void {
        contentY = Math.max(0, contentHeight - height);
    }

    // Move as little as possible so that the line of the current move is inside the area.
    function showCurrent(): void {
        if (current < 0) {
            scrollToEnd();
            return;
        }
        const pair = Math.max(0, Math.floor((current - 1) / 2));
        const line = Math.floor(pair / 4);
        const top = line * rowHeight;
        const bottom = top + rowHeight;
        if (top < contentY)
            contentY = top;
        else if (bottom > contentY + height)
            contentY = Math.max(0, bottom - height);
    }

    onContentHeightChanged: showCurrent()
    onCurrentChanged: showCurrent()

    Flow {
        id: flow

        width: root.width

        Repeater {
            model: Math.ceil(root.moves.length / 2)

            Item {
                id: pair

                required property int index
                readonly property bool hasCurrent: root.current === 2 * index + 1 || root.current === 2 * index + 2
                readonly property string number: (index + 1) + ". "
                readonly property string white: root.moves[2 * index]
                readonly property string black: root.moves[2 * index + 1] || ""

                width: root.width / 4
                height: root.rowHeight

                TextMetrics {
                    id: before
                    font: label.font
                    text: pair.number
                }

                TextMetrics {
                    id: afterWhite
                    font: label.font
                    text: pair.number + pair.white
                }

                TextMetrics {
                    id: whole
                    font: label.font
                    text: pair.number + pair.white + " " + pair.black
                }

                TextMetrics {
                    id: afterSpace
                    font: label.font
                    text: pair.number + pair.white + " "
                }

                Text {
                    id: label

                    objectName: "move-" + (pair.index + 1)
                    anchors.fill: parent
                    leftPadding: 16
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: 32
                    font.bold: pair.hasCurrent
                    text: pair.number + pair.white + " " + pair.black
                }

                // The outline round the current move (the white or the black half of the pair).
                Rectangle {
                    objectName: "move-outline-" + (pair.index + 1)
                    readonly property bool isWhite: root.current === 2 * pair.index + 1
                    visible: pair.hasCurrent
                    x: 16 + (isWhite ? before.advanceWidth : afterSpace.advanceWidth) - 4
                    y: 3
                    width: (isWhite ? afterWhite.advanceWidth - before.advanceWidth : whole.advanceWidth - afterSpace.advanceWidth) + 8
                    height: pair.height - 6
                    color: "transparent"
                    border.width: 3
                    border.color: "black"
                }
            }
        }
    }
}
