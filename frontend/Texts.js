.pragma library

// Every fixed text of the interface, in one place (design decision 6). The status line itself
// is not here: the backend sends it ready-made in the state message, and the frontend shows
// it as it is.

var buttonMenu = "Menu";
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

// The game-over panel (start-menu design decision 9).
var gameOverRematch = "Rematch";
var gameOverLook = "Look at the board";

// The menu (start-menu design decision 6).
var menuTitle = "Paperchess";
var menuPlayOn = "Play on";
var menuScreen = "Screen";
var menuBoard = "Chessnut Air";
var menuBoardConnecting = "Connecting…";
var menuBoardConnected = "Connected";
var menuContinue = "Continue";
var menuLookAtLastGame = "Look at the last game";
var menuNewGame = "New game against Stockfish";
var colourWhite = "White";
var colourBlack = "Black";
var colourRandom = "Random";
var start = "Start";
var menuPlayOnLichess = "Play on Lichess";

// The Lichess menu and the sign-in screen (lichess-play, design decision 14). The status texts
// come from the backend.
var lichessTitle = "Lichess";
var lichessSignIn = "Sign in to Lichess";
var lichessSignInAgain = "Sign in again";
var lichessPlay = "Play a game";
var lichessPuzzles = "Puzzles";
var lichessSignOut = "Sign out";
var lichessBack = "Back to menu";
var signInTitle = "Sign in to Lichess";
var signInSteps = [
    "1. On your phone or computer, scan the code or open the address.",
    "2. Log in to Lichess and tap Authorize.",
    "3. Come back to this screen."
];
var signInNote = "Lichess may say the connection is not secure. That is the link back to this tablet on your own network.";
var signInWifi = "Wi-Fi:";
var tryAgain = "Try again";

// The second line of `Continue`: `Stockfish · 1800 · You play White · Move 14`.
function continueLine(opponent, plies) {
    return opponent + " · Move " + (Math.floor(plies / 2) + 1);
}

// The six strength buttons: the label shown and the `strength` number the backend takes (an
// Elo number of Stockfish's own scale, or 20 for `Max`; design 2 and 7 of `engine-elo`).
var levels = [
    { "label": "1320", "strength": 1320 },
    { "label": "1500", "strength": 1500 },
    { "label": "1800", "strength": 1800 },
    { "label": "2100", "strength": 2100 },
    { "label": "2500", "strength": 2500 },
    { "label": "Max", "strength": 20 }
];

// The line under the strength buttons.
var strengthNote = "Stockfish's own Elo scale — not a Lichess rating.";

// The seek screen (lichess-seek). The statuses come from the backend.
var seekCasual = "Casual";
var seekRated = "Rated";
var seekLooking = "Looking for an opponent…";
var seekCancel = "Cancel seek";
var seekBack = "Back";

function seekLine(rated) {
    return "Random opponent · " + (rated ? "rated" : "casual");
}

function seekChosen(label, rated) {
    return label + " · " + (rated ? "rated" : "casual");
}
