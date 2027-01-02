// A large touch button: black outline, plain fill (nothing animated, for e-ink).
import QtQuick

Rectangle {
    id: root

    property string label: ""
    // Drawn inverted (white on black): the choice that is selected in a dialog.
    property bool chosen: false
    property bool active: true
    // The file name of an own-drawn icon (56×56 px) shown above the label, or "" for none. A button
    // that is `chosen` (a choice in a menu or dialog) has none, and a file that cannot be loaded
    // leaves the label as it is.
    property string icon: ""
    readonly property bool hasIcon: icon !== "" && !chosen

    signal clicked

    implicitWidth: 240
    implicitHeight: 150
    color: root.chosen ? "black" : (root.active ? "white" : "#e8e8e8")
    border.width: 3
    border.color: root.active ? "black" : "#909090"

    Image {
        objectName: "buttonIcon"
        visible: root.hasIcon
        x: Math.round((root.width - width) / 2)
        y: 12
        source: root.hasIcon ? root.icon : ""
        fillMode: Image.Pad
        opacity: root.active ? 1 : 0.4
    }

    Text {
        anchors.fill: parent
        anchors.margins: 8
        anchors.topMargin: root.hasIcon ? 70 : 8
        text: root.label
        wrapMode: Text.WordWrap
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: root.hasIcon ? 28 : 34
        // A long word in a narrow button gets smaller, never wider than the button.
        fontSizeMode: Text.Fit
        minimumPixelSize: root.hasIcon ? 22 : 26
        color: root.chosen ? "white" : (root.active ? "black" : "#707070")
    }

    MouseArea {
        anchors.fill: parent
        enabled: root.active
        onClicked: root.clicked()
    }
}
