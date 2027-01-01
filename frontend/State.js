.pragma library

// The state message comes from another process: its content is untrusted. `sanitize` returns a
// state that has every field, with the right type, only known enum values, only well-formed
// squares and moves, and bounded lengths. Anything else is replaced by a safe default, so the
// screen can use the result without checks.

var START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
var MAX_LEGAL_MOVES = 400;
var MAX_PLIES = 1100;
var MAX_TEXT = 300;
// A strength is a whole Elo number from 1320 to 3190, or 20 for `Max`; anything else shows 1800.
// The menu has buttons for 1320, 1500, 1800, 2100, 2500 and 20, but the backend may hold another
// valid Elo (a hand-edited save), which must survive a rematch.
var MAX_STRENGTH_MARKER = 20;
var DEFAULT_STRENGTH = 1800;

function strength(v) {
    var ok = typeof v === "number" && Number.isInteger(v) && (v === MAX_STRENGTH_MARKER || (v >= 1320 && v <= 3190));
    return ok ? v : DEFAULT_STRENGTH;
}

var SQUARE = /^[a-h][1-8]$/;
var UCI = /^[a-h][1-8][a-h][1-8][qrbn]?$/;
var SAN = /^[A-Za-z0-9+#=\-?!]{1,14}$/;
var FEN = /^[1-8KQRBNPkqrbnp\/]{15,71} [wb] [KQkq\-A-Ha-h]{1,4} (-|[a-h][36]) [0-9]{1,4} [0-9]{1,5}$/;

function isObject(v) {
    return v !== null && typeof v === "object" && !Array.isArray(v);
}

function oneOf(v, allowed, fallback) {
    return typeof v === "string" && allowed.indexOf(v) >= 0 ? v : fallback;
}

function text(v) {
    return typeof v === "string" ? v.substring(0, MAX_TEXT) : "";
}

function list(v, max, pattern, replacement) {
    var out = [];
    if (!Array.isArray(v))
        return out;
    for (var i = 0; i < v.length && out.length < max; i++) {
        if (typeof v[i] === "string" && pattern.test(v[i]))
            out.push(v[i]);
        else if (replacement !== null)
            out.push(replacement);
    }
    return out;
}

function squarePair(v) {
    if (!isObject(v) || typeof v.from !== "string" || typeof v.to !== "string")
        return null;
    if (!SQUARE.test(v.from) || !SQUARE.test(v.to))
        return null;
    return { "from": v.from, "to": v.to };
}

function correction(v) {
    if (!isObject(v) || typeof v.square !== "string" || !SQUARE.test(v.square))
        return null;
    if (typeof v.piece !== "string" || "qrbn".indexOf(v.piece) < 0 || v.piece.length !== 1)
        return null;
    return { "square": v.square, "piece": v.piece };
}

var GAME_ID = /^[0-9a-f]{16}$/;
var MAX_ROWS = 8;
var MAX_COUNT = 1000000;

function count(v, min, max, fallback) {
    return typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : fallback;
}

// The list of archived games: null when it is not one. A row without a good id is dropped.
function recent(v) {
    if (!isObject(v) || !Array.isArray(v.rows))
        return null;
    var rows = [];
    for (var i = 0; i < v.rows.length && rows.length < MAX_ROWS; i++) {
        var r = v.rows[i];
        if (isObject(r) && typeof r.id === "string" && GAME_ID.test(r.id))
            rows.push({ "id": r.id, "title": text(r.title), "detail": text(r.detail) });
    }
    var pages = count(v.pages, 1, MAX_COUNT, 1);
    return {
        "count": count(v.count, 0, MAX_COUNT, 0),
        "page": Math.min(count(v.page, 1, MAX_COUNT, 1), pages),
        "pages": pages,
        "unreadable": v.unreadable === true,
        "rows": rows
    };
}

// What is looked at: `live` (an earlier move of the running game) or `archive` (an archived
// game). A ply outside the game is no view at all, so the screen shows the live game.
function view(v) {
    if (!isObject(v))
        return null;
    var kind = oneOf(v.kind, ["live", "archive"], "");
    var plies = count(v.plies, 0, MAX_PLIES, -1);
    var ply = count(v.ply, 0, MAX_PLIES, -1);
    if (kind === "" || plies < 0 || ply < 0 || ply > plies)
        return null;
    // `mistakes` is the viewer at a list of marked moves; anything else is the plain viewer.
    return { "kind": kind, "ply": ply, "plies": plies, "mode": kind === "archive" ? oneOf(v.mode, ["viewer", "mistakes"], "viewer") : "viewer" };
}

// The opening catalogue (opening-library design decision 6). A row without a good id, name or ECO
// code is dropped.
var OPENING_ID = /^[a-z0-9\-]{1,40}$/;
var ECO = /^[A-E][0-9][0-9]$/;
var MAX_OPENINGS = 14;
var MAX_LINE = 24;

function openingRows(v) {
    var out = [];
    if (!Array.isArray(v))
        return out;
    for (var i = 0; i < v.length && out.length < MAX_OPENINGS; i++) {
        var r = v[i];
        if (isObject(r) && typeof r.id === "string" && OPENING_ID.test(r.id) && typeof r.eco === "string" && ECO.test(r.eco) && text(r.name) !== "")
            out.push({ "id": r.id, "name": text(r.name), "eco": r.eco, "side": oneOf(r.side, ["white", "black"], "white") });
    }
    return out;
}

var QR_SIZE = 33;
var QR_ROW = /^[01]{33}$/;

// The matrix is all or nothing: 33 rows of 33 `0`/`1`, else no code is drawn.
function qr(v) {
    if (!Array.isArray(v) || v.length !== QR_SIZE)
        return [];
    for (var i = 0; i < QR_SIZE; i++) {
        if (typeof v[i] !== "string" || !QR_ROW.test(v[i]))
            return [];
    }
    return v.slice(0, QR_SIZE);
}

function optionalText(v) {
    return typeof v === "string" ? v.substring(0, MAX_TEXT) : null;
}

var CONTROL_KEY = /^[0-9]{1,3}\+[0-9]{1,3}$/;

// The five time controls of the seek screen: at most five objects with a key and a label.
function controls(v) {
    var out = [];
    if (!Array.isArray(v))
        return out;
    for (var i = 0; i < v.length && out.length < 5; i++) {
        var c = v[i];
        if (isObject(c) && typeof c.key === "string" && CONTROL_KEY.test(c.key) && typeof c.label === "string" && c.label.length > 0)
            out.push({ "key": c.key, "label": c.label.substring(0, 40) });
    }
    return out;
}

// The opening on the detail screen: null when it is not a whole one (the screen then falls back).
function opening(v) {
    if (!isObject(v) || typeof v.id !== "string" || !OPENING_ID.test(v.id) || typeof v.eco !== "string" || !ECO.test(v.eco))
        return null;
    if (!Array.isArray(v.san) || v.san.length < 1 || v.san.length > MAX_LINE)
        return null;
    var san = list(v.san, MAX_LINE, SAN, "?");
    var ply = count(v.ply, 0, san.length, -1);
    if (ply < 0 || typeof v.fen !== "string" || !FEN.test(v.fen))
        return null;
    return {
        "id": v.id,
        "name": text(v.name),
        "eco": v.eco,
        "side": oneOf(v.side, ["white", "black"], "white"),
        "san": san,
        "ply": ply,
        "fen": v.fen,
        "mark": squarePair(v.mark),
        "idea": text(v.idea)
    };
}

// The analysis of the archived game on show (game-analysis design decision 7): null when there is
// none. An unknown `state` is none; a count that is not a whole number is 0; a time that is not
// one is null (no time shown).
var ANALYSIS_STATES = ["none", "running", "partial", "done", "stopped", "failed"];
var MARK_CLASSES = ["inaccuracy", "mistake", "blunder"];
var MARK_SYMBOLS = ["?!", "?", "??"];
var MAX_MARKS = 600;

function analysis(v) {
    if (!isObject(v))
        return null;
    var counts = isObject(v.counts) ? v.counts : {};
    var evaluation = null;
    if (isObject(v.evaluation) && typeof v.evaluation.percent === "number" && isFinite(v.evaluation.percent) && v.evaluation.percent >= 0 && v.evaluation.percent <= 100 && text(v.evaluation.text) !== "")
        evaluation = { "text": text(v.evaluation.text), "percent": v.evaluation.percent };
    var plies = [];
    if (Array.isArray(v.markedPlies)) {
        for (var i = 0; i < v.markedPlies.length && plies.length < MAX_MARKS; i++) {
            if (count(v.markedPlies[i], 0, MAX_PLIES, -1) >= 0)
                plies.push(v.markedPlies[i]);
        }
    }
    return {
        "state": oneOf(v.state, ANALYSIS_STATES, "none"),
        "done": count(v.done, 0, MAX_PLIES + 1, 0),
        "total": count(v.total, 0, MAX_PLIES + 1, 0),
        "secondsLeft": count(v.secondsLeft, 0, 1000000, null),
        "counts": {
            "inaccuracy": count(counts.inaccuracy, 0, MAX_PLIES, 0),
            "mistake": count(counts.mistake, 0, MAX_PLIES, 0),
            "blunder": count(counts.blunder, 0, MAX_PLIES, 0)
        },
        "marks": count(v.marks, 0, MAX_MARKS, 0),
        "canStart": v.canStart === true,
        "evaluation": evaluation,
        "markIndex": count(v.markIndex, 0, MAX_MARKS, null),
        "markedPlies": plies
    };
}

// One marked move: null unless every field is good, so the arrows are never drawn from a move
// that is not two squares of the board.
function mark(v) {
    if (!isObject(v))
        return null;
    var ply = count(v.ply, 0, MAX_PLIES, -1);
    var number = count(v.number, 1, MAX_PLIES, -1);
    if (ply < 0 || number < 0)
        return null;
    if (typeof v.playedUci !== "string" || !UCI.test(v.playedUci) || typeof v.bestUci !== "string" || !UCI.test(v.bestUci))
        return null;
    if (typeof v.fen !== "string" || !FEN.test(v.fen))
        return null;
    var cls = oneOf(v.class, MARK_CLASSES, "");
    var symbol = oneOf(v.symbol, MARK_SYMBOLS, "");
    if (cls === "" || symbol === "" || typeof v.san !== "string" || !SAN.test(v.san) || typeof v.bestSan !== "string" || !SAN.test(v.bestSan))
        return null;
    return {
        "ply": ply,
        "number": number,
        "san": v.san,
        "class": cls,
        "symbol": symbol,
        "evalBefore": text(v.evalBefore),
        "evalAfter": text(v.evalAfter),
        "bestSan": v.bestSan,
        "bestUci": v.bestUci,
        "playedUci": v.playedUci,
        "fen": v.fen
    };
}

function marksOf(v) {
    var out = [];
    if (!Array.isArray(v))
        return out;
    for (var i = 0; i < v.length && out.length < MAX_MARKS; i++) {
        var m = mark(v[i]);
        if (m !== null)
            out.push(m);
    }
    return out;
}

// The page of the list of marks: null when it is not one (the screen then falls back).
function marksView(v) {
    if (!isObject(v) || !Array.isArray(v.rows))
        return null;
    var rows = [];
    for (var i = 0; i < v.rows.length && rows.length < MAX_ROWS; i++) {
        var r = v.rows[i];
        if (isObject(r) && count(r.index, 0, MAX_MARKS, -1) >= 0)
            rows.push({ "index": r.index, "title": text(r.title), "detail": text(r.detail) });
    }
    var pages = count(v.pages, 1, MAX_COUNT, 1);
    return {
        "page": Math.min(count(v.page, 1, MAX_COUNT, 1), pages),
        "pages": pages,
        "count": count(v.count, 0, MAX_MARKS, 0),
        "rows": rows,
        "empty": text(v.empty)
    };
}

// The `Puzzles` button of the menu: whether it works, why not, and the counts line. Missing or odd
// values give a working button with no counts (the backend says `available: false` to block it).
function puzzleMenu(v) {
    if (!isObject(v))
        return { "available": true, "notice": "", "progress": "" };
    return { "available": v.available !== false, "notice": text(v.notice), "progress": text(v.progress) };
}

var PUZZLE_DIFFICULTIES = ["easy", "medium", "hard", "expert"];
var PUZZLE_THEMES = ["any", "mateIn1", "mateIn2", "fork", "pin", "backRankMate", "discoveredAttack", "endgame", "hangingPiece"];
var MAX_RATING = 4000;

// The choices of the `Puzzles` screen: null when it is not one (the screen then falls back to the menu).
function puzzles(v) {
    if (!isObject(v))
        return null;
    return {
        "source": oneOf(v.source, ["bundled", "mine"], "bundled"),
        "difficulty": oneOf(v.difficulty, PUZZLE_DIFFICULTIES, "easy"),
        "theme": oneOf(v.theme, PUZZLE_THEMES, "any"),
        "matching": count(v.matching, 0, MAX_COUNT, 0),
        "solved": count(v.solved, 0, MAX_COUNT, 0),
        "failed": count(v.failed, 0, MAX_COUNT, 0),
        "countLine": text(v.countLine),
        "canStart": v.canStart === true,
        "bundledAvailable": v.bundledAvailable !== false,
        "notice": text(v.notice)
    };
}

// The puzzle on the screen: null when it is not one. The themes come only after the puzzle ends
// (the backend sends none before); a hint is one or two well-formed squares.
function puzzle(v) {
    if (!isObject(v))
        return null;
    var themes = [];
    if (Array.isArray(v.themes)) {
        for (var i = 0; i < v.themes.length && themes.length < 8; i++) {
            if (typeof v.themes[i] === "string")
                themes.push(v.themes[i].substring(0, 40));
        }
    }
    var hint = null;
    if (isObject(v.hint) && typeof v.hint.from === "string" && SQUARE.test(v.hint.from))
        hint = { "from": v.hint.from, "to": typeof v.hint.to === "string" && SQUARE.test(v.hint.to) ? v.hint.to : null };
    var counts = isObject(v.counts) ? v.counts : {};
    return {
        "source": oneOf(v.source, ["bundled", "mine"], "bundled"),
        "id": text(v.id).substring(0, 16),
        "rating": count(v.rating, 0, MAX_RATING, 0),
        "solved": v.solved === true,
        "themes": themes,
        "info": text(v.info),
        "hint": hint,
        "counts": { "solved": count(counts.solved, 0, MAX_COUNT, 0), "failed": count(counts.failed, 0, MAX_COUNT, 0) }
    };
}

// The two clock boxes of a Lichess game: short texts (`10 min`, `1:35`, `0:07`), nothing else.
var MAX_NAME = 80;
var MAX_CLOCK = 12;
function clocks(v) {
    var c = isObject(v) ? v : {};
    return {
        "opponent": typeof c.opponent === "string" ? c.opponent.substring(0, MAX_CLOCK) : "",
        "own": typeof c.own === "string" ? c.own.substring(0, MAX_CLOCK) : ""
    };
}

// The `lichess` object of the Lichess screens. Both shapes are always complete: the menu's
// `account`, `name`, `text` and `status`, and the sign-in's `phase`, `qr`, `wifi`, `hint` and
// `retry`; a game's `info` and its resign, abort, draw and done flags. Unknown values become the safest ones: signed out, and a failed sign-in (which offers
// `Cancel` and `Try again`, both harmless).
function lichess(v) {
    if (!isObject(v))
        return null;
    var phase = oneOf(v.phase, ["waiting", "reached", "signingIn", "failed", "choose", "locked"], "failed");
    return {
        "account": oneOf(v.account, ["out", "in", "expired"], "out"),
        "name": optionalText(v.name),
        "text": text(v.text),
        "status": text(v.status),
        "phase": phase,
        "qr": qr(v.qr),
        "wifi": optionalText(v.wifi),
        "hint": text(v.hint),
        "retry": v.retry === true || phase === "failed",
        "controls": controls(v.controls),
        "label": optionalText(v.label),
        "rated": v.rated === true,
        "back": v.back === true,
        "signInAgain": v.signInAgain === true,
        "promotion": squarePair(v.promotion),
        "opponent": text(v.opponent).substring(0, MAX_NAME),
        "own": text(v.own).substring(0, MAX_NAME),
        "clocks": clocks(v.clocks),
        "running": oneOf(v.running, ["own", "opponent"], null),
        "info": text(v.info),
        "canAbort": v.canAbort === true,
        "canResign": v.canResign === true,
        "canOfferDraw": v.canOfferDraw === true,
        "drawOffered": v.drawOffered === true,
        "opponentOffersDraw": v.opponentOffersDraw === true,
        "opponentGone": v.opponentGone === true,
        "canDone": v.canDone === true
    };
}

// The export screen (pdf-export section 4): the subject line and the result area; null when it is
// not an object. `kind` is one of the export commands or empty (no result yet).
var EXPORT_KINDS = ["", "gamePdf", "gamePgn", "positionPdf", "puzzlePdf"];

function exportView(v) {
    if (!isObject(v))
        return null;
    return {
        "subject": oneOf(v.subject, ["game", "archive", "puzzle"], "game"),
        "line": text(v.line),
        "kind": oneOf(v.kind, EXPORT_KINDS, ""),
        "ok": v.ok === true,
        "path": text(v.path),
        "text": text(v.text),
        "hint": v.hint === undefined ? "" : (typeof v.hint === "string" ? v.hint.substring(0, 600) : "")
    };
}

// The two sides of the game screen's bars (`game-screen-players`). Each side always has every field
// and a bounded one: a name of at most 40 characters, a rating text of at most 20, the kind `engine`
// or `person`, captured pieces as at most 15 FEN letters, a lead from 0 to 39, a clock of digits,
// `:` and `.` (at most 10 characters) and `clockRunning` only for `true`. Anything else becomes
// the default: `Opponent` or `You`, a person, no pieces, no lead, no clock.
var MAX_PLAYER_NAME = 40;
var MAX_RATING = 20;
var CAPTURED = /^[qrbnpQRBNP]{0,15}$/;
var CLOCK = /^[0-9:.]{0,10}$/;
var MAX_LEAD = 39;

function player(v, fallbackName) {
    var p = isObject(v) ? v : {};
    var name = typeof p.name === "string" && p.name.length > 0 ? p.name.substring(0, MAX_PLAYER_NAME) : fallbackName;
    return {
        "name": name,
        "kind": oneOf(p.kind, ["engine", "person"], "person"),
        "rating": typeof p.rating === "string" ? p.rating.substring(0, MAX_RATING) : "",
        "captured": typeof p.captured === "string" && CAPTURED.test(p.captured) ? p.captured : "",
        "lead": count(p.lead, 0, MAX_LEAD, 0),
        "clock": typeof p.clock === "string" && CLOCK.test(p.clock) ? p.clock : "",
        "clockRunning": p.clockRunning === true
    };
}

function players(v, userColour) {
    var p = isObject(v) ? v : {};
    return {
        "white": player(p.white, userColour === "white" ? "You" : "Opponent"),
        "black": player(p.black, userColour === "black" ? "You" : "Opponent")
    };
}

// `value` is whatever JSON.parse gave; the result is null when it is not an object at all.
function sanitize(value) {
    if (!isObject(value))
        return null;
    var sides = ["white", "black"];
    var shownList = recent(value.recent);
    var shownView = view(value.view);
    var shownPuzzles = puzzles(value.puzzles);
    var shownPuzzle = puzzle(value.puzzle);
    var shownOpening = opening(value.opening);
    var shownMarks = marksView(value.marksView);
    var shownExport = exportView(value.export);
    var screen = oneOf(value.screen, ["menu", "play", "setup", "practice", "games", "offline", "recent", "review", "marks", "openings", "opening", "puzzles", "localPuzzle", "signIn", "seek", "game", "export"], "menu");
    // A screen that has nothing to show falls back to the menu.
    if (screen === "recent" && shownList === null)
        screen = "menu";
    if (screen === "puzzles" && shownPuzzles === null)
        screen = "menu";
    if (screen === "localPuzzle" && shownPuzzle === null)
        screen = "menu";
    if (screen === "review" && (shownView === null || shownView.kind !== "archive"))
        screen = "menu";
    if (screen === "export" && shownExport === null)
        screen = "menu";
    if (screen === "opening" && shownOpening === null)
        screen = "menu";
    if (screen === "marks" && (shownMarks === null || shownView === null || shownView.kind !== "archive"))
        screen = "menu";
    // The Back button's state (menu-navigation): computed after the fallbacks, so a damaged
    // state that falls back to Home draws no Back; `none` on Home, else `active` unless the
    // message says otherwise, so a damaged value never traps the user.
    var back = screen === "menu" ? "none" : oneOf(value.back, ["none", "active", "inactive"], "active");
    return {
        "screen": screen,
        "back": back,
        "setupLichess": value.setupLichess === true,
        "fen": typeof value.fen === "string" && FEN.test(value.fen) ? value.fen : START_FEN,
        "orientation": oneOf(value.orientation, sides, "white"),
        "turn": oneOf(value.turn, sides, "white"),
        "userColour": oneOf(value.userColour, sides, "white"),
        "legalMoves": list(value.legalMoves, MAX_LEGAL_MOVES, UCI, null),
        "moves": list(value.moves, MAX_PLIES, SAN, "?"),
        "lastMove": squarePair(value.lastMove),
        "status": text(value.status),
        "notice": text(value.notice),
        "opponent": text(value.opponent),
        "players": players(value.players, oneOf(value.userColour, sides, "white")),
        "strength": strength(value.strength),
        "gameOver": value.gameOver === true,
        "check": typeof value.check === "string" && SQUARE.test(value.check) ? value.check : null,
        "engine": oneOf(value.engine, ["idle", "thinking", "stopped"], "idle"),
        "board": oneOf(value.board, ["disconnected", "connecting", "connected"], "disconnected"),
        "boardAvailable": value.boardAvailable === true,
        "boardWait": oneOf(value.boardWait, ["none", "makeMove", "mismatch"], "none"),
        "mismatchSquares": list(value.mismatchSquares, 64, SQUARE, null),
        "gameInProgress": value.gameInProgress === true,
        "keepFailed": value.keepFailed === true,
        "recentCount": count(value.recentCount, 0, MAX_COUNT, 0),
        "recentUnreadable": value.recentUnreadable === true,
        "recent": shownList,
        "view": shownView,
        "puzzleMenu": puzzleMenu(value.puzzleMenu),
        "puzzles": shownPuzzles,
        "puzzle": shownPuzzle,
        "openings": openingRows(value.openings),
        "openingsSide": oneOf(value.openingsSide, sides, "white"),
        "opening": shownOpening,
        "analysis": analysis(value.analysis),
        "marks": marksOf(value.marks),
        "mark": mark(value.mark),
        "marksView": shownMarks,
        "promotionCorrection": correction(value.promotionCorrection),
        "lichess": lichess(value.lichess),
        "export": shownExport,
        "exportAvailable": value.exportAvailable === true
    };
}
