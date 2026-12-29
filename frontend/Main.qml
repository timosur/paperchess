import QtQuick

Rectangle {
    id: root

    signal close

    function unloading() {
    }

    color: "white"

    Text {
        anchors.centerIn: parent
        text: "Paperchess"
        font.pixelSize: 64
        color: "black"
    }
}
