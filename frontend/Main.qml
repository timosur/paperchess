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

    // The backend names the screen; the start menu shows for anything else and before the first
    // state.
    readonly property string screen: backend.state ? backend.state.screen : "menu"
    MenuScreen {
        id: menuScreen

        anchors.fill: parent
        backend: backend
    }

    LichessMenu {
        anchors.fill: parent
        backend: backend
    }

    SignInScreen {
        anchors.fill: parent
        backend: backend
    }

    SeekScreen {
        anchors.fill: parent
        backend: backend
    }

    GameScreen {
        anchors.fill: parent
        visible: root.screen === "offline"
        backend: backend
    }
}
