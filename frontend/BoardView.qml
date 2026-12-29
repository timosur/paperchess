// The board: 64 squares, the pieces of a FEN, tap-to-move. It knows no chess rules: the legal
// moves (UCI strings) come from the backend, and the board only offers what is in that list.
pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: board

    property string fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    // "white" or "black": the side at the bottom.
    property string orientation: "white"
    // The moves the user may play now, in UCI ("e2e4", "e7e8q"); empty when it is not their turn.
    property var legalMoves: []
    // { from, to } of the last move, or null.
    property var lastMove: null
    // The square the user tapped first, or "".
    property string selected: ""
    readonly property real squareSize: width / 8
    readonly property var placement: parsePlacement(fen)

    // A move to play at once.
    signal moveChosen(string from, string to)
    // A pawn move to the last rank: the piece has to be chosen first.
    signal promotionNeeded(string from, string to)

    width: 1404
    height: 1404

    function parsePlacement(text: string): var {
        const map = {};
        const rows = String(text).split(" ")[0].split("/");
        for (let r = 0; r < rows.length && r < 8; r++) {
            let file = 0;
            for (let i = 0; i < rows[r].length && file < 8; i++) {
                const ch = rows[r].charAt(i);
                if (ch >= "1" && ch <= "8") {
                    file += Number(ch);
                } else if ("KQRBNPkqrbnp".indexOf(ch) >= 0) {
                    map["abcdefgh".charAt(file) + (8 - r)] = ch;
                    file++;
                } else {
                    break;
                }
            }
        }
        return map;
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
            readonly property bool wasMoved: board.lastMove !== null && (board.lastMove.from === name || board.lastMove.to === name)
            readonly property bool isTarget: board.selected !== "" && board.targetsFrom(board.selected).indexOf(name) >= 0

            objectName: "square-" + name
            x: (index % 8) * board.squareSize
            y: Math.floor(index / 8) * board.squareSize
            width: board.squareSize
            height: board.squareSize
            color: dark ? (wasMoved ? "#9a9a9a" : "#bcbcbc") : (wasMoved ? "#dcdcdc" : "white")
            border.width: board.selected === name ? 10 : 1
            border.color: "black"

            Piece {
                anchors.fill: parent
                piece: board.placement[square.name] || ""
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
