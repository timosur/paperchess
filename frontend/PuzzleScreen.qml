// A puzzle on the screen (local-puzzles design decision 10), at 1404×1872: the status line, the
// board, the row `Hint` · `Try again` · `Next puzzle` · `Flip board`, and the info line with the
// counts and `Back`. It shows what the backend's state message says and sends commands; it has
// no chess rules. `backend` is Backend.qml, or a stand-in in the tests. `lichess-play`'s puzzle
// screen can reuse it: it takes the same fields.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts
import "Board.js" as Board

Rectangle {
    id: screen
    // A full-screen dialog covers the header and its Back button (menu-navigation N3).
    readonly property bool modalOpen: promotionPicker.visible
    z: modalOpen ? 2 : 0

    // The root is transparent above the header, so a full-screen dialog does not paint over it.
    Rectangle { x: 0; y: 148; width: parent.width; height: parent.height - 148; color: "white" }

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "localPuzzle"
    readonly property var puzzle: open && gameState.puzzle ? gameState.puzzle : null
    readonly property bool solved: puzzle !== null && puzzle.solved
    readonly property var hint: puzzle !== null ? puzzle.hint : null

    readonly property int headerHeight: 148
    readonly property int boardSize: 1384
    readonly property int boardX: 10
    readonly property int rowHeight: 150

    // The areas marked for redraw by the last state message: the squares whose piece or mark
    // changed (a hint marks only its squares), and whether the status line or the info line
    // changed.
    property var dirty: ({
            "squares": [],
            "status": false,
            "info": false
        })
    property var shown: null

    function snapshotNow(): var {
        const s = gameState;
        const p = s !== null && s.screen === "localPuzzle" && s.puzzle ? s.puzzle : null;
        const snap = Board.snapshot(s && s.fen ? s.fen : Board.START_FEN, s && s.orientation === "black" ? "black" : "white", [], s && s.status ? s.status : "", "", "", Board.marks(s ? s.lastMove : null, s ? s.check : null, p ? p.hint : null), -1, "live");
        snap.info = p ? p.info + "|" + p.counts.solved + "|" + p.counts.failed : "";
        return snap;
    }

    function markDirty(): void {
        const now = snapshotNow();
        const set = Board.dirtySet(shown, now);
        dirty = {
            "squares": set.squares,
            "status": set.status,
            "info": shown === null || shown.info !== now.info
        };
        shown = now;
    }

    onGameStateChanged: markDirty()
    Component.onCompleted: {
        if (shown === null)
            markDirty();
    }

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    visible: open
    width: 1404
    height: 1872
    color: "transparent"

    BoardView {
        id: board

        objectName: "puzzleBoard"
        x: screen.boardX
        y: screen.headerHeight
        width: screen.boardSize
        height: screen.boardSize
        fen: screen.gameState && screen.gameState.fen ? screen.gameState.fen : Board.START_FEN
        orientation: screen.gameState && screen.gameState.orientation === "black" ? "black" : "white"
        marks: Board.marks(screen.gameState ? screen.gameState.lastMove : null, screen.gameState ? screen.gameState.check : null, screen.hint)
        legalMoves: screen.open && screen.gameState.legalMoves ? screen.gameState.legalMoves : []
        onFenChanged: promotionPicker.visible = false
        onLegalMovesChanged: promotionPicker.visible = false
        onMoveChosen: (from, to) => screen.send({
                "cmd": "move",
                "from": from,
                "to": to
            })
        onPromotionNeeded: (from, to) => {
            promotionPicker.from = from;
            promotionPicker.to = to;
            promotionPicker.visible = true;
        }
    }

    Row {
        id: buttons

        objectName: "puzzleButtons"
        x: 0
        y: screen.headerHeight + screen.boardSize
        width: screen.width
        height: screen.rowHeight

        ScreenButton {
            objectName: "puzzle-hint"
            width: buttons.width / 4
            height: buttons.height
            active: screen.puzzle !== null && !screen.solved
            label: Texts.puzzleHint
            onClicked: screen.send({
                    "cmd": "puzzleHint"
                })
        }

        ScreenButton {
            objectName: "puzzle-retry"
            width: buttons.width / 4
            height: buttons.height
            label: Texts.puzzleTryAgain
            onClicked: screen.send({
                    "cmd": "puzzleRetry"
                })
        }

        ScreenButton {
            objectName: "puzzle-next"
            width: buttons.width / 4
            height: buttons.height
            // The main button once the puzzle is solved.
            chosen: screen.solved
            label: Texts.puzzleNext
            onClicked: screen.send({
                    "cmd": "puzzleNext"
                })
        }

        ScreenButton {
            objectName: "puzzle-flip"
            width: buttons.width / 4
            height: buttons.height
            label: Texts.puzzleFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }
    }

    // The rating, or the themes after the end, and the counts of the source.
    Text {
        objectName: "puzzleInfo"
        x: 24
        y: 1692
        width: 840
        height: 84
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        text: screen.puzzle !== null ? screen.puzzle.info : ""
    }

    Text {
        objectName: "puzzleCounts"
        x: 24
        y: 1780
        width: 840
        height: 60
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 30
        text: screen.puzzle !== null ? Texts.solvedFailed(screen.puzzle.counts.solved, screen.puzzle.counts.failed) : ""
    }

    // The export of the puzzle on the screen (its solution goes on page 2 of the PDF).
    ScreenButton {
        objectName: "puzzle-export"
        visible: screen.gameState !== null && screen.gameState.exportAvailable === true
        x: 1140
        y: 1722
        width: 240
        height: 100
        label: Texts.buttonExport
        onClicked: screen.send({
                "cmd": "exportOpen"
            })
    }

    PromotionPicker {
        id: promotionPicker

        objectName: "puzzlePromotionPicker"
        anchors.fill: parent
        colour: screen.gameState && screen.gameState.userColour === "black" ? "black" : "white"
        property string from: ""
        property string to: ""
        onChosen: piece => {
            screen.send({
                "cmd": "move",
                "from": from,
                "to": to,
                "promotion": piece
            });
            visible = false;
        }
        onCancelled: visible = false
    }
}
