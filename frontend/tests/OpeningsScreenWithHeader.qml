// An OpeningsScreen with the shared header on top, for the tests that build the list alone:
// the header reads the same fake backend's state.
import QtQuick
import ".."
import "../Texts.js" as Texts

Item {
    property var backend: null

    width: 1404
    height: 1872
    visible: os.open

    OpeningsScreen {
        id: os
        anchors.fill: parent
        backend: parent.backend
    }

    readonly property alias dirty: os.dirty

    Header {
        title: Texts.openingsTitle
        back: parent.backend && parent.backend.state ? parent.backend.state.back : "none"
        status: parent.backend && parent.backend.state ? parent.backend.state.status : ""
        notice: parent.backend && parent.backend.state ? parent.backend.state.notice : ""
        onBackTapped: if (parent.backend)
            parent.backend.sendCommand({
                "cmd": "back"
            })
    }
}
