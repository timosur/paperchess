.pragma library

// Board helpers without any chess rules: reading the piece placement of a FEN, and the
// squares whose piece changed between two FENs (the dirty set of the screen).

var START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// { "e4": "P", ... } for the pieces of a FEN; anything odd is cut off, never an error.
function parsePlacement(text) {
    var map = {};
    var rows = String(text).split(" ")[0].split("/");
    for (var r = 0; r < rows.length && r < 8; r++) {
        var file = 0;
        for (var i = 0; i < rows[r].length && file < 8; i++) {
            var ch = rows[r].charAt(i);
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

// The names of the squares whose piece differs between two FENs, in board order a1..h8.
function changedSquares(oldFen, newFen) {
    var a = parsePlacement(oldFen);
    var b = parsePlacement(newFen);
    var out = [];
    for (var file = 0; file < 8; file++) {
        for (var rank = 1; rank <= 8; rank++) {
            var name = "abcdefgh".charAt(file) + rank;
            if (a[name] !== b[name])
                out.push(name);
        }
    }
    return out;
}

// All 64 square names.
function allSquares() {
    var out = [];
    for (var file = 0; file < 8; file++)
        for (var rank = 1; rank <= 8; rank++)
            out.push("abcdefgh".charAt(file) + rank);
    return out;
}

// What a screen shows, for the dirty set: the position, the side at the bottom, the move list
// and the three lines of the header.
function snapshot(fen, orientation, moves, status, opponent, notice) {
    return { "fen": fen, "orientation": orientation, "moves": JSON.stringify(moves), "status": status, "opponent": opponent, "notice": notice };
}

// The areas to redraw when the screen goes from snapshot `prev` to `next` (`prev` null: the
// first draw, everything). Squares are named; a flipped board redraws all of them.
function dirtySet(prev, next) {
    if (prev === null)
        return { "squares": allSquares(), "moveList": true, "opponent": true, "status": true, "notice": true };
    var squares = prev.orientation !== next.orientation ? allSquares() : changedSquares(prev.fen, next.fen);
    return {
        "squares": squares,
        "moveList": prev.moves !== next.moves,
        "opponent": prev.opponent !== next.opponent,
        "status": prev.status !== next.status,
        "notice": prev.notice !== next.notice
    };
}
