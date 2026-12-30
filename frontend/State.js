.pragma library

// The state message comes from another process: its content is untrusted. `sanitize` returns a
// state that has every field, with the right type, only known enum values, only well-formed
// squares and moves, and bounded lengths. Anything else is replaced by a safe default, so the
// screen can use the result without checks.

var START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
var MAX_LEGAL_MOVES = 400;
var MAX_PLIES = 1100;
var MAX_TEXT = 300;
// The strengths of the menu's buttons (Elo numbers of Stockfish's own scale, 20 is `Max`); any
// other value shows 1800.
var STRENGTHS = [1320, 1500, 1800, 2100, 2500, 20];
var DEFAULT_STRENGTH = 1800;

var SQUARE = /^[a-h][1-8]$/;
var UCI = /^[a-h][1-8][a-h][1-8][qrbn]?$/;
var SAN = /^[A-Za-z0-9+#=\-]{1,12}$/;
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

// `value` is whatever JSON.parse gave; the result is null when it is not an object at all.
function sanitize(value) {
    if (!isObject(value))
        return null;
    var sides = ["white", "black"];
    return {
        "screen": oneOf(value.screen, ["menu", "offline"], "menu"),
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
        "strength": STRENGTHS.indexOf(value.strength) >= 0 ? value.strength : DEFAULT_STRENGTH,
        "gameOver": value.gameOver === true,
        "check": typeof value.check === "string" && SQUARE.test(value.check) ? value.check : null,
        "engine": oneOf(value.engine, ["idle", "thinking", "stopped"], "idle"),
        "board": oneOf(value.board, ["disconnected", "connecting", "connected"], "disconnected"),
        "boardAvailable": value.boardAvailable === true,
        "boardWait": oneOf(value.boardWait, ["none", "makeMove", "mismatch"], "none"),
        "mismatchSquares": list(value.mismatchSquares, 64, SQUARE, null),
        "gameInProgress": value.gameInProgress === true,
        "promotionCorrection": correction(value.promotionCorrection)
    };
}
