// A large touch button: black outline, plain fill (nothing animated, for e-ink).
import QtQuick

Rectangle {
    id: root

    property string label: ""
    // Drawn inverted (white on black): the choice that is selected in a dialog.
    property bool chosen: false
    property bool active: true

    signal clicked

    implicitWidth: 240
    implicitHeight: 150
    color: root.chosen ? "black" : (root.active ? "white" : "#e8e8e8")
    border.width: 3
    border.color: root.active ? "black" : "#909090"

    Text {
        anchors.fill: parent
        anchors.margins: 8
        text: root.label
        wrapMode: Text.WordWrap
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        // A long word in a narrow button gets smaller, never wider than the button.
        fontSizeMode: Text.Fit
        minimumPixelSize: 26
        color: root.chosen ? "white" : (root.active ? "black" : "#707070")
    }

    MouseArea {
        anchors.fill: parent
        enabled: root.active
        onClicked: root.clicked()
    }
}
