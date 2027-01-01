// The `Play` group (menu-navigation, design decision 1): the saved game (`Continue` / `Look at
// the last game`, the slot stays empty when there is no game), `New game`, and the board choice
// `Screen` / `Chessnut Air`. Laid out at 1404×1872 under the header. It shows what the backend's
// state message says and sends commands; `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: play

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    readonly property bool open: gameState !== null && gameState.screen === "play"
    readonly property bool gameOver: ready && gameState.gameOver === true
    readonly property bool inProgress: ready && gameState.gameInProgress === true
    readonly property bool hasGame: inProgress || gameOver
    readonly property string boardState: ready && gameState.board ? gameState.board : "disconnected"
    readonly property bool boardChosen: boardState !== "disconnected"
    readonly property bool boardAvailable: ready && gameState.boardAvailable === true

    // The choices for a new game are kept here, so they survive a state while Play is open.
    property string colour: "white"
    property int strength: 1800
    property bool seeded: false

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function seed(): void {
        if (seeded || gameState === null || gameState.screen !== "play")
            return;
        seeded = true;
        colour = gameState.userColour === "black" ? "black" : "white";
        strength = gameState.strength;
    }

    onOpenChanged: {
        seeded = false;
        seed();
    }
    onGameStateChanged: seed()
    Component.onCompleted: seed()

    function send(command: var): void {
        if (backend && ready)
            backend.sendCommand(command);
    }

    Text {
        objectName: "playNotice"
        x: 72
        y: 156
        width: 1260
        height: 70
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: play.ready ? play.gameState.notice : ""
    }

    // The saved game; its place stays empty when there is none.
    ScreenButton {
        objectName: "play-continue"
        visible: play.hasGame
        x: 72
        y: 240
        width: 1260
        height: 200
        active: play.ready
        label: (play.gameOver ? Texts.menuLookAtLastGame : Texts.menuContinue) + "\n" + (play.gameOver ? play.gameState.status : Texts.continueLine(play.gameState ? play.gameState.opponent : "", play.gameState ? play.gameState.moves.length : 0))
        onClicked: play.send({
                "cmd": "continueGame"
            })
    }

    ScreenButton {
        objectName: "play-newgame"
        x: 72
        y: 460
        width: 1260
        height: 200
        active: play.ready
        label: Texts.menuNewGame + "\n" + Texts.newGameOrLichess
        onClicked: play.send({
                "cmd": "setup"
            })
    }

    Text {
        objectName: "playHeadingPlayOn"
        x: 72
        y: 710
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: Texts.menuPlayOn
    }

    ScreenButton {
        objectName: "play-screen"
        x: 72
        y: 770
        width: 620
        height: 140
        active: play.ready
        chosen: !play.boardChosen
        label: Texts.menuScreen
        onClicked: {
            if (play.boardChosen)
                play.send({
                    "cmd": "disconnectBoard"
                });
        }
    }

    // Only where the tablet can switch the USB port (the role file exists).
    ScreenButton {
        objectName: "play-board"
        visible: play.boardAvailable
        x: 712
        y: 770
        width: 620
        height: 140
        active: play.ready
        chosen: play.boardChosen
        label: Texts.menuBoard + (play.boardState === "connecting" ? "\n" + Texts.menuBoardConnecting : (play.boardState === "connected" ? "\n" + Texts.menuBoardConnected : ""))
        onClicked: {
            if (!play.boardChosen)
                play.send({
                    "cmd": "connectBoard"
                });
        }
    }
}
