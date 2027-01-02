// The `Games` group (menu-navigation, design decision 1): `Recent games` with its count line and
// `Export`, which is drawn inactive, not hidden, when there is no game to export, so the slot
// does not move. Laid out at 1404×1872 under the header. It shows what the backend's state message
// says and sends commands; `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: games

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    readonly property bool open: gameState !== null && gameState.screen === "games"
    readonly property bool exportAvailable: ready && gameState.exportAvailable === true

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend && ready)
            backend.sendCommand(command);
    }

    ScreenButton {
        objectName: "games-recent"
        x: 72
        y: 240
        width: 1260
        height: 200
        active: games.ready
        label: Texts.menuRecent + (games.ready && !games.gameState.recentUnreadable ? "\n" + Texts.recentCountLine(games.gameState.recentCount) : "")
        onClicked: games.send({
                "cmd": "recent"
            })
    }

    ScreenButton {
        objectName: "games-export"
        x: 72
        y: 460
        width: 1260
        height: 200
        active: games.ready && games.exportAvailable
        label: Texts.menuExport
        onClicked: games.send({
                "cmd": "exportOpen"
            })
    }
}
