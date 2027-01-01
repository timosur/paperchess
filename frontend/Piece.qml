// One chess piece, drawn from its picture (piece-wK.png and so on, 140×140 px, see "The pieces" in
// docs/packaging.md). This is the only place that knows how a piece looks.
import QtQuick

Image {
    id: root

    // The piece as a FEN letter: "K" white king, "p" black pawn, "" for nothing.
    property string piece: ""

    // The colour is part of the file name: K.png and k.png are the same file on a Mac.
    source: /^[KQRBNPkqrbnp]$/.test(piece) ? "piece-" + (piece === piece.toUpperCase() ? "w" : "b") + piece.toUpperCase() + ".png" : ""
    // Centred at its stored size: scaling would blur the outlines.
    fillMode: Image.Pad
}
