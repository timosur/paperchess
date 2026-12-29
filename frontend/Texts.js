.pragma library

// Every fixed text of the interface, in one place (design decision 6). The status line itself
// is not here: the backend sends it ready-made in the state message, and the frontend shows
// it as it is.

var buttonNewGame = "New game";
var buttonTakeBack = "Take back";
var buttonResign = "Resign";
var buttonFlip = "Flip board";
var buttonConnectBoard = "Connect board";
var buttonDisconnectBoard = "Disconnect board";
var buttonRestartEngine = "Restart engine";

var confirmResign = "Resign this game?";
var confirmResignYes = "Resign";
var confirmNewGame = "Start a new game? The current game will be lost.";
var confirmNewGameYes = "New game";
var cancel = "Cancel";

var playAsWhite = "Play as White";
var playAsBlack = "Play as Black";
var start = "Start";

// The five strength levels and the `Skill Level` each one sends (design decision 2).
var levels = [
    { "label": "Gentle", "strength": 2 },
    { "label": "Easy", "strength": 6 },
    { "label": "Normal", "strength": 11 },
    { "label": "Strong", "strength": 16 },
    { "label": "Max", "strength": 20 }
];

// Chess glyphs by FEN letter: outlined for White, filled for Black. U+FE0E asks for the
// text form, so that no font draws a coloured emoji instead (the black pawn has one).
var glyphs = {
    "K": "♔\uFE0E", "Q": "♕\uFE0E", "R": "♖\uFE0E", "B": "♗\uFE0E", "N": "♘\uFE0E", "P": "♙\uFE0E",
    "k": "♚\uFE0E", "q": "♛\uFE0E", "r": "♜\uFE0E", "b": "♝\uFE0E", "n": "♞\uFE0E", "p": "♟\uFE0E"
};
