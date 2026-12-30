// The whole screen at 1404×1872 portrait: header (opponent, status, notice), board, buttons, move list (design
// decision 6), and the dialogs on top. It shows what the backend's state message says and sends
// commands; it has no chess rules. `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts
import "Board.js" as Board
import "State.js" as State

Rectangle {
    id: screen

    property var backend: null

    // The last state message, or null: then the start position is shown.
    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property string notice: gameState !== null && gameState.notice ? gameState.notice : ""
    readonly property bool inProgress: gameState !== null && gameState.gameInProgress === true
    readonly property bool engineStopped: gameState !== null && gameState.engine === "stopped"
    readonly property string boardState: gameState !== null && gameState.board ? gameState.board : "disconnected"
    readonly property bool boardAvailable: gameState !== null && gameState.boardAvailable === true
    readonly property var correction: gameState !== null && gameState.promotionCorrection ? gameState.promotionCorrection : null
    // The correction the user dismissed (so that it does not come back with the next state
    // message). It is forgotten when the correction goes away or is another one, so the same
    // correction can be offered again later.
    property string dismissedCorrection: ""

    // What is looked at: an earlier move of the running game (`live`) or an archived game
    // (`archive`); null for the running game itself.
    readonly property var view: gameState !== null && gameState.view ? gameState.view : null
    readonly property string mode: view === null ? "live" : (view.kind === "archive" ? "archive" : "look")
    readonly property int viewPly: view === null ? 0 : view.ply
    readonly property int viewPlies: view === null ? 0 : view.plies
    readonly property bool hasMoves: gameState !== null && gameState.moves.length > 0

    // The game-over panel opens when the game ends while this screen is shown. A game that
    // ended behind the menu, or a restart, does not open it: the result was just read there.
    readonly property bool gameOver: gameState !== null && gameState.gameOver === true
    // No panel while an earlier move or an archived game is shown.
    readonly property bool onGameScreen: gameState !== null && gameState.screen === "offline" && gameState.view === null
    // `gameOver` of the last state that was not a look: the backend reports false while the user
    // looks, so the end of a look is a change from the value before it (a game that ended while
    // looking opens the panel on `End`; one that was over before the look does not). It is
    // decided from the state message itself, because `gameOver` and `view` change together.
    property bool lastOver: false
    function updatePanel(): void {
        const s = gameState;
        const over = s !== null && s.gameOver === true;
        const looking = s !== null && !!s.view;
        const onGame = s !== null && s.screen === "offline" && !looking;
        if (!onGame || !over)
            gameOverPanel.visible = false;
        else if (!lastOver)
            gameOverPanel.visible = true;
        if (!looking)
            lastOver = over;
    }

    onCorrectionChanged: {
        if (correction === null || JSON.stringify(correction) !== dismissedCorrection)
            dismissedCorrection = "";
    }

    // The header: opponent line, status line, notice line (design decision 7).
    readonly property int opponentHeight: 46
    readonly property int statusHeight: 86
    readonly property int noticeHeight: 44
    readonly property int headerHeight: opponentHeight + statusHeight + noticeHeight
    readonly property int boardSize: 1404
    readonly property int buttonRowHeight: 150
    readonly property int moveListHeight: 142

    width: 1404
    height: 1872
    color: "white"

    // The areas marked for redraw by the last state message (6.2, design decision 6): the squares
    // whose piece changed, and whether the move list and the status line changed. Only these
    // change on the screen; the other squares keep their piece and are not touched.
    property var dirty: ({
            "squares": [],
            "moveList": false,
            "opponent": false,
            "status": false,
            "notice": false
        })
    property var shown: null

    // Read from the state itself (not from the children, whose bindings may not have caught up).
    function snapshotNow(): var {
        const s = gameState;
        return Board.snapshot(s && s.fen ? s.fen : Board.START_FEN, s && s.orientation === "black" ? "black" : "white", s && s.moves ? s.moves : [], s && s.status ? s.status : "", s && s.opponent ? s.opponent : "", s && s.notice ? s.notice : "", Board.marks(s ? s.lastMove : null, s ? s.check : null), s && s.view ? s.view.ply : -1, s && s.view ? (s.view.kind === "archive" ? "archive" : "look") : "live");
    }

    function markDirty(): void {
        const now = snapshotNow();
        dirty = Board.dirtySet(shown, now);
        shown = now;
    }

    onGameStateChanged: {
        updatePanel();
        markDirty();
    }
    Component.onCompleted: {
        // A game that is over at creation is not a game that just ended.
        gameOverPanel.visible = false;
        if (shown === null)
            markDirty();
    }

    function send(command: var): void {
        if (backend)
            backend.sendCommand(command);
    }

    // What the game is: `Stockfish · Strong · You play Black`, for the whole game.
    Text {
        id: opponentLine

        objectName: "opponentLine"
        x: 0
        y: 0
        width: screen.width
        height: screen.opponentHeight
        leftPadding: 24
        rightPadding: 24
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        text: screen.gameState && screen.gameState.opponent ? screen.gameState.opponent : ""
    }

    // What to do or know now: the largest text, two lines at most. Long texts shrink to 34 px.
    Text {
        id: statusLine

        objectName: "statusLine"
        x: 0
        y: screen.opponentHeight
        width: screen.width
        height: screen.statusHeight
        leftPadding: 24
        rightPadding: 24
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 48
        minimumPixelSize: 34
        fontSizeMode: Text.Fit
        text: screen.gameState && screen.gameState.status ? screen.gameState.status : ""
    }

    // What does not stop play (a failed save, the board's state), at most two messages.
    Text {
        id: noticeLine

        objectName: "noticeLine"
        visible: screen.notice !== ""
        x: 0
        y: screen.opponentHeight + screen.statusHeight
        width: screen.width
        height: screen.noticeHeight
        leftPadding: 24
        rightPadding: 24
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: screen.notice
    }

    BoardView {
        id: board

        objectName: "board"
        x: 0
        y: screen.headerHeight
        width: screen.boardSize
        height: screen.boardSize
        fen: screen.gameState && screen.gameState.fen ? screen.gameState.fen : Board.START_FEN
        orientation: screen.gameState && screen.gameState.orientation === "black" ? "black" : "white"
        marks: Board.marks(screen.gameState ? screen.gameState.lastMove : null, screen.gameState ? screen.gameState.check : null)
        interactive: screen.view === null
        legalMoves: screen.view === null && screen.gameState && screen.gameState.legalMoves ? screen.gameState.legalMoves : []
        // A new position or new legal moves make a half-made choice stale.
        onFenChanged: promotionPicker.visible = false
        onLegalMovesChanged: promotionPicker.visible = false
        onMoveChosen: (from, to) => screen.send({
                "cmd": "move",
                "from": from,
                "to": to
            })
        onPromotionNeeded: (from, to) => {
            promotionPicker.from = from;
            promotionPicker.to = to;
            promotionPicker.visible = true;
        }
    }

    Row {
        id: buttons

        objectName: "buttons"
        x: 0
        y: screen.headerHeight + screen.boardSize
        visible: screen.view === null
        width: screen.width
        height: screen.buttonRowHeight
        // The visible buttons share the row: five always, Connect board where the tablet can
        // switch the USB port, and Restart engine while the engine is stopped.
        readonly property real buttonWidth: width / (5 + (screen.boardAvailable ? 1 : 0) + (screen.engineStopped ? 1 : 0))

        ScreenButton {
            objectName: "button-menu"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonMenu
            onClicked: screen.send({
                    "cmd": "menu"
                })
        }

        // Inactive until a move was played.
        ScreenButton {
            objectName: "button-moves"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonMoves
            active: screen.hasMoves
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "back"
                })
        }

        ScreenButton {
            objectName: "button-takeBack"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonTakeBack
            onClicked: screen.send({
                    "cmd": "takeBack"
                })
        }

        ScreenButton {
            objectName: "button-resign"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonResign
            active: screen.inProgress
            onClicked: confirmResign.visible = true
        }

        ScreenButton {
            objectName: "button-flip"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }

        ScreenButton {
            objectName: "button-board"
            visible: screen.boardAvailable
            width: visible ? buttons.buttonWidth : 0
            height: buttons.height
            label: screen.boardState === "disconnected" ? Texts.buttonConnectBoard : Texts.buttonDisconnectBoard
            onClicked: screen.send({
                    "cmd": screen.boardState === "disconnected" ? "connectBoard" : "disconnectBoard"
                })
        }

        // Only while the engine is stopped.
        ScreenButton {
            objectName: "button-restartEngine"
            visible: screen.engineStopped
            width: visible ? buttons.buttonWidth : 0
            height: buttons.height
            label: Texts.buttonRestartEngine
            onClicked: screen.send({
                    "cmd": "restartEngine"
                })
        }
    }

    // While an earlier move or an archived game is shown: `Close` (or `Recent games`), the steps
    // and `Flip board`. Inactive buttons are drawn inactive, not hidden, so nothing moves.
    Row {
        id: stepButtons

        objectName: "stepButtons"
        visible: screen.view !== null
        x: 0
        y: screen.headerHeight + screen.boardSize
        width: screen.width
        height: screen.buttonRowHeight

        ScreenButton {
            objectName: "step-leave"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: screen.mode === "archive" ? Texts.buttonRecentGames : Texts.buttonClose
            onClicked: screen.send(screen.mode === "archive" ? {
                    "cmd": "recent"
                } : {
                    "cmd": "look",
                    "to": "close"
                })
        }

        ScreenButton {
            objectName: "step-start"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: Texts.stepStart
            active: screen.viewPly > 0
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "start"
                })
        }

        ScreenButton {
            objectName: "step-back"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: Texts.stepBack
            active: screen.viewPly > 0
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "back"
                })
        }

        ScreenButton {
            objectName: "step-forward"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: Texts.stepForward
            active: screen.viewPly < screen.viewPlies
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "forward"
                })
        }

        // In the running game `End` also leaves, so it works at the last move too.
        ScreenButton {
            objectName: "step-end"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: Texts.stepEnd
            active: screen.mode === "look" || screen.viewPly < screen.viewPlies
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "end"
                })
        }

        ScreenButton {
            objectName: "step-flip"
            width: stepButtons.width / 6
            height: stepButtons.height
            label: Texts.buttonFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }
    }

    MoveList {
        id: moveList
        current: screen.view === null ? -1 : screen.view.ply
        objectName: "moveList"
        x: 0
        y: screen.headerHeight + screen.boardSize + screen.buttonRowHeight
        width: screen.width
        height: screen.moveListHeight
        moves: screen.gameState && screen.gameState.moves ? screen.gameState.moves : []
    }

    // ---- on top: the dialogs ----

    PromotionPicker {
        id: promotionPicker

        objectName: "promotionPicker"
        anchors.fill: parent
        colour: screen.gameState && screen.gameState.userColour === "black" ? "black" : "white"
        // The move being promoted, when the user's own move opened the picker.
        property string from: ""
        property string to: ""
        onChosen: piece => {
            screen.send({
                "cmd": "move",
                "from": from,
                "to": to,
                "promotion": piece
            });
            visible = false;
        }
        onCancelled: visible = false
    }

    // After a board promotion that defaulted to a queen: the same choices correct it.
    PromotionPicker {
        id: correctionPicker

        objectName: "correctionPicker"
        anchors.fill: parent
        colour: screen.gameState && screen.gameState.userColour === "black" ? "black" : "white"
        visible: screen.correction !== null && screen.dismissedCorrection !== JSON.stringify(screen.correction)
        onChosen: piece => {
            screen.send({
                "cmd": "promote",
                "piece": piece
            });
            screen.dismissedCorrection = JSON.stringify(screen.correction);
        }
        onCancelled: screen.dismissedCorrection = JSON.stringify(screen.correction)
    }

    GameOverPanel {
        id: gameOverPanel

        objectName: "gameOverPanel"
        x: 0
        y: screen.headerHeight
        width: screen.boardSize
        height: screen.boardSize
        result: screen.gameState && screen.gameState.status ? screen.gameState.status : ""
        onRematch: {
            visible = false;
            screen.send({
                "cmd": "newGame",
                "colour": screen.gameState && screen.gameState.userColour === "black" ? "black" : "white",
                "strength": screen.gameState && screen.gameState.strength ? screen.gameState.strength : State.DEFAULT_STRENGTH
            });
        }
        onLookAtBoard: visible = false
        onMenu: {
            visible = false;
            screen.send({
                "cmd": "menu"
            });
        }
    }

    ConfirmDialog {
        id: confirmResign

        objectName: "confirmResign"
        anchors.fill: parent
        question: Texts.confirmResign
        yesLabel: Texts.confirmResignYes
        onAccepted: {
            visible = false;
            screen.send({
                "cmd": "resign"
            });
        }
        onCancelled: visible = false
    }

    // The old game could not be added to Recent games: the backend waits for the answer.
    ConfirmDialog {
        objectName: "confirmKeepFailed"
        anchors.fill: parent
        visible: screen.gameState !== null && screen.gameState.keepFailed === true
        question: Texts.confirmKeepFailed
        yesLabel: Texts.confirmNewGameYes
        onAccepted: screen.send({
                "cmd": "confirmNewGame"
            })
        onCancelled: screen.send({
                "cmd": "cancelNewGame"
            })
    }
}
