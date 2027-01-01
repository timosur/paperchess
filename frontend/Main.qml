// The root item AppLoad loads: it must define `signal close` and `function unloading()`.
import QtQuick
import "Texts.js" as Texts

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

    // The backend names the screen: `menu` (also before the first state), `play`, `setup`,
    // `practice`, `games`, `offline`, `recent`, `review`, `marks`, `openings`, `opening`,
    // `puzzles`, `localPuzzle`, `signIn`, `seek`, `game` or `export`.
    readonly property string screen: backend.state ? backend.state.screen : "menu"
    readonly property var state: backend.state

        HomeScreen {
        anchors.fill: parent
        backend: backend
    }

    PlayScreen {
        anchors.fill: parent
        backend: backend
    }

    NewGameScreen {
        anchors.fill: parent
        backend: backend
    }

    PracticeScreen {
        anchors.fill: parent
        backend: backend
    }

    GamesScreen {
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

    // The export of the game or its position, from the games group or the game-over panel.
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

    // A game on Lichess: its own board (160 px squares), named `gameBoard`.
    LichessGameScreen {
        anchors.fill: parent
        backend: backend
    }

    // The one header of every screen, above the screens (menu-navigation, design decision 2).
    Header {
        id: header
        z: 1

        back: root.state ? root.state.back : "none"
        title: {
            switch (root.screen) {
            case "menu":
                return Texts.menuTitle;
            case "play":
                return Texts.playTitle;
            case "setup":
                return Texts.setupTitle;
            case "practice":
                return Texts.practiceTitle;
            case "games":
                return Texts.gamesTitle;
            case "recent":
                return Texts.menuRecent;
            case "marks":
                return Texts.marksTitle;
            case "openings":
                return Texts.openingsTitle;
            case "opening":
                return root.state && root.state.opening ? root.state.opening.name : Texts.openingsTitle;
            case "puzzles":
                return Texts.puzzlesTitle;
            case "signIn":
                return Texts.signInTitle;
            case "export":
                return Texts.exportTitle;
            default:
                return "";
            }
        }
        subtitle: root.screen === "opening" && root.state && root.state.opening ? Texts.openingSubtitle(root.state.opening.eco, root.state.opening.side) : ""
        status: ["offline", "review", "localPuzzle", "seek", "signIn", "game"].indexOf(root.screen) >= 0 && root.state ? root.state.status : ""
        notice: ["offline", "review", "localPuzzle", "seek", "signIn", "game"].indexOf(root.screen) >= 0 && root.state ? root.state.notice : ""
        onBackTapped: backend.sendCommand({
                "cmd": "back"
            })
    }
}
