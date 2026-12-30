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

var SQUARE = /^[a-h][1-8]$/;

// The marks of a state: { "e2": "l", "e4": "lc" } with "l" for a square of the last move and "c"
// for the king in check and "h" for a square of a hint. A last move that is not two squares, or a check on no square, marks
// nothing.
function marks(lastMove, check, hint) {
    var out = {};
    if (lastMove && typeof lastMove.from === "string" && typeof lastMove.to === "string" && SQUARE.test(lastMove.from) && SQUARE.test(lastMove.to)) {
        out[lastMove.from] = "l";
        out[lastMove.to] = "l";
    }
    if (typeof check === "string" && SQUARE.test(check))
        out[check] = (out[check] || "") + "c";
    // A hint: the square of the piece to move, and after the second step the target too.
    if (hint && typeof hint.from === "string" && SQUARE.test(hint.from))
        out[hint.from] = (out[hint.from] || "") + "h";
    if (hint && typeof hint.to === "string" && SQUARE.test(hint.to))
        out[hint.to] = (out[hint.to] || "") + "h";
    return out;
}

// What a screen shows, for the dirty set: the position, the side at the bottom, the marks, the
// move list and the three lines of the header.
function snapshot(fen, orientation, moves, status, opponent, notice, markSet, current, mode) {
    return { "fen": fen, "orientation": orientation, "marks": markSet, "moves": JSON.stringify(moves), "status": status, "opponent": opponent, "notice": notice, "current": current === undefined ? -1 : current, "mode": mode === undefined ? "live" : mode };
}

// The squares whose piece or mark differs between two snapshots, in board order.
function changedSquaresOf(prev, next) {
    var piece = changedSquares(prev.fen, next.fen);
    var out = [];
    for (var file = 0; file < 8; file++) {
        for (var rank = 1; rank <= 8; rank++) {
            var name = "abcdefgh".charAt(file) + rank;
            if (piece.indexOf(name) >= 0 || prev.marks[name] !== next.marks[name])
                out.push(name);
        }
    }
    return out;
}

// The row of the move list (a pair of moves) a ply is in, or -1 for none.
function moveRow(ply) {
    return ply > 0 ? Math.floor((ply - 1) / 2) : -1;
}

// The areas to redraw when the screen goes from snapshot `prev` to `next` (`prev` null: the
// first draw, everything). Squares are named; a flipped board redraws all of them.
function dirtySet(prev, next) {
    if (prev === null)
        return { "squares": allSquares(), "moveList": true, "opponent": true, "status": true, "notice": true, "moveRows": [], "buttons": true };
    var squares = prev.orientation !== next.orientation ? allSquares() : changedSquaresOf(prev, next);
    return {
        "squares": squares,
        "moveList": prev.moves !== next.moves,
        // The rows whose highlight moved (the old and the new one) when the list itself is the same.
        "moveRows": prev.moves !== next.moves || prev.current === next.current ? [] : [moveRow(prev.current), moveRow(next.current)].filter(function (r, i, all) { return r >= 0 && all.indexOf(r) === i; }),
        // The row of buttons changes with the mode (live, looking back, archived game).
        "buttons": prev.mode !== next.mode,
        "opponent": prev.opponent !== next.opponent,
        "status": prev.status !== next.status,
        "notice": prev.notice !== next.notice
    };
}
