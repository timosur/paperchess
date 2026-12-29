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
    property var legalMoves: []
    // The square the user tapped first, or "".
    property string selected: ""
    readonly property real squareSize: width / 8
    readonly property var placement: Board.parsePlacement(fen)

    // A move to play at once.
    signal moveChosen(string from, string to)
    // A pawn move to the last rank: the piece has to be chosen first.
    signal promotionNeeded(string from, string to)

    width: 1404
    height: 1404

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
    onLegalMovesChanged: selected = ""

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

            Piece {
                anchors.fill: parent
                piece: board.placement[square.name] || ""
                onPieceChanged: square.redraws++
            }

            // A target: a dot on an empty square, a ring on a capture.
            Rectangle {
                visible: square.isTarget
                anchors.centerIn: parent
                width: 44
                height: 44
                radius: 22
                color: board.placement[square.name] ? "transparent" : "black"
                border.width: board.placement[square.name] ? 8 : 0
                border.color: "black"
            }

            MouseArea {
                anchors.fill: parent
                onClicked: board.tap(square.name)
            }
        }
    }
}
