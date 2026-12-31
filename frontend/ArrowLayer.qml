// The two arrows of a marked move over the board (game-analysis design decision 7): the played
// move as a thin hollow arrow and the better move as a thick solid one, each from the centre of
// its first square to the centre of its second, so the two differ by line style and not by
// colour. It draws what it is told and takes no touch. Made only of rectangles (the head is two
// bars turned about the tip; a clip on a turned item is not drawn right), nothing animates.
pragma ComponentBehavior: Bound
import QtQuick
import "Board.js" as Board

Item {
    id: layer

    // Moves in UCI; "" for none. Anything that is not a move draws nothing.
    property string played: ""
    property string better: ""
    property string orientation: "white"

    readonly property var playedArrow: Board.arrow(played, orientation, width)
    readonly property var betterArrow: Board.arrow(better, orientation, width)

    // One arrow: an item at the tail, turned to point along the arrow. The shaft and the head
    // lie along its x axis.
    component Arrow: Item {
        id: arrow

        required property var geometry
        required property bool hollow
        readonly property real shaft: hollow ? 14 : 26
        // The two bars of the head: their length and thickness, and the angle they open to.
        readonly property real arm: hollow ? 56 : 84
        readonly property real armWidth: hollow ? 6 : 24
        readonly property real spread: 38
        readonly property real line: 3

        visible: geometry !== null
        x: geometry ? geometry.x1 : 0
        y: geometry ? geometry.y1 : 0
        width: geometry ? geometry.length : 0
        height: 0
        rotation: geometry ? geometry.angle : 0
        transformOrigin: Item.TopLeft

        Rectangle {
            objectName: "shaft"
            x: 0
            y: -arrow.shaft / 2
            width: arrow.width - (arrow.hollow ? 4 : arrow.armWidth / 2)
            height: arrow.shaft
            color: arrow.hollow ? "transparent" : "black"
            border.width: arrow.hollow ? arrow.line : 0
            border.color: "black"
        }

        // The head: two bars from the tip, backwards and to both sides.
        Repeater {
            model: [-1, 1]

            Rectangle {
                required property int modelData

                x: arrow.width - arrow.arm
                y: -arrow.armWidth / 2
                width: arrow.arm
                height: arrow.armWidth
                transformOrigin: Item.Right
                rotation: modelData * arrow.spread
                color: "black"
            }
        }
    }

    Arrow {
        objectName: "arrow-played"
        geometry: layer.playedArrow
        hollow: true
    }

    // Over the other, so the solid arrow stays whole where they cross.
    Arrow {
        objectName: "arrow-better"
        geometry: layer.betterArrow
        hollow: false
    }
}
