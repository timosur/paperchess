pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H
import "../State.js" as State

// icon-set: renders the screens of the app and saves them as PNGs when
// scripts/screenshots.sh runs this file with PAPERCHESS_SHOTS=<dir> set (the script passes the
// directory as argv[0], because this Qt has no Qt.getenv); in CI, where it is not set, the test
// only renders, so the qmltest gate passes unchanged.
//   PAPERCHESS_SHOTS=/tmp/shots scripts/screenshots.sh
TestCase {
    id: testCase

    name: "Screenshots"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: mainComponent

        Main {}
    }

    function makeMain(state) {
        const main = createTemporaryObject(mainComponent, testCase);
        main.children[0].state = State.sanitize(state);
        return main;
    }

    function shotDir() {
        // scripts/screenshots.sh passes the directory as argv[0]; in CI argv[0] is qmltestrunner.
        const a0 = Qt.application.arguments[0];
        return a0.startsWith("/") && !a0.endsWith("qmltestrunner") ? a0 : "";
    }

    // Grab `item` and save it as <dir>/<name>.png; without the directory only render.
    function grab(item, name) {
        wait(50);
        let done = false;
        item.grabToImage(result => {
                if (shotDir() !== "")
                    result.saveToFile(shotDir() + "/" + name + ".png");
                done = true;
            });
        while (!done)
            wait(25);
    }

    function recentState(n) {
        const rows = [];
        for (let i = 0; i < n; i++)
            rows.push({
                    "id": "00000000000000" + (i < 10 ? "0" : "") + String(i),
                    "title": "You won — checkmate",
                    "detail": "Stockfish · 1800 · You played White · " + (i + 4) + " moves · 30 Dec"
                });
        return H.state({
                "screen": "recent",
                "recentCount": n,
                "recent": {
                    "count": n,
                    "page": 1,
                    "pages": 1,
                    "unreadable": false,
                    "rows": rows
                }
            });
    }

    function test_screenshots() {
        // Home.
        grab(makeMain(H.stateFor("home")), "home");
        // Play.
        grab(makeMain(H.stateFor("play")), "play");
        // New game (Stockfish chosen).
        grab(makeMain(H.stateFor("setup")), "new-game");
        // The game screen mid-game with a capture (exd5).
        const game = makeMain(H.state({
                "screen": "offline",
                "back": "active",
                "status": "Your move.",
                "fen": "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
                "moves": ["e4", "d5", "exd5"],
                "lastMove": {
                    "from": "e4",
                    "to": "d5"
                },
                "legalMoves": ["d5d6", "d5e4", "c2c3"],
                "players": H.players({
                    "black": {
                        "captured": "P"
                    }
                })
            }));
        grab(game, "game-mid");
        // The resign dialog open.
        const withDialog = makeMain(H.state({
                "screen": "offline",
                "back": "active",
                "gameInProgress": true,
                "moves": ["e4", "e5"]
            }));
        H.find(withDialog, "confirmResign").visible = true;
        grab(withDialog, "game-resign-dialog");
        // The viewer row (step row visible).
        grab(makeMain(H.stateFor("review")), "viewer");
        // Recent with 4 games.
        grab(makeMain(recentState(4)), "recent");
        // The Lichess game screen (fake state).
        grab(makeMain(H.gameState({})), "lichess-game");
        // The Back button alone, scaled x4 with nearest-neighbour, so the border pixels show.
        const header = makeMain(H.stateFor("play"));
        const back = H.find(header, "backButton");
        grab(back, "back");
        if (shotDir() !== "") {
            const scaled = Qt.createQmlObject(
                "import QtQuick; Image { source: 'file://' + dir + '/back.png'; width: 800; height: 484; sourceSize: Qt.size(800, 484); smooth: false; property string dir: '' }",
                testCase);
            scaled.dir = shotDir();
            wait(50);
            let done = false;
            scaled.grabToImage(r2 => {
                    r2.saveToFile(shotDir() + "/back-x4.png");
                    done = true;
                });
            while (!done)
                wait(25);
        }
        // A close-up of the game screen's button row.
        grab(H.find(game, "buttons"), "button-row");
    }
}
