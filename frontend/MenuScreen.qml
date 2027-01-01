// The first screen: the saved game, screen or Chessnut Air, and a new game (start-menu design
// decision 6), laid out at 1404×1872. Parts that are missing leave their place empty, so that
// nothing moves. It shows what the backend's state message says and sends commands; `backend` is
// Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: menu

    property var backend: null

    // The last state message, or null before the first one: then the buttons do nothing.
    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    // The menu is shown for every screen that is not another one, and before the first state:
    // a screen name nobody knows is the start menu too.
    readonly property bool open: gameState === null || [
        "offline",
        "recent",
        "review",
        "lichessMenu",
        "signIn",
        "seek",
        "marks",
        "openings",
        "opening",
        "puzzles",
        "localPuzzle",
        "game",
        "export"
    ].indexOf(gameState.screen) < 0
    readonly property bool gameOver: ready && gameState.gameOver === true
    readonly property bool inProgress: ready && gameState.gameInProgress === true
    readonly property bool hasGame: inProgress || gameOver
    readonly property string boardState: ready && gameState.board ? gameState.board : "disconnected"
    readonly property bool exportAvailable: ready && gameState.exportAvailable === true
    readonly property bool boardChosen: boardState !== "disconnected"
    readonly property bool boardAvailable: ready && gameState.boardAvailable === true

    // What the user chose for the new game: "white", "black" or "random", and a strength.
    property string colour: "white"
    property int strength: 1800
    // The choices are copied from the game once each time the menu opens, not with every state.
    property bool seeded: false

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function seed(): void {
        // From the state itself: the bindings above may not have caught up inside a change handler.
        if (seeded || gameState === null || gameState.screen !== "menu")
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

    function startGame(): void {
        send({
            "cmd": "newGame",
            "colour": colour === "random" ? (Math.random() < 0.5 ? "white" : "black") : colour,
            "strength": strength
        });
    }

    Text {
        objectName: "menuTitle"
        x: 72
        y: 60
        width: 1260
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 64
        font.bold: true
        text: Texts.menuTitle
    }

    // The saved game; its place stays empty when there is none.
    ScreenButton {
        objectName: "menu-continue"
        visible: menu.hasGame
        x: 72
        y: 190
        width: 1260
        height: 200
        active: menu.ready
        label: (menu.gameOver ? Texts.menuLookAtLastGame : Texts.menuContinue) + "\n" + (menu.gameOver ? menu.gameState.status : Texts.continueLine(menu.gameState ? menu.gameState.opponent : "", menu.gameState ? menu.gameState.moves.length : 0))
        onClicked: menu.send({
                "cmd": "continueGame"
            })
    }

    // The archived games; always there, also with none (the list then says so).
    ScreenButton {
        objectName: "menu-recent"
        x: 72
        y: 410
        width: 900
        height: 110
        active: menu.ready
        label: Texts.menuRecent + (menu.ready && !menu.gameState.recentUnreadable ? "\n" + Texts.recentCountLine(menu.gameState.recentCount) : "")
        onClicked: menu.send({
                "cmd": "recent"
            })
    }

    Text {
        objectName: "menuHeadingPlayOn"
        x: 72
        y: 570
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: Texts.menuPlayOn
    }

    ScreenButton {
        objectName: "menu-screen"
        x: 72
        y: 630
        width: 620
        height: 140
        active: menu.ready
        chosen: !menu.boardChosen
        label: Texts.menuScreen
        onClicked: {
            if (menu.boardChosen)
                menu.send({
                    "cmd": "disconnectBoard"
                });
        }
    }

    // Only where the tablet can switch the USB port (the role file exists).
    ScreenButton {
        objectName: "menu-board"
        visible: menu.boardAvailable
        x: 712
        y: 630
        width: 620
        height: 140
        active: menu.ready
        chosen: menu.boardChosen
        label: Texts.menuBoard + (menu.boardState === "connecting" ? "\n" + Texts.menuBoardConnecting : (menu.boardState === "connected" ? "\n" + Texts.menuBoardConnected : ""))
        onClicked: {
            if (!menu.boardChosen)
                menu.send({
                    "cmd": "connectBoard"
                });
        }
    }

    // The export of the game, beside the archive; its place stays empty without a game.
    ScreenButton {
        objectName: "menu-export"
        visible: menu.hasGame && menu.exportAvailable
        x: 992
        y: 410
        width: 340
        height: 110
        active: menu.ready
        label: Texts.menuExport
        onClicked: menu.send({
                "cmd": "exportOpen"
            })
    }

    // The puzzles; inactive, with the reason, while a Lichess game is open.
    readonly property var puzzleMenu: ready ? gameState.puzzleMenu : null
    readonly property bool puzzlesAvailable: !puzzleMenu || puzzleMenu.available

    // A failed save, a damaged save, the USB port, the board: what does not stop play.
    Text {
        objectName: "menuNotice"
        x: 72
        y: 780
        width: 1260
        height: 50
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: menu.ready ? menu.gameState.notice : ""
    }

    Text {
        objectName: "menuHeadingNewGame"
        x: 72
        y: 890
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: Texts.menuNewGame
    }

    Repeater {
        model: [
            {
                "name": "white",
                "label": Texts.colourWhite
            },
            {
                "name": "black",
                "label": Texts.colourBlack
            },
            {
                "name": "random",
                "label": Texts.colourRandom
            }
        ]

        ScreenButton {
            id: colourButton

            required property var modelData
            required property int index

            objectName: "choice-" + modelData.name
            x: 72 + index * 427
            y: 950
            width: 406
            height: 140
            active: menu.ready
            chosen: menu.colour === modelData.name
            label: modelData.label
            onClicked: menu.colour = modelData.name
        }
    }

    Repeater {
        model: Texts.levels

        ScreenButton {
            id: level

            required property var modelData
            required property int index

            objectName: "level-" + modelData.label
            x: 72 + index * 212
            y: 1120
            width: 200
            height: 140
            active: menu.ready
            chosen: menu.strength === modelData.strength
            label: modelData.label
            onClicked: menu.strength = modelData.strength
        }
    }

    Text {
        objectName: "strengthNote"
        x: 72
        y: 1266
        width: 1260
        height: 32
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 22
        elide: Text.ElideRight
        text: Texts.strengthNote
    }

    ScreenButton {
        objectName: "menu-start"
        x: 72
        y: 1300
        width: 1260
        height: 160
        active: menu.ready
        label: Texts.start
        onClicked: {
            if (menu.inProgress)
                confirmNewGame.visible = true;
            else
                menu.startGame();
        }
    }

    // The opening catalogue: always there, also while a game is in progress.
    ScreenButton {
        objectName: "menu-openings"
        x: 72
        y: 1476
        width: 1260
        height: 120
        active: menu.ready
        label: Texts.menuOpenings
        onClicked: menu.send({
                "cmd": "openings"
            })
    }

    ScreenButton {
        objectName: "menu-puzzles"
        x: 72
        y: 1606
        width: 1260
        height: 120
        active: menu.ready && menu.puzzlesAvailable
        label: Texts.menuPuzzles + "\n" + (menu.puzzlesAvailable ? (menu.puzzleMenu && menu.puzzleMenu.progress ? menu.puzzleMenu.progress : Texts.notTriedYet) : menu.puzzleMenu.notice)
        onClicked: menu.send({
                "cmd": "puzzles"
            })
    }

    // Opens the Lichess menu, also while a game is in progress (it stays saved as it is).
    ScreenButton {
        objectName: "menu-lichess"
        x: 72
        y: 1736
        width: 1260
        height: 120
        active: menu.ready
        label: Texts.menuPlayOnLichess
        onClicked: menu.send({
                "cmd": "lichess"
            })
    }

    ConfirmDialog {
        id: confirmNewGame

        objectName: "confirmNewGame"
        anchors.fill: parent
        question: Texts.confirmNewGame
        yesLabel: Texts.confirmNewGameYes
        onAccepted: {
            visible = false;
            menu.startGame();
        }
        onCancelled: visible = false
    }

    // The old game could not be added to Recent games: the backend waits for the answer.
    ConfirmDialog {
        objectName: "confirmKeepFailed"
        anchors.fill: parent
        visible: menu.gameState !== null && menu.gameState.keepFailed === true
        question: Texts.confirmKeepFailed
        yesLabel: Texts.confirmNewGameYes
        onAccepted: menu.send({
                "cmd": "confirmNewGame"
            })
        onCancelled: menu.send({
                "cmd": "cancelNewGame"
            })
    }
}
