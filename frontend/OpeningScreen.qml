// One opening of the catalogue on a board (opening-library design decision 5): the header, a board
// of 1080 px that takes no moves, the line as text, `Back`, `Forward` and `Start`, the idea text
// and `Back to list`, laid out at 1404×1872. The backend owns the ply and the position; this
// draws them and sends `openingPly`. `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Board.js" as Board
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "opening" && gameState.opening !== null
    // {id, name, eco, side, san, ply, fen, mark, idea}, or null.
    readonly property var current: open ? gameState.opening : null
    readonly property int ply: current ? current.ply : 0
    readonly property int plies: current ? current.san.length : 0
    readonly property bool atStart: ply <= 0
    readonly property bool atEnd: ply >= plies
    readonly property int boardSize: 1080
    // The line as pieces of text: `1.`, `e4`, `e5`, `2.`, ...; the shown move is `current`.
    readonly property var tokens: lineTokens(current)

    function lineTokens(o: var): var {
        const out = [];
        if (!o)
            return out;
        if (o.ply === 0)
            out.push({
                "text": Texts.openingStartPosition,
                "current": false
            });
        for (let i = 0; i < o.san.length; i++) {
            if (i % 2 === 0)
                out.push({
                    "text": (i / 2 + 1) + ".",
                    "current": false
                });
            out.push({
                "text": o.san[i],
                "current": i + 1 === o.ply
            });
        }
        if (o.ply === o.san.length)
            out.push({
                "text": Texts.openingEndOfLine,
                "current": false
            });
        return out;
    }

    // The areas marked for redraw by the last state message: the squares whose piece or mark
    // changed, the line text and the three step buttons. Nothing else changes in a step.
    property var dirty: ({
            "squares": [],
            "line": false,
            "buttons": false
        })
    property var shown: null

    function snapshotNow(): var {
        const o = gameState !== null && gameState.screen === "opening" ? gameState.opening : null;
        return {
            "fen": o ? o.fen : Board.START_FEN,
            "orientation": o && o.side === "black" ? "black" : "white",
            "marks": Board.marks(o ? o.mark : null, null),
            "ply": o ? o.ply : 0,
            "id": o ? o.id : ""
        };
    }

    function markDirty(): void {
        const now = snapshotNow();
        if (shown === null || shown.id !== now.id) {
            dirty = {
                "squares": Board.allSquares(),
                "line": true,
                "buttons": true
            };
        } else {
            dirty = {
                "squares": shown.orientation !== now.orientation ? Board.allSquares() : Board.changedSquaresOf(shown, now),
                "line": shown.ply !== now.ply,
                "buttons": shown.ply !== now.ply
            };
        }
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

    function step(to: int): void {
        send({
            "cmd": "openingPly",
            "ply": to
        });
    }

    visible: open
    width: 1404
    height: 1872
    color: "white"

    Text {
        objectName: "openingName"
        x: 72
        y: 10
        width: 1260
        height: 90
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        minimumPixelSize: 30
        fontSizeMode: Text.Fit
        text: screen.current ? screen.current.name : ""
    }

    Text {
        objectName: "openingSubtitle"
        x: 72
        y: 100
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        text: screen.current ? Texts.openingSubtitle(screen.current.eco, screen.current.side) : ""
    }

    // No legal moves are given, so a tap on a square does nothing.
    BoardView {
        id: board

        objectName: "openingBoard"
        x: 162
        y: 160
        width: screen.boardSize
        height: screen.boardSize
        fen: screen.current ? screen.current.fen : Board.START_FEN
        orientation: screen.current && screen.current.side === "black" ? "black" : "white"
        marks: Board.marks(screen.current ? screen.current.mark : null, null)
    }

    Flow {
        objectName: "openingLine"
        x: 72
        y: 1250
        width: 1260
        height: 90
        spacing: 6
        clip: true

        Repeater {
            model: screen.tokens

            Rectangle {
                id: token

                required property var modelData

                objectName: "lineToken"
                width: label.implicitWidth + 8
                height: 40
                color: modelData.current ? "black" : "white"

                Text {
                    id: label

                    x: 4
                    height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    font.pixelSize: 30
                    color: token.modelData.current ? "white" : "black"
                    text: token.modelData.text
                }
            }
        }
    }

    ScreenButton {
        objectName: "opening-back"
        x: 72
        y: 1350
        width: 420
        height: 150
        active: screen.open && !screen.atStart
        label: Texts.openingStepBack
        onClicked: screen.step(screen.ply - 1)
    }

    ScreenButton {
        objectName: "opening-forward"
        x: 492
        y: 1350
        width: 420
        height: 150
        active: screen.open && !screen.atEnd
        label: Texts.openingStepForward
        onClicked: screen.step(screen.ply + 1)
    }

    ScreenButton {
        objectName: "opening-start"
        x: 912
        y: 1350
        width: 420
        height: 150
        active: screen.open && !screen.atStart
        label: Texts.openingStepStart
        onClicked: screen.step(0)
    }

    Text {
        objectName: "openingIdea"
        x: 72
        y: 1510
        width: 1260
        height: 202
        wrapMode: Text.WordWrap
        maximumLineCount: 5
        font.pixelSize: 32
        text: screen.current ? screen.current.idea : ""
    }

    ScreenButton {
        objectName: "opening-list"
        x: 24
        y: 1722
        width: 600
        height: 150
        active: screen.gameState !== null
        label: Texts.openingBackToList
        onClicked: screen.send({
                "cmd": "openings"
            })
    }
}
