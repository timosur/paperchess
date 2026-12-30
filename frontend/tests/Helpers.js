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
        "promotionCorrection": null,
        "lichess": null
    };
    for (var k in overrides)
        s[k] = overrides[k];
    return s;
}

// A QR matrix of 33 rows: the finder squares and a pattern, enough to be a code for the screen.
function qrRows() {
    var rows = [];
    for (var y = 0; y < 33; y++) {
        var row = "";
        for (var x = 0; x < 33; x++)
            row += ((x * 7 + y * 3) % 5 === 0 || (x < 7 && y < 7)) ? "1" : "0";
        rows.push(row);
    }
    return rows;
}

// The `lichess` object of the Lichess menu.
function menuInfo(overrides) {
    var l = {
        "account": "out",
        "name": null,
        "text": "Sign in to play on Lichess. Offline play does not need an account.",
        "status": "",
        "phase": "failed",
        "qr": [],
        "wifi": null,
        "hint": "",
        "retry": false
    };
    for (var k in overrides)
        l[k] = overrides[k];
    return l;
}

// The `lichess` object of the sign-in screen.
function signInInfo(overrides) {
    var l = menuInfo({
        "phase": "waiting",
        "status": "Waiting for you…",
        "qr": qrRows(),
        "wifi": "http://192.168.1.23:41234/s/AbCdEfGhIjKlMnOpQrStUv"
    });
    for (var k in overrides)
        l[k] = overrides[k];
    return l;
}

// The `lichess` object of the seek screen. `phase` is `choose`, `waiting` or `locked`.
function seekInfo(overrides) {
    var l = menuInfo({
        "account": "in",
        "text": "",
        "phase": "choose",
        "controls": [
            { "key": "10+0", "label": "Rapid 10 + 0" },
            { "key": "10+5", "label": "Rapid 10 + 5" },
            { "key": "15+10", "label": "Rapid 15 + 10" },
            { "key": "30+0", "label": "Classical 30 + 0" },
            { "key": "30+20", "label": "Classical 30 + 20" }
        ],
        "label": null,
        "rated": false,
        "back": true,
        "signInAgain": false
    });
    for (var k in overrides)
        l[k] = overrides[k];
    return l;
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
