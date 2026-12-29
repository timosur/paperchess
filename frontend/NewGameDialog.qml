// The choices for a new game: a colour and a strength. Nothing is started until one of each is
// chosen and `Start` is tapped.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Item {
    id: root

    // "", "white" or "black"; 0 until a level is chosen.
    property string colour: ""
    property int strength: 0

    signal accepted(string colour, int strength)
    signal cancelled

    visible: false

    function reset(): void {
        colour = "";
        strength = 0;
    }

    MouseArea {
        anchors.fill: parent
    }

    Rectangle {
        anchors.centerIn: parent
        width: 1200
        height: 700
        color: "white"
        border.width: 5
        border.color: "black"

        Row {
            id: colours

            anchors.top: parent.top
            anchors.topMargin: 50
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 40

            ScreenButton {
                objectName: "choice-white"
                width: 500
                height: 140
                label: Texts.playAsWhite
                chosen: root.colour === "white"
                onClicked: root.colour = "white"
            }

            ScreenButton {
                objectName: "choice-black"
                width: 500
                height: 140
                label: Texts.playAsBlack
                chosen: root.colour === "black"
                onClicked: root.colour = "black"
            }
        }

        Row {
            anchors.top: colours.bottom
            anchors.topMargin: 60
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10

            Repeater {
                model: Texts.levels

                ScreenButton {
                    id: level

                    required property var modelData

                    objectName: "level-" + modelData.label
                    width: 220
                    height: 140
                    label: modelData.label
                    chosen: root.strength === modelData.strength
                    onClicked: root.strength = modelData.strength
                }
            }
        }

        Row {
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottomMargin: 50
            spacing: 60

            ScreenButton {
                objectName: "newGameStart"
                width: 340
                height: 140
                label: Texts.start
                active: root.colour !== "" && root.strength !== 0
                onClicked: root.accepted(root.colour, root.strength)
            }

            ScreenButton {
                objectName: "newGameCancel"
                width: 340
                height: 140
                label: Texts.cancel
                onClicked: root.cancelled()
            }
        }
    }
}
