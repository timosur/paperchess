// The one header of every screen (menu-navigation, design decision 2): 0, 0, 1404 × 148, a
// 3 px line at its bottom. The Back button sits at its top left (not on Home, where `back` is
// `none`); the screen's title sits in the slot at x 248 (1132 px wide), or, on the game screens
// and the seek and sign-in screens, the status and notice lines.
pragma ComponentBehavior: Bound
import QtQuick

Rectangle {
    id: root

    // `none` | `active` | `inactive`; `none` only on the home screen.
    property string back: "none"
    // The screen's title (elided to one line of 56 px), or the status line on the game screens.
    property string title: ""
    // A second line under the title (the opening's ECO line), 34 px.
    property string subtitle: ""
    // The status and notice lines, shown instead of the title on the game, seek and sign-in
    // screens: status 48 px shrinking to 34, notice 28 px italic.
    property string status: ""
    property string notice: ""

    signal backTapped

    objectName: "header"
    x: 0
    y: 0
    width: 1404
    height: 148
    color: "white"

    Rectangle {
        objectName: "headerLine"
        x: 0
        y: 145
        width: parent.width
        height: 3
        color: "black"
    }

    BackButton {
        state: root.back
        onClicked: root.backTapped()
    }

    // The title slot: x 248, 1132 px wide.
    Text {
        objectName: "headerTitle"
        x: 248
        y: 0
        width: 1132
        height: root.subtitle !== "" ? 96 : 144
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        font.pixelSize: 56
        font.bold: true
        visible: root.status === ""
        text: root.title
    }

    Text {
        objectName: "headerSubtitle"
        x: 248
        y: 96
        width: 1132
        height: 48
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        font.pixelSize: 34
        visible: root.status === "" && root.subtitle !== ""
        text: root.subtitle
    }

    // The status line of the game screens: two lines at most, shrinking to 34 px.
    Text {
        objectName: "statusLine"
        x: 248
        y: 6
        width: 1132
        height: 86
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 48
        minimumPixelSize: 34
        fontSizeMode: Text.Fit
        visible: root.status !== ""
        text: root.status
    }

    Text {
        objectName: "noticeLine"
        x: 248
        y: 96
        width: 1132
        height: 44
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        visible: root.notice !== ""
        text: root.notice
    }
}
