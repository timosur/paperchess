// The root item AppLoad loads: it must define `signal close` and `function unloading()`.
import QtQuick

Rectangle {
    id: root

    // AppLoad connects to this to close the app.
    signal close

    // Called by AppLoad before the frontend goes away. Nothing to clean up: the backend saves
    // after every move and notices the closed socket itself.
    function unloading(): void {
    }

    width: 1404
    height: 1872
    color: "white"

    Backend {
        id: backend
    }

    GameScreen {
        anchors.fill: parent
        backend: backend
    }
}
