// The four promotion choices as large touch targets. A tap outside them cancels.
pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: root

    // "white" or "black": whose pieces are shown.
    property string colour: "white"

    signal chosen(string piece)
    signal cancelled

    visible: false

    // Everything outside the choices: a tap cancels.
    MouseArea {
        objectName: "promotionOutside"
        anchors.fill: parent
        onClicked: root.cancelled()
    }

    Rectangle {
        anchors.centerIn: parent
        width: 4 * 200 + 40
        height: 240
        color: "white"
        border.width: 4
        border.color: "black"

        Row {
            anchors.centerIn: parent
            spacing: 0

            Repeater {
                model: ["q", "r", "b", "n"]

                Rectangle {
                    id: choice

                    required property string modelData

                    objectName: "promotion-" + modelData
                    width: 200
                    height: 200
                    color: "white"
                    border.width: 2
                    border.color: "black"

                    Piece {
                        anchors.fill: parent
                        piece: root.colour === "white" ? choice.modelData.toUpperCase() : choice.modelData
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.chosen(choice.modelData)
                    }
                }
            }
        }
    }
}
