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

// The two bars and the two clock boxes of a `players` object, as text per colour: a bar changes when
// its name, rating, kind, captured pieces or lead do, a clock box when its text or its inversion
// does (game-screen-players, design decision 7). A missing or odd `players` gives empty text.
function signatures(players) {
    var out = { "bars": { "white": "", "black": "" }, "clocks": { "white": "", "black": "" } };
    var colours = ["white", "black"];
    for (var i = 0; i < colours.length; i++) {
        var p = players && typeof players === "object" ? players[colours[i]] : null;
        if (p && typeof p === "object") {
            out.bars[colours[i]] = [p.name, p.rating, p.kind, p.captured, p.lead].join("|");
            out.clocks[colours[i]] = p.clock + "|" + (p.clockRunning === true);
        }
    }
    return out;
}

// The bars and the clock boxes that changed, by place on the screen (`top` and `bottom` follow
// `orientation`). Flipping the board moves both bars and both clocks, so all of them are marked.
function barsChanged(prev, next) {
    if (prev.orientation !== next.orientation)
        return { "bars": { "top": true, "bottom": true }, "clocks": { "top": true, "bottom": true } };
    var bottom = next.orientation === "black" ? "black" : "white";
    var top = bottom === "white" ? "black" : "white";
    return {
        "bars": { "top": prev.players.bars[top] !== next.players.bars[top], "bottom": prev.players.bars[bottom] !== next.players.bars[bottom] },
        "clocks": { "top": prev.players.clocks[top] !== next.players.clocks[top], "bottom": prev.players.clocks[bottom] !== next.players.clocks[bottom] }
    };
}

// What a screen shows, for the dirty set: the position, the side at the bottom, the marks, the
// move list, the two status lines and the players.
function snapshot(fen, orientation, moves, status, players, notice, markSet, current, mode, arrows, bar) {
    return { "fen": fen, "orientation": orientation, "marks": markSet, "moves": JSON.stringify(moves), "status": status, "players": signatures(players), "notice": notice, "current": current === undefined ? -1 : current, "mode": mode === undefined ? "live" : mode, "arrows": arrows === undefined ? "" : arrows, "bar": bar === undefined ? "" : bar };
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
        return { "squares": allSquares(), "moveList": true, "bars": { "top": true, "bottom": true }, "clocks": { "top": true, "bottom": true }, "status": true, "notice": true, "moveRows": [], "buttons": true, "bar": true };
    var squares = prev.orientation !== next.orientation ? allSquares() : changedSquaresOf(prev, next);
    // Arrows that changed (the old ones go, the new ones come): every square in the rectangle of
    // the two squares of each, besides the squares whose piece or mark changed.
    if (prev.arrows !== next.arrows && prev.orientation === next.orientation)
        squares = unionSquares(squares, arrowSquares(prev.arrows + " " + next.arrows));
    var changed = barsChanged(prev, next);
    return {
        "squares": squares,
        "moveList": prev.moves !== next.moves,
        // The rows whose highlight moved (the old and the new one) when the list itself is the same.
        "moveRows": prev.moves !== next.moves || prev.current === next.current ? [] : [moveRow(prev.current), moveRow(next.current)].filter(function (r, i, all) { return r >= 0 && all.indexOf(r) === i; }),
        // The row of buttons changes with the mode (live, looking back, archived game).
        "buttons": prev.mode !== next.mode,
        "bar": prev.bar !== next.bar,
        "bars": changed.bars,
        "clocks": changed.clocks,
        "status": prev.status !== next.status,
        "notice": prev.notice !== next.notice
    };
}

// ---- arrows (game-analysis): the geometry, without any drawing ----

// The pixel centre of a square on a board `size` px wide with `orientation` at the bottom, or
// null for a name that is no square. The squares are `edge()` wide as in BoardView.qml.
function squareCentre(name, orientation, size) {
    if (typeof name !== "string" || !SQUARE.test(name))
        return null;
    var file = "abcdefgh".indexOf(name.charAt(0));
    var rank = Number(name.charAt(1)) - 1;
    var col = orientation === "black" ? 7 - file : file;
    var row = orientation === "black" ? rank : 7 - rank;
    var edge = function (n) { return Math.round(n * size / 8); };
    return { "x": (edge(col) + edge(col + 1)) / 2, "y": (edge(row) + edge(row + 1)) / 2 };
}

