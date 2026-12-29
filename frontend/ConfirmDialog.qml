// A question with two buttons. Taps outside the panel are swallowed (they do nothing).
import QtQuick
import "Texts.js" as Texts

Item {
    id: root

    property string question: ""
    property string yesLabel: ""

    signal accepted
    signal cancelled

    visible: false

    MouseArea {
        anchors.fill: parent
    }

    Rectangle {
        anchors.centerIn: parent
        width: 1000
        height: 520
        color: "white"
        border.width: 5
        border.color: "black"

        Text {
            objectName: "confirmQuestion"
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 40
            height: 260
            text: root.question
            wrapMode: Text.WordWrap
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 48
        }

        Row {
            anchors.bottom: parent.bottom
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottomMargin: 40
            spacing: 60

            ScreenButton {
                objectName: "confirmYes"
                width: 340
                height: 140
                label: root.yesLabel
                onClicked: root.accepted()
            }

            ScreenButton {
                objectName: "confirmCancel"
                width: 340
                height: 140
                label: Texts.cancel
                onClicked: root.cancelled()
            }
        }
    }
}
