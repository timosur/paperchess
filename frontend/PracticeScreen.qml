// The `Practice` group (menu-navigation, design decision 1): `Puzzles` (inactive, with the reason,
// while a Lichess game is open) and `Openings`. Laid out at 1404×1872 under the header. It shows
// what the backend's state message says and sends commands; `backend` is Backend.qml, or a
// stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: practice

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    readonly property bool open: gameState !== null && gameState.screen === "practice"
    readonly property var puzzleMenu: ready ? gameState.puzzleMenu : null
    readonly property bool puzzlesAvailable: !puzzleMenu || puzzleMenu.available

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend && ready)
            backend.sendCommand(command);
    }

    ScreenButton {
        objectName: "practice-puzzles"
        x: 72
        y: 240
        width: 1260
        height: 200
        active: practice.ready && practice.puzzlesAvailable
        label: Texts.menuPuzzles + "\n" + (practice.puzzlesAvailable ? (practice.puzzleMenu && practice.puzzleMenu.progress ? practice.puzzleMenu.progress : Texts.notTriedYet) : practice.puzzleMenu.notice)
        onClicked: practice.send({
                "cmd": "puzzles"
            })
    }

    ScreenButton {
        objectName: "practice-openings"
        x: 72
        y: 460
        width: 1260
        height: 200
        active: practice.ready
        label: Texts.menuOpenings
        onClicked: practice.send({
                "cmd": "openings"
            })
    }
}
