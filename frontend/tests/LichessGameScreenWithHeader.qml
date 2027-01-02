// A LichessGameScreen with the shared header on top, for the tests that build the Lichess game
// screen alone: the header reads the same fake backend's state.
import QtQuick
import ".."

Item {
    property var backend: null

    width: 1404
    height: 1872
    visible: gs.open

    LichessGameScreen {
        id: gs
        anchors.fill: parent
        backend: parent.backend
    }

    readonly property alias dirty: gs.dirty

    Header {
        back: parent.backend && parent.backend.state ? parent.backend.state.back : "none"
        status: parent.backend && parent.backend.state ? parent.backend.state.status : ""
        notice: parent.backend && parent.backend.state ? parent.backend.state.notice : ""
        onBackTapped: if (parent.backend)
            parent.backend.sendCommand({
                "cmd": "back"
            })
    }
}
