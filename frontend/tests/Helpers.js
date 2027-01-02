.pragma library

var START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// A state message with every field, for the tests to change what they need.
function state(overrides) {
    var s = {
        "screen": "menu",
        "setupLichess": false,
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
        "puzzleMenu": { "available": true, "notice": "", "progress": "Not tried yet" },
        "puzzles": null,
        "puzzle": null,
        "view": null,
        "openings": [],
        "openingsSide": "white",
        "opening": null,
        "analysis": null,
        "marks": [],
        "mark": null,
        "marksView": null,
        "promotionCorrection": null,
        "players": players({}),
        "lichess": null,
        "export": null,
        "exportAvailable": false
    };
    for (var k in overrides)
        s[k] = overrides[k];
    // The Back button is active on every screen but Home unless the test says otherwise.
    if (!("back" in overrides))
        s.back = s.screen === "menu" ? "none" : "active";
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

// The state of the `Puzzles` screen, with overrides for its `puzzles` part.
function puzzlesState(overrides, puzzles) {
    var p = {
        "source": "bundled",
        "difficulty": "easy",
        "theme": "any",
        "matching": 312,
        "solved": 41,
        "failed": 7,
        "countLine": "312 puzzles · 41 solved · 7 failed",
        "canStart": true,
        "bundledAvailable": true,
        "notice": ""
    };
    for (var k in puzzles)
        p[k] = puzzles[k];
    var o = { "screen": "puzzles", "puzzles": p };
    for (var j in overrides)
        o[j] = overrides[j];
    return state(o);
}

// A valid state for every screen of the inventory, so a test renders the screen itself and not
// the fallback Home (menu-navigation N5).
function stateFor(screen) {
    var base = { "screen": screen };
    switch (screen) {
    case "recent":
        base.recent = {
            "count": 1,
            "page": 1,
            "pages": 1,
            "unreadable": false,
            "rows": [{ "id": "0000000000000001", "title": "You won — checkmate", "detail": "Stockfish · 1800 · 4 moves" }]
        };
        break;
    case "review":
        base.view = { "kind": "archive", "ply": 0, "plies": 2, "mode": "viewer" };
        break;
    case "marks":
        base.view = { "kind": "archive", "ply": 0, "plies": 2, "mode": "viewer" };
        base.marksView = {
            "page": 1,
            "pages": 1,
            "count": 1,
            "rows": [{ "index": 0, "title": "2. Nf3", "detail": "??" }],
            "empty": ""
        };
        break;
    case "export":
        base.export = { "subject": "game", "line": "This game", "kind": "", "ok": false, "path": "", "text": "", "hint": "" };
        break;
    case "opening":
        base.opening = { "id": "italian-game", "name": "Italian Game", "eco": "C50", "side": "white", "san": ["e4", "e5"], "ply": 0, "fen": START_FEN };
        break;
    case "puzzles":
        return puzzlesState({});
    case "localPuzzle":
        return puzzleState({});
    }
    return state(base);
}

// The state of a puzzle on the screen: Black to find the move after White's Nf3.
function puzzleState(overrides, puzzle) {
    var p = {
        "source": "bundled",
        "id": "abc12",
        "rating": 600,
        "solved": false,
        "themes": [],
        "info": "Puzzle rating 600",
        "hint": null,
        "counts": { "solved": 41, "failed": 7 }
    };
    for (var k in puzzle)
        p[k] = puzzle[k];
    var o = {
        "screen": "localPuzzle",
        "orientation": "black",
        "turn": "black",
        "userColour": "black",
        "fen": "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
        "legalMoves": ["b8c6", "g8f6", "d7d6", "a7a6"],
        "lastMove": { "from": "g1", "to": "f3" },
        "status": "White played Nf3. Find the best move for Black.",
        "puzzle": p
    };
    for (var j in overrides)
        o[j] = overrides[j];
    return state(o);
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

// The `lichess` object of the game screen, as State.js hands it over: both bars, the two clock
// boxes, the info strip and the flags of the buttons. A running game of White (10 + 5), the
// opponent to move after two plies unless a test says otherwise.
function gameInfo(overrides) {
    var l = {
        "opponent": "Bob (1832)",
        "own": "You (1710)",
        "clocks": { "opponent": "9 min", "own": "10 min" },
        "running": "own",
        "info": "Rapid 10 + 5 · casual · 2. Nf3",
        "canAbort": false,
        "canResign": true,
        "canOfferDraw": true,
        "drawOffered": false,
        "opponentOffersDraw": false,
        "opponentGone": false,
        "signInAgain": false,
        "canDone": false
    };
    for (var k in overrides)
        l[k] = overrides[k];
    return l;
}

// A state message of the game screen.
function gameState(info, overrides) {
    var l = gameInfo(info);
    var s = {
        "screen": "game",
        "status": "Your move.",
        "lichess": l,
        "players": gamePlayers(l, overrides && overrides.userColour ? overrides.userColour : "white")
    };
    for (var k in overrides)
        s[k] = overrides[k];
    return state(s);
}

// The `players` of a game against Stockfish with the user as White, as the backend sends them.
// `overrides` is `{ white: {...}, black: {...} }`, merged field by field.
function players(overrides) {
    var p = {
        "white": { "name": "You", "kind": "person", "rating": "", "captured": "", "lead": 0, "clock": "", "clockRunning": false },
        "black": { "name": "Stockfish", "kind": "engine", "rating": "1800", "captured": "", "lead": 0, "clock": "", "clockRunning": false }
    };
    for (var side in overrides)
        for (var k in overrides[side])
            p[side][k] = overrides[side][k];
    return p;
}

// The `players` the backend sends for a Lichess game whose `lichess` object is `l`: the user as
// `userColour`, the names and ratings split from the lines (`Bob (1832)`), the clock texts and the
// running side.
function gamePlayers(l, userColour) {
    function side(line, clock, running, fallback) {
        var m = /^(.*?)(?: \((\d+)\))?$/.exec(line);
        return { "name": m[1] ? m[1] : fallback, "kind": "person", "rating": m[2] ? m[2] : "", "captured": "", "lead": 0, "clock": clock, "clockRunning": running };
    }
    var own = side(l.own, l.clocks.own, l.running === "own", "You");
    var opponent = side(l.opponent, l.clocks.opponent, l.running === "opponent", "Opponent");
    return userColour === "white" ? { "white": own, "black": opponent } : { "white": opponent, "black": own };
}
