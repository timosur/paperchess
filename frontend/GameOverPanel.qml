// The panel on the board when a game ends: the result and what comes next (start-menu design
// decision 9). It lies on the board only, so the header with the notice stays visible.
import QtQuick
import "Texts.js" as Texts

Item {
    id: root

    property string result: ""

    signal rematch
    signal lookAtBoard
    signal menu
    signal exportGame

    // The export is offered (not while a Lichess game is open).
    property bool exportAvailable: true

    visible: false

    // Taps beside the buttons do nothing.
    MouseArea {
        anchors.fill: parent
    }

    Rectangle {
        anchors.centerIn: parent
        width: 1000
        height: 620
        color: "white"
        border.width: 5
        border.color: "black"

        Text {
            objectName: "gameOverResult"
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 40
            height: 300
            text: root.result
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 48
        }

        Row {
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottomMargin: 40
            spacing: 20

            ScreenButton {
                objectName: "gameOverRematch"
                width: 220
                height: 140
                label: Texts.gameOverRematch
                onClicked: root.rematch()
            }

            ScreenButton {
                objectName: "gameOverLook"
                width: 220
                height: 140
                label: Texts.gameOverLook
                onClicked: root.lookAtBoard()
            }

            ScreenButton {
                objectName: "gameOverExport"
                visible: root.exportAvailable
                width: 220
                height: 140
                label: Texts.gameOverExport
                onClicked: root.exportGame()
            }

            ScreenButton {
                objectName: "gameOverMenu"
                width: 220
                height: 140
                label: Texts.buttonMenu
                onClicked: root.menu()
            }
        }
    }
}
