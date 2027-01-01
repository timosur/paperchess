.pragma library

// Every fixed text of the interface, in one place (design decision 6). The status line itself
// is not here: the backend sends it ready-made in the state message, and the frontend shows
// it as it is.

var buttonBack = "Back";
var buttonTakeBack = "Take back";
var buttonResign = "Resign";
var buttonFlip = "Flip board";
var buttonConnectBoard = "Connect board";
var buttonDisconnectBoard = "Disconnect board";
var buttonRestartEngine = "Restart engine";

var confirmResign = "Resign this game?";
var confirmResignYes = "Resign";
var confirmNewGame = "Start a new game? The current game goes to Recent games.";
var confirmNewGameYes = "New game";
// Shown when the old game could not be added to Recent games (the backend says so with `keepFailed`).
var confirmKeepFailed = "Start without keeping the old game?";
var cancel = "Cancel";

// The game-over panel (start-menu design decision 9).
var gameOverRematch = "Rematch";
var gameOverLook = "Look at the board";

// The home screen and its groups (menu-navigation, design decision 1).
var menuTitle = "Paperchess";
var homePlay = "Play";
var homePractice = "Practice";
var homeGames = "Games";
var newGameOrLichess = "Stockfish or Lichess";
var noGamesYet = "No games yet";
var playTitle = "Play";
var setupTitle = "New game";
var practiceTitle = "Practice";
var gamesTitle = "Games";
var menuPlayOn = "Play on";
var menuScreen = "Screen";
var menuBoard = "Chessnut Air";
var menuBoardConnecting = "Connecting…";
var menuBoardConnected = "Connected";
var menuContinue = "Continue";
var menuLookAtLastGame = "Look at the last game";
var menuNewGame = "New game";
var opponentStockfish = "Stockfish";
var opponentLichess = "Lichess";
var colourWhite = "White";
var colourBlack = "Black";
var colourRandom = "Random";
var start = "Start";
var colourHeading = "Colour";
var strengthHeading = "Strength";
var lichessNeedsWifi = "Not signed in. Needs Wi-Fi.";
var lichessNothingSent = "Nothing is sent until you sign in.";

// The Lichess panel of New game and the sign-in screen (lichess-play, design decision 14). The
// status texts come from the backend.
var lichessSignIn = "Sign in to Lichess";
var lichessSignInAgain = "Sign in again";
var lichessPlay = "Find a game";
var lichessSignOut = "Sign out";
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

// Recent games (game-archive design decision 4).
var menuRecent = "Recent games";
var recentNewer = "Newer";
var recentOlder = "Older";
var recentEmpty = "No games yet.";
var recentUnreadable = "Recent games could not be read.";

// The second line of the menu button: `12 games`, `1 game` or `No games yet`.
function recentCountLine(count) {
    if (count === 0)
        return "No games yet";
    return count === 1 ? "1 game" : count + " games";
}

// Under the title of the list: `Page 2 of 5`.
function pageLine(page, pages) {
    return "Page " + page + " of " + pages;
}

// The game screen's stepping row and the viewer (game-archive design decisions 5 and 6).
var buttonMoves = "Moves";
var buttonClose = "Close";
var stepStart = "Start";
var stepBack = "Previous";
var stepForward = "Next";
var stepEnd = "End";

// Puzzles (local-puzzles design decisions 9, 10 and 12). The count line, the status, the info
// line and the notices come ready-made from the backend; these are the fixed labels.
var puzzlesTitle = "Puzzles";
var puzzlesStart = "Start";
var puzzlesSource = "Source";
var puzzlesSourceBundled = "Puzzles";
var puzzlesSourceMine = "My mistakes";
var puzzlesDifficulty = "Difficulty";
var puzzlesTheme = "Theme";
var puzzlesNotUsed = "Not used for My mistakes";
var puzzleHint = "Hint";
var puzzleTryAgain = "Try again";
var puzzleNext = "Next puzzle";
var puzzleFlip = "Flip board";
var menuPuzzles = "Puzzles";
var notTriedYet = "Not tried yet";

// The four difficulties: the code the backend uses, the label and the band shown under it.
var difficulties = [
    { "name": "easy", "label": "Easy", "band": "under 1000" },
    { "name": "medium", "label": "Medium", "band": "1000–1599" },
    { "name": "hard", "label": "Hard", "band": "1600–1999" },
    { "name": "expert", "label": "Expert", "band": "2000 and up" }
];

// The nine themes, three to a row.
var themes = [
    { "name": "any", "label": "Any" },
    { "name": "mateIn1", "label": "Mate in 1" },
    { "name": "mateIn2", "label": "Mate in 2" },
    { "name": "fork", "label": "Fork" },
    { "name": "pin", "label": "Pin" },
    { "name": "backRankMate", "label": "Back rank" },
    { "name": "discoveredAttack", "label": "Discovered attack" },
    { "name": "endgame", "label": "Endgame" },
    { "name": "hangingPiece", "label": "Hanging piece" }
];

// `Solved 41 · Failed 7` (the puzzle screen's counts line).
function solvedFailed(solved, failed) {
    return "Solved " + solved + " · Failed " + failed;
}

// The opening catalogue (opening-library design decision 5).
var menuOpenings = "Openings";
var openingsTitle = "Openings";
var openingsWhite = "For White";
var openingsBlack = "For Black";
var openingsEmpty = "No openings could be loaded.";
var openingStartPosition = "Start position";
var openingEndOfLine = "· End of the line";
var openingStepBack = "Previous";
var openingStepForward = "Next";
var openingStepStart = "Start";

// The second line of the detail header: `C50 · For White`.
function openingSubtitle(eco, side) {
    return eco + " · " + (side === "black" ? openingsBlack : openingsWhite);
}

// The analysis of an archived game (game-analysis design decision 11). The progress, the marks'
// notice and the rows of the list come from the backend ready-made; these are the buttons.
var analysisAnalyse = "Analyse";
var analysisStop = "Stop";
var analysisMistakes = "Mistakes";
var marksList = "List";
var marksPrevious = "Previous";
var marksNext = "Next";
var marksEarlier = "Earlier";
var marksLater = "Later";
var marksTitle = "Mistakes";
var marksEmpty = "No mistakes found.";

// The seek screen (lichess-seek). The statuses come from the backend.
var seekCasual = "Casual";
var seekRated = "Rated";
var seekLooking = "Looking for an opponent…";
var seekCancel = "Cancel seek";

function seekLine(rated) {
    return "Random opponent · " + (rated ? "rated" : "casual");
}

function seekChosen(label, rated) {
    return label + " · " + (rated ? "rated" : "casual");
}

// The Lichess game screen (lichess-game, design decision 14). The statuses, the info strip and the
// clocks come from the backend; these are the buttons and the questions of the in-place confirm.
var gameResign = "Resign";
var gameAbort = "Abort";
var gameOfferDraw = "Offer draw";
var gameAcceptDraw = "Accept draw";
var gameDeclineDraw = "Decline";
var gameResignQuestion = "Resign this game?";
var gameAbortQuestion = "Abort this game?";
var gameYesResign = "Yes, resign";
var gameYesAbort = "Yes, abort";
var gameNo = "No";

// Export (pdf-export section 4). The result texts come from the backend.
var menuExport = "Export";
var exportTitle = "Export";
var exportGamePdf = "Game as PDF";
var exportGamePgn = "Game as PGN";
var exportPositionPdf = "Position as PDF";
var exportWorking = "Working…";
var gameOverExport = "Export";
var exportPuzzlePdf = "Puzzle as PDF";
var buttonExport = "Export";
