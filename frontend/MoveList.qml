// The move list: numbered pairs in SAN, in its own scrollable area, scrolled to the latest move.
pragma ComponentBehavior: Bound
import QtQuick

Flickable {
    id: root

    // SAN moves in order: ["e4", "e5", "Nf3"].
    property var moves: []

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

    onContentHeightChanged: scrollToEnd()

    Flow {
        id: flow

        width: root.width

        Repeater {
            model: Math.ceil(root.moves.length / 2)

            Text {
                required property int index

                objectName: "move-" + (index + 1)
                width: root.width / 4
                height: 46
                leftPadding: 16
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: 32
                text: (index + 1) + ". " + root.moves[2 * index] + " " + (root.moves[2 * index + 1] || "")
            }
        }
    }
}
