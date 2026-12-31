// The board: 64 squares, the pieces of a FEN, tap-to-move. It knows no chess rules: the legal
// moves (UCI strings) come from the backend, and the board only offers what is in that list.
pragma ComponentBehavior: Bound
import QtQuick
import "Board.js" as Board

Item {
    id: board

    property string fen: Board.START_FEN
    // "white" or "black": the side at the bottom.
    property string orientation: "white"
    // The moves the user may play now, in UCI ("e2e4", "e7e8q"); empty when it is not their turn.
    property var marks: ({})
    property var legalMoves: []
    // The square the user tapped first, or "".
    property string selected: ""
    // False while the user looks at an earlier position: taps do nothing.
    property bool interactive: true
    readonly property real squareSize: width / 8
    readonly property var placement: Board.parsePlacement(fen)

    // A move to play at once.
    signal moveChosen(string from, string to)
    // A pawn move to the last rank: the piece has to be chosen first.
    signal promotionNeeded(string from, string to)

    // The side of the board: 1404 px, or 1296 px (162 px squares) on the Lichess game screen.
    property int size: 1404
    width: size
    height: size

    // The pixel where column or row `n` (0..8) starts: whole pixels, so the squares are 175 or
    // 176 px wide and the board is exactly as wide as it is told.
    function edge(n: int): int {
        return Math.round(n * width / 8);
    }

    function targetsFrom(square: string): var {
        const found = [];
        for (const m of legalMoves) {
            if (m.substring(0, 2) === square && found.indexOf(m.substring(2, 4)) < 0)
                found.push(m.substring(2, 4));
        }
        return found;
    }

    function needsPromotion(from: string, to: string): bool {
        for (const m of legalMoves) {
            if (m.length === 5 && m.substring(0, 4) === from + to)
                return true;
        }
        return false;
    }

    // A tap on a square: select a piece, or play to a target, or drop the selection.
    function tap(square: string): void {
        if (!interactive) {
            selected = "";
            return;
        }
        if (selected !== "" && square === selected) {
            selected = "";
            return;
        }
        if (selected !== "" && targetsFrom(selected).indexOf(square) >= 0) {
            const from = selected;
            selected = "";
            if (needsPromotion(from, square))
                promotionNeeded(from, square);
            else
                moveChosen(from, square);
            return;
        }
        selected = targetsFrom(square).length > 0 ? square : "";
    }

    onFenChanged: selected = ""
    // The backend sends a new array with every state (a clock tick too): what counts is what is in it.
    readonly property string legalKey: legalMoves.join(" ")
    onLegalKeyChanged: selected = ""

    Repeater {
        model: 64

        Rectangle {
            id: square

            required property int index
            readonly property int file: board.orientation === "white" ? index % 8 : 7 - index % 8
            readonly property int rank: board.orientation === "white" ? 7 - Math.floor(index / 8) : Math.floor(index / 8)
            readonly property string name: "abcdefgh".charAt(file) + (rank + 1)
            readonly property bool dark: (file + rank) % 2 === 0
            readonly property bool isTarget: board.selected !== "" && board.targetsFrom(board.selected).indexOf(name) >= 0

            objectName: "square-" + name
            x: board.edge(index % 8)
            y: board.edge(Math.floor(index / 8))
            width: board.edge(index % 8 + 1) - x
            height: board.edge(Math.floor(index / 8) + 1) - y
            color: dark ? "#bcbcbc" : "white"
            border.width: board.selected === name ? 10 : 1
            border.color: "black"

            // How often this square's piece changed (the tests count it: only moved squares change).
            property int redraws: 0

            // The last move: a thin frame inside the square. The selection frame wins over it.
            Rectangle {
                objectName: "mark-last"
                visible: (board.marks[square.name] || "").indexOf("l") >= 0 && board.selected !== square.name
                anchors.fill: parent
                color: "transparent"
                border.width: 5
                border.color: "black"
            }

            // A hint: a thick frame set in from the edge, wider than the last-move frame.
            Rectangle {
                objectName: "mark-hint"
                visible: (board.marks[square.name] || "").indexOf("h") >= 0
                anchors.fill: parent
                anchors.margins: 14
                color: "transparent"
                border.width: 12
                border.color: "black"
            }

            // A king in check: a wide ring around it, wider than the target ring.
            Rectangle {
                objectName: "mark-check"
                visible: (board.marks[square.name] || "").indexOf("c") >= 0
                anchors.centerIn: parent
                width: parent.width - 12
                height: width
                radius: width / 2
                color: "transparent"
                border.width: 8
                border.color: "black"
            }

            // Coordinates: the file letter bottom right in the bottom row, the rank number top
            // left in the left column.
            Text {
                objectName: "coord-file"
                visible: Math.floor(square.index / 8) === 7
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 8
                text: "abcdefgh".charAt(square.file)
                font.pixelSize: 24
                color: "black"
            }

            Text {
                objectName: "coord-rank"
                visible: square.index % 8 === 0
                anchors.left: parent.left
                anchors.top: parent.top
                anchors.margins: 8
                text: String(square.rank + 1)
                font.pixelSize: 24
                color: "black"
            }

            // A capture target: a black triangle in each corner of the square, under the piece, so
            // the piece stays whole. Each is a square turned by 45 degrees around the corner and
            // clipped to the square.
            Item {
                objectName: "mark-capture"
                visible: square.isTarget && !!board.placement[square.name]
                anchors.fill: parent
                clip: true

                Repeater {
                    model: 4

                    Rectangle {
                        id: corner

                        required property int index
                        width: 22 * Math.SQRT2
                        height: width
                        x: (index % 2 === 0 ? 0 : parent.width) - width / 2
                        y: (index < 2 ? 0 : parent.height) - height / 2
                        rotation: 45
                        color: "black"
                    }
                }
            }

            Piece {
                anchors.fill: parent
                piece: board.placement[square.name] || ""
                onPieceChanged: square.redraws++
            }

            // A target on an empty square (also en passant): a dot, over the empty square.
            Rectangle {
                objectName: "mark-target"
                visible: square.isTarget && !board.placement[square.name]
                anchors.centerIn: parent
                width: 44
                height: 44
                radius: 22
                color: "black"
            }

            MouseArea {
                anchors.fill: parent
                onClicked: board.tap(square.name)
            }
        }
    }
}
