.pragma library

var START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// A state message with every field, for the tests to change what they need.
function state(overrides) {
    var s = {
        "screen": "menu",
        "fen": START_FEN,
        "orientation": "white",
        "turn": "white",
        "userColour": "white",
        "legalMoves": ["e2e4", "e2e3", "d2d4", "g1f3", "g1h3"],
        "moves": [],
        "lastMove": null,
        "status": "",
        "notice": "",
        "opponent": "",
        "strength": 1800,
        "gameOver": false,
        "check": null,
        "engine": "idle",
        "board": "disconnected",
        "boardAvailable": true,
        "boardWait": "none",
        "mismatchSquares": [],
        "gameInProgress": false,
        "keepFailed": false,
        "recentCount": 0,
        "recentUnreadable": false,
        "recent": null,
        "view": null,
        "openings": [],
        "openingsSide": "white",
        "opening": null,
        "analysis": null,
        "marks": [],
        "mark": null,
        "marksView": null,
        "promotionCorrection": null
    };
    for (var k in overrides)
        s[k] = overrides[k];
    return s;
}

// The first item below `item` with this objectName (searching the visual children), or null.
function find(item, name) {
    if (item.objectName === name)
        return item;
    var kids = item.children;
    for (var i = 0; i < kids.length; i++) {
        var found = find(kids[i], name);
        if (found)
            return found;
    }
    return null;
}

// The analysis block of a state: a finished one of a 6-ply game with one mark, to change.
function analysis(overrides) {
    var a = {
        "state": "none",
        "done": 0,
        "total": 7,
        "secondsLeft": null,
        "counts": { "inaccuracy": 0, "mistake": 0, "blunder": 0 },
        "marks": 0,
        "canStart": true,
        "evaluation": null,
        "markIndex": null,
        "markedPlies": []
    };
    for (var k in overrides)
        a[k] = overrides[k];
    return a;
}

// One marked move: the white Nf3 (ply 2, move number 2) where Nc3 was better.
function mark(overrides) {
    var m = {
        "ply": 2,
        "number": 2,
        "san": "Nf3",
        "class": "blunder",
        "symbol": "??",
        "evalBefore": "+0.4",
        "evalAfter": "−5.2",
        "bestSan": "Nc3",
        "bestUci": "b1c3",
        "playedUci": "g1f3",
        "fen": "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2"
    };
    for (var k in overrides)
        m[k] = overrides[k];
    return m;
}
