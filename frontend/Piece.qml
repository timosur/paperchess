// One chess piece, drawn as a Unicode chess glyph. This is the only place that knows how a piece
// looks, so artwork can replace the glyphs later by changing this file alone.
import QtQuick
import "Texts.js" as Texts

Text {
    id: root

    // The piece as a FEN letter: "K" white king, "p" black pawn, "" for nothing.
    property string piece: ""

    text: Texts.glyphs[piece] || ""
    color: "black"
    font.pixelSize: 135
    horizontalAlignment: Text.AlignHCenter
    verticalAlignment: Text.AlignVCenter
}
