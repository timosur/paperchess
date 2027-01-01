// An OpeningScreen with the shared header on top, for the tests that build the detail alone:
// the header reads the same fake backend's state.
import QtQuick
import ".."
import "../Texts.js" as Texts

Item {
    property var backend: null

    width: 1404
    height: 1872
    visible: os.open

    OpeningScreen {
        id: os
        anchors.fill: parent
        backend: parent.backend
    }

    readonly property alias dirty: os.dirty
    readonly property alias tokens: os.tokens

    Header {
        back: parent.backend && parent.backend.state ? parent.backend.state.back : "none"
        title: parent.backend && parent.backend.state && parent.backend.state.opening ? parent.backend.state.opening.name : ""
        subtitle: parent.backend && parent.backend.state && parent.backend.state.opening ? Texts.openingSubtitle(parent.backend.state.opening.eco, parent.backend.state.opening.side) : ""
        status: parent.backend && parent.backend.state ? parent.backend.state.status : ""
        notice: parent.backend && parent.backend.state ? parent.backend.state.notice : ""
        onBackTapped: if (parent.backend)
            parent.backend.sendCommand({
                "cmd": "back"
            })
    }
}
