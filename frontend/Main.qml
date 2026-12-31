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

    // The backend names the screen: `menu` (also before the first state), `recent`, `offline`, `review`,
    // `marks`, `openings`, `opening`, `puzzles`, `localPuzzle`, `lichessMenu`, `signIn`, `seek`, `game` or `export`.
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

    RecentScreen {
        anchors.fill: parent
        backend: backend
    }

    // The game, and an archived game in the viewer, which draws the same board.
    GameScreen {
        anchors.fill: parent
        visible: root.screen === "offline" || root.screen === "review"
        backend: backend
    }

    // The list of the marked moves of an archived game.
    MarksScreen {
        anchors.fill: parent
        backend: backend
    }

    // The opening catalogue: the list and one opening on a board.
    OpeningsScreen {
        anchors.fill: parent
        backend: backend
    }

    OpeningScreen {
        anchors.fill: parent
        backend: backend
    }

    // The export of the game or its position, from the menu or the game-over panel.
    ExportScreen {
        anchors.fill: parent
        backend: backend
    }

    // After the game screen: tests that look a square up by name find the game's board first.
    PuzzlesScreen {
        anchors.fill: parent
        backend: backend
    }

    PuzzleScreen {
        anchors.fill: parent
        backend: backend
    }

    // A game on Lichess: its own board (162 px squares), named `gameBoard`.
    LichessGameScreen {
        anchors.fill: parent
        backend: backend
    }
}
