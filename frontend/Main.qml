// The root item AppLoad loads: it must define `signal close` and `function unloading()`.
import QtQuick

Rectangle {
    id: root

    // AppLoad connects to this to close the app.
    signal close

    // Called by AppLoad before the frontend goes away. AppLoad's close button leaves the backend
    // running, so stop it here: it puts the USB port in `gadget`, saves and exits.
    function unloading(): void {
        backend.terminate();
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