var UCI_MOVE = /^[a-h][1-8][a-h][1-8][qrbn]?$/;

// An arrow for a move in UCI from the centre of its first square to the centre of its second:
// {x1, y1, x2, y2, length, angle} (angle in degrees, clockwise from the right, as QML rotates),
// or null for anything that is not a move of two different squares.
function arrow(uci, orientation, size) {
    if (typeof uci !== "string" || !UCI_MOVE.test(uci) || uci.substring(0, 2) === uci.substring(2, 4))
        return null;
    var a = squareCentre(uci.substring(0, 2), orientation, size);
    var b = squareCentre(uci.substring(2, 4), orientation, size);
    var dx = b.x - a.x;
    var dy = b.y - a.y;
    return { "x1": a.x, "y1": a.y, "x2": b.x, "y2": b.y, "length": Math.sqrt(dx * dx + dy * dy), "angle": Math.atan2(dy, dx) * 180 / Math.PI };
}

// The names of the squares in the rectangle that holds the squares of every move in `uciList`
// (moves separated by spaces), per move, in board order a1..h8.
function arrowSquares(uciList) {
    var out = [];
    var moves = String(uciList).split(" ");
    for (var i = 0; i < moves.length; i++) {
        if (!UCI_MOVE.test(moves[i]))
            continue;
        var f1 = "abcdefgh".indexOf(moves[i].charAt(0));
        var f2 = "abcdefgh".indexOf(moves[i].charAt(2));
        var r1 = Number(moves[i].charAt(1));
        var r2 = Number(moves[i].charAt(3));
        var rect = [];
        for (var f = Math.min(f1, f2); f <= Math.max(f1, f2); f++)
            for (var r = Math.min(r1, r2); r <= Math.max(r1, r2); r++)
                rect.push("abcdefgh".charAt(f) + r);
        out = unionSquares(out, rect);
    }
    return out;
}

// Two lists of square names as one, without doubles, in board order.
function unionSquares(a, b) {
    var out = [];
    for (var file = 0; file < 8; file++) {
        for (var rank = 1; rank <= 8; rank++) {
            var name = "abcdefgh".charAt(file) + rank;
            if (a.indexOf(name) >= 0 || b.indexOf(name) >= 0)
                out.push(name);
        }
    }
    return out;
}

// ---- the Lichess game screen: the dirty set of design decision 14 ----

// What the game screen shows: the position and marks, the side at the bottom, the status and
// notice lines, the two bars, the two clock boxes (text, and whether the box is inverted), the
// info strip and the row of buttons as one text (it changes when a label or an active flag does).
function gameSnapshot(fen, orientation, markSet, status, notice, players, info, buttonsKey) {
    return { "fen": fen, "orientation": orientation, "marks": markSet, "status": status, "notice": notice, "players": signatures(players), "info": info, "buttons": buttonsKey };
}

// The areas to redraw: the squares whose piece changed (a flipped board redraws all of them), the
// status and notice lines, the bars, the clock box(es) whose text or inversion changed, the info
// strip and the row of buttons. `prev` null: the first draw, everything.
function gameDirtySet(prev, next) {
    if (prev === null)
        return { "squares": allSquares(), "status": true, "notice": true, "bars": { "top": true, "bottom": true }, "clocks": { "top": true, "bottom": true }, "infoStrip": true, "buttons": true };
    var changed = barsChanged(prev, next);
    return {
        "squares": prev.orientation !== next.orientation ? allSquares() : changedSquaresOf(prev, next),
        "status": prev.status !== next.status,
        "notice": prev.notice !== next.notice,
        "bars": changed.bars,
        "clocks": changed.clocks,
        "infoStrip": prev.info !== next.info,
        "buttons": prev.buttons !== next.buttons
    };
}
