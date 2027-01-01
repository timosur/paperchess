// The whole screen at 1404×1872 portrait (game-screen-players, design decision 1): the status and
// notice lines (130 px), the top player bar (96), the board (1296 px at x 54, squares of 162), the
// bottom bar (96), the move list (104) and the row of buttons (150), and the dialogs on top. The
// bars belong to the colours at the top and the bottom of the board, so flipping swaps them. It shows what the backend's state message says and sends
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

    // The analysis of an archived game (null elsewhere) and the Mistakes mode of the viewer.
    readonly property var analysisInfo: gameState !== null && gameState.analysis ? gameState.analysis : null
    readonly property bool mistakesMode: mode === "archive" && view.mode === "mistakes"
    // The marked move on show (the position before it, with its arrows), or null.
    readonly property var shownMark: mistakesMode && gameState.mark ? gameState.mark : null
    readonly property var evaluation: mistakesMode && analysisInfo !== null ? analysisInfo.evaluation : null
    // `Mistakes` where there is something to list, `Stop` while it runs, else `Analyse`.
    readonly property string analysisButton: analysisKindOf(gameState)
    readonly property bool marksToo: marksTooOf(gameState)
    // The export is offered (not while a Lichess game is open).
    readonly property bool exportOffered: gameState !== null && gameState.exportAvailable === true
    // `Previous` and `Next` go from the mark opened last; they are inactive at the ends.
    readonly property int markIndex: analysisInfo !== null && analysisInfo.markIndex !== null ? analysisInfo.markIndex : -1
    readonly property int markCount: gameState !== null && gameState.marks ? gameState.marks.length : 0
    readonly property int barHeight: 36
    // The game-over panel opens when the game ends while this screen is shown. A game that
    // ended behind the menu, or a restart, does not open it: the result was just read there.
    // `gameOver` of the last state that was not a look: the backend reports false while the user
    // looks, so the end of a look is a change from the value before it (a game that ended while
    // looking opens the panel on `End`; one that was over before the look does not). It is
    // decided from the state message itself, because `gameOver` and `view` change together.
    property bool lastOver: false
    // The export screen was opened from the panel: `Back` shows the panel again.
    property bool panelWasOpen: false
    property bool exportSeen: false
    function updatePanel(): void {
        const s = gameState;
        if (s !== null && s.screen === "export")
            exportSeen = true;
        else if (s !== null && s.screen !== "offline") {
            panelWasOpen = false;
            exportSeen = false;
        }
        const over = s !== null && s.gameOver === true;
        const looking = s !== null && !!s.view;
        const onGame = s !== null && s.screen === "offline" && !looking;
        if (!onGame || !over)
            gameOverPanel.visible = false;
        else if (!lastOver || (panelWasOpen && exportSeen)) {
            gameOverPanel.visible = true;
            panelWasOpen = false;
            exportSeen = false;
        }
        if (!looking)
            lastOver = over;
    }

    // Read from the state itself, like the dirty set below.
    function analysisKindOf(s: var): string {
        const a = s !== null && s.analysis ? s.analysis : null;
        if (a === null)
            return "analyse";
        if (a.state === "running")
            return "stop";
        return a.state === "done" ? "mistakes" : "analyse";
    }

    // The result is complete but the puzzles of the game are still to be made: the row has
    // `Mistakes` and `Analyse`.
    function marksTooOf(s: var): bool {
        const a = s !== null && s.analysis ? s.analysis : null;
        return a !== null && analysisKindOf(s) === "analyse" && a.total > 0 && a.done >= a.total;
    }

    // What the row of buttons shows, as text: the row is redrawn when it changes.
    function buttonsKeyOf(s: var): string {
        if (s === null || !s.view)
            return "live";
        if (s.view.kind !== "archive")
            return "look";
        const a = s.analysis ? s.analysis : null;
        if (s.view.mode === "mistakes") {
            const i = a !== null && a.markIndex !== null ? a.markIndex : -1;
            const n = s.marks ? s.marks.length : 0;
            return "mistakes:" + (i > 0) + ":" + (i >= 0 && i < n - 1);
        }
        const kind = analysisKindOf(s);
        return "archive:" + kind + (marksTooOf(s) ? "+marks" : "") + ":" + (kind !== "analyse" || (a !== null && a.canStart === true && s.moves.length > 0));
    }

    function arrowsKeyOf(s: var): string {
        return s !== null && s.view && s.view.mode === "mistakes" && s.mark ? s.mark.playedUci + " " + s.mark.bestUci : "";
    }

    onCorrectionChanged: {
        if (correction === null || JSON.stringify(correction) !== dismissedCorrection)
            dismissedCorrection = "";
    }

    // The regions, top to bottom (design decision 1): 130 + 96 + 1296 + 96 + 104 + 150 = 1872.
    readonly property int statusHeight: 86
    readonly property int noticeHeight: 44
    readonly property int headerHeight: statusHeight + noticeHeight
    readonly property int playerBarHeight: 96
    readonly property int boardX: 54
    readonly property int boardTop: headerHeight + playerBarHeight
    readonly property int boardSize: 1296
    readonly property int bottomBarTop: boardTop + boardSize
    readonly property int moveListTop: bottomBarTop + playerBarHeight
    readonly property int moveListHeight: 104
    readonly property int buttonRowTop: moveListTop + moveListHeight
    readonly property int buttonRowHeight: 150
    // The colours at the top and at the bottom of the board, and their bars' content.
    readonly property string topColour: gameState !== null && gameState.orientation === "black" ? "white" : "black"
    readonly property string bottomColour: topColour === "white" ? "black" : "white"
    readonly property var players: gameState !== null && gameState.players ? gameState.players : null

    width: 1404
    height: 1872
    color: "white"

    // The areas marked for redraw by the last state message (design decisions 6 and 7): the squares
    // whose piece changed, whether the move list and the status line changed, the bars whose
    // captured pieces, lead, name or rating changed and the clock boxes whose text changed (both by
    // place, `top` and `bottom`). Only these
    // change on the screen; the other squares keep their piece and are not touched.
    property var dirty: ({
            "squares": [],
            "moveList": false,
            "bars": {
                "top": false,
                "bottom": false
            },
            "clocks": {
                "top": false,
                "bottom": false
            },
            "status": false,
            "notice": false
        })
    property var shown: null

    // Read from the state itself (not from the children, whose bindings may not have caught up).
    function snapshotNow(): var {
        const s = gameState;
        return Board.snapshot(s && s.fen ? s.fen : Board.START_FEN, s && s.orientation === "black" ? "black" : "white", s && s.moves ? s.moves : [], s && s.status ? s.status : "", s && s.players ? s.players : null, s && s.notice ? s.notice : "", Board.marks(s ? s.lastMove : null, s ? s.check : null), s && s.view ? s.view.ply : -1, buttonsKeyOf(s), arrowsKeyOf(s), s && s.view && s.view.mode === "mistakes" && s.analysis && s.analysis.evaluation ? s.analysis.evaluation.percent + " " + s.analysis.evaluation.text : "");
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

    // What to do or know now: the largest text, two lines at most. Long texts shrink to 34 px.
    Text {
        id: statusLine

        objectName: "statusLine"
        x: 0
        y: 0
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
        y: screen.statusHeight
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

    // The bar above the board: the colour at the top of it.
    PlayerBar {
        objectName: "barTop"
        x: 0
        y: screen.headerHeight
        player: screen.players !== null ? screen.players[screen.topColour] : null
    }

    // The bar below the board.
    PlayerBar {
        objectName: "barBottom"
        x: 0
        y: screen.bottomBarTop
        player: screen.players !== null ? screen.players[screen.bottomColour] : null
    }

    BoardView {
        id: board

        objectName: "board"
        x: screen.boardX
        y: screen.boardTop
        size: screen.boardSize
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
        x: 24
        y: screen.buttonRowTop
        spacing: 12
        visible: screen.view === null
        width: screen.width - 48
        height: screen.buttonRowHeight
        // The visible buttons share the row: five always, Connect board where the tablet can
        // switch the USB port, and Restart engine while the engine is stopped.
        readonly property int shown: 5 + (screen.boardAvailable ? 1 : 0) + (screen.engineStopped ? 1 : 0)
        readonly property real buttonWidth: (width - 12 * (shown - 1)) / shown

        ScreenButton {
            objectName: "button-menu"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonMenu
            icon: "menu.png"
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
            icon: "moves.png"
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
            icon: "takeback.png"
            onClicked: screen.send({
                    "cmd": "takeBack"
                })
        }

        ScreenButton {
            objectName: "button-resign"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonResign
            icon: "resign.png"
            active: screen.inProgress
            onClicked: confirmResign.visible = true
        }

        ScreenButton {
            objectName: "button-flip"
            width: buttons.buttonWidth
            height: buttons.height
            label: Texts.buttonFlip
            icon: "flip.png"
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
            icon: screen.boardState === "disconnected" ? "board.png" : "board-off.png"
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
            icon: "restart.png"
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
        visible: screen.view !== null && !screen.mistakesMode
        // An archived game has seven buttons of 200 px, centred (eight of 175 px when `Mistakes`
        // and `Analyse` are both there); the look at the running game six that share the row.
        readonly property int archiveButtons: 7 + (screen.marksToo ? 1 : 0) + (screen.exportOffered ? 1 : 0)
        readonly property real buttonWidth: screen.mode === "archive" ? Math.floor(1400 / archiveButtons) : screen.width / 6
        x: screen.mode === "archive" ? (screen.width - 1400) / 2 : 0
        y: screen.buttonRowTop
        width: screen.mode === "archive" ? 1400 : screen.width
        height: screen.buttonRowHeight

        ScreenButton {
            objectName: "step-leave"
            width: stepButtons.buttonWidth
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
            width: stepButtons.buttonWidth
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
            width: stepButtons.buttonWidth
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
            width: stepButtons.buttonWidth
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
            width: stepButtons.buttonWidth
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
            width: stepButtons.buttonWidth
            height: stepButtons.height
            label: Texts.buttonFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }

        // The list of the marked moves, next to `Analyse` while the puzzles are still to be made.
        ScreenButton {
            objectName: "step-mistakes"
            visible: screen.mode === "archive" && screen.marksToo
            width: visible ? stepButtons.buttonWidth : 0
            height: stepButtons.height
            label: Texts.analysisMistakes
            onClicked: screen.send({
                    "cmd": "marksList"
                })
        }

        // The analysis of an archived game: start it, stop it, or look at the marked moves.
        ScreenButton {
            objectName: "step-analysis"
            visible: screen.mode === "archive"
            width: visible ? stepButtons.buttonWidth : 0
            height: stepButtons.height
            label: screen.analysisButton === "stop" ? Texts.analysisStop : (screen.analysisButton === "mistakes" ? Texts.analysisMistakes : Texts.analysisAnalyse)
            active: screen.analysisInfo !== null && screen.viewPlies > 0 && (screen.analysisButton !== "analyse" || screen.analysisInfo.canStart)
            onClicked: screen.send({
                    "cmd": screen.analysisButton === "stop" ? "analysisStop" : (screen.analysisButton === "mistakes" ? "marksList" : "analyse")
                })
        }

        // The export of the archived game, as the viewer shows it (the position is the one on show).
        ScreenButton {
            objectName: "step-export"
            visible: screen.mode === "archive" && screen.exportOffered
            width: visible ? stepButtons.buttonWidth : 0
            height: stepButtons.height
            label: Texts.buttonExport
            onClicked: screen.send({
                    "cmd": "exportOpen"
                })
        }
    }

    // The viewer at a marked move: close, the list, the marks before and after, the steps and
    // `Flip board`.
    Row {
        id: marksButtons

        objectName: "marksButtons"
        visible: screen.mistakesMode
        x: (screen.width - 7 * 200) / 2
        y: screen.buttonRowTop
        width: 7 * 200
        height: screen.buttonRowHeight

        ScreenButton {
            objectName: "marks-close"
            width: 200
            height: marksButtons.height
            label: Texts.buttonClose
            onClicked: screen.send({
                    "cmd": "marksClose"
                })
        }

        ScreenButton {
            objectName: "marks-list"
            width: 200
            height: marksButtons.height
            label: Texts.marksList
            onClicked: screen.send({
                    "cmd": "marksList"
                })
        }

        ScreenButton {
            objectName: "marks-previous"
            width: 200
            height: marksButtons.height
            label: Texts.marksPrevious
            active: screen.markIndex > 0
            onClicked: screen.send({
                    "cmd": "marksStep",
                    "to": "previous"
                })
        }

        ScreenButton {
            objectName: "marks-next"
            width: 200
            height: marksButtons.height
            label: Texts.marksNext
            active: screen.markIndex >= 0 && screen.markIndex < screen.markCount - 1
            onClicked: screen.send({
                    "cmd": "marksStep",
                    "to": "next"
                })
        }

        ScreenButton {
            objectName: "marks-back"
            width: 200
            height: marksButtons.height
            label: Texts.stepBack
            active: screen.viewPly > 0
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "back"
                })
        }

        ScreenButton {
            objectName: "marks-forward"
            width: 200
            height: marksButtons.height
            label: Texts.stepForward
            active: screen.viewPly < screen.viewPlies
            onClicked: screen.send({
                    "cmd": "look",
                    "to": "forward"
                })
        }

        ScreenButton {
            objectName: "marks-flip"
            width: 200
            height: marksButtons.height
            label: Texts.buttonFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }
    }

    // The evaluation of the position shown, for the user: black from the left for their share of
    // the win probability, the number at its end. Only in Mistakes mode.
    Rectangle {
        id: evalBar

        objectName: "evalBar"
        visible: screen.evaluation !== null
        x: 0
        y: screen.moveListTop
        width: screen.width
        height: screen.barHeight
        color: "white"
        border.width: 3
        border.color: "black"
        readonly property real fill: screen.evaluation === null ? 0 : (width - 6) * screen.evaluation.percent / 100
        readonly property bool inside: fill >= number.width + 16

        Rectangle {
            objectName: "evalFill"
            x: 3
            y: 3
            width: evalBar.fill
            height: evalBar.height - 6
            color: "black"
        }

        // The number: in a white box at the end of the fill when it fits there, else after it.
        Rectangle {
            id: numberBox

            objectName: "evalNumber"
            x: evalBar.inside ? 3 + evalBar.fill - number.width - 14 : 3 + evalBar.fill + 6
            y: 5
            width: number.width + 8
            height: evalBar.height - 10
            color: "white"

            Text {
                id: number

                anchors.centerIn: parent
                font.pixelSize: 24
                font.bold: true
                text: screen.evaluation === null ? "" : screen.evaluation.text
            }
        }
    }

    // The arrows of the marked move, over the board; they take no touch.
    ArrowLayer {
        objectName: "arrows"
        x: screen.boardX
        y: screen.boardTop
        width: screen.boardSize
        height: screen.boardSize
        orientation: board.orientation
        played: screen.shownMark !== null ? screen.shownMark.playedUci : ""
        better: screen.shownMark !== null ? screen.shownMark.bestUci : ""
    }

    MoveList {
        id: moveList
        current: screen.view === null ? -1 : screen.view.ply
        marked: screen.mode === "archive" && screen.analysisInfo !== null ? screen.analysisInfo.markedPlies : []
        objectName: "moveList"
        x: 0
        y: screen.moveListTop + (screen.evaluation !== null ? screen.barHeight : 0)
        width: screen.width
        height: screen.moveListHeight - (screen.evaluation !== null ? screen.barHeight : 0)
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
        x: screen.boardX
        y: screen.boardTop
        width: screen.boardSize
        height: screen.boardSize
        result: screen.gameState && screen.gameState.status ? screen.gameState.status : ""
        exportAvailable: screen.gameState !== null && screen.gameState.exportAvailable === true
        onRematch: {
            visible = false;
            screen.send({
                "cmd": "newGame",
                "colour": screen.gameState && screen.gameState.userColour === "black" ? "black" : "white",
                "strength": screen.gameState && screen.gameState.strength ? screen.gameState.strength : State.DEFAULT_STRENGTH
            });
        }
        onLookAtBoard: visible = false
        onExportGame: {
            // Back from the export shows the panel again.
            screen.panelWasOpen = true;
            screen.send({
                "cmd": "exportOpen"
            });
        }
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
