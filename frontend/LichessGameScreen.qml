// The Lichess game screen at 1404×1872 (lichess-play, design decision 14): the status and notice
// strip, the player bar of the colour at the top of the board (`PlayerBar.qml`, with its clock box),
// a 1296 px board (162 px squares), the bar below it, the info strip, and a row of four buttons of
// 330 px. The bars follow the board, so `Flip board` swaps them with their clocks. `Resign` and `Abort` ask in
// place: the row becomes `Yes, …` and `No`, the info strip the question; the board and the clocks
// stay. It shows what the backend's state says (the `lichess` object and the usual game fields)
// and has no chess rules and no move list. Nothing is animated; a clock tick changes one box.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts
import "Board.js" as Board
import "GameGeometry.js" as Geo

Rectangle {
    id: screen
    // A full-screen dialog covers the header and its Back button (menu-navigation N3).
    readonly property bool modalOpen: promotionPicker.visible
    z: modalOpen ? 2 : 0

    // The root is transparent above the header, so a full-screen dialog does not paint over it.
    Rectangle { x: 0; y: 148; width: parent.width; height: parent.height - 148; color: "white" }

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "game"
    // The `lichess` object, or an empty one while there is no game to show yet.
    readonly property var info: lichessOf(gameState)
    readonly property bool canDone: info !== null && info.canDone === true
    readonly property bool canAbort: info !== null && info.canAbort === true
    readonly property bool canResign: info !== null && info.canResign === true
    readonly property bool canOfferDraw: info !== null && info.canOfferDraw === true
    readonly property bool opponentOffers: info !== null && info.opponentOffersDraw === true
    readonly property bool signInAgain: info !== null && info.signInAgain === true
    // The bars follow the board: the colour at its top, and both sides' content (`players`).
    readonly property string topColour: gameState !== null && gameState.orientation === "black" ? "white" : "black"
    readonly property string bottomColour: topColour === "white" ? "black" : "white"
    readonly property var players: gameState !== null && gameState.players ? gameState.players : null
    readonly property string boardState: gameState !== null && gameState.board ? gameState.board : "disconnected"
    readonly property bool boardAvailable: gameState !== null && gameState.boardAvailable === true

    // `resign` or `abort` while the question is asked, else "". The question goes when the game
    // ends or the choice is no longer there (any server event that ends the game closes it).
    property string confirm: ""
    readonly property bool asking: confirm === "resign" ? canResign : (confirm === "abort" ? canAbort : false)
    // A new game (another screen, or no game) starts without a question.
    onOpenChanged: confirm = ""

    // The areas marked for redraw by the last state message (design decision 14): the squares
    // whose piece changed, the status and notice lines, the bars, the clock box(es) whose text or
    // inversion changed, the info strip and the row of buttons.
    property var dirty: ({
            "squares": [],
            "status": false,
            "notice": false,
            "bars": {
                "top": false,
                "bottom": false
            },
            "clocks": {
                "top": false,
                "bottom": false
            },
            "infoStrip": false,
            "buttons": false
        })
    property var shown: null

    // The opponent's offer stands: `Accept draw` and `Decline` take the whole strip, and the offer's
    // text goes to the notice line.
    readonly property bool offerShown: opponentOffers && !asking && !canDone
    readonly property string noticeText: offerShown ? info.info : (gameState && gameState.notice ? gameState.notice : "")

    // A pawn rests on the last rank of the board: the picker is shown for it (`from` + `to`, or "").
    readonly property string boardPromotion: info !== null && info.promotion ? info.promotion.from + info.promotion.to : ""
    onBoardPromotionChanged: {
        if (boardPromotion !== "") {
            promotionPicker.from = boardPromotion.substring(0, 2);
            promotionPicker.to = boardPromotion.substring(2, 4);
            promotionPicker.visible = true;
        } else {
            promotionPicker.visible = false;
        }
    }

    // What the info strip shows: the question while one is asked, else the backend's text.
    readonly property string infoText: asking ? (confirm === "resign" ? Texts.gameResignQuestion : Texts.gameAbortQuestion) : (info !== null ? info.info : "")

    // The `lichess` object of a state when it is a game's (State.js always makes it whole), else null.
    function lichessOf(s: var): var {
        return s && s.lichess && s.lichess.clocks ? s.lichess : null;
    }

    // Whether a question is asked about state `l` (the same rule as `asking`).
    function askingOf(l: var, what: string): bool {
        if (l === null)
            return false;
        return what === "resign" ? l.canResign === true : (what === "abort" ? l.canAbort === true : false);
    }

    // Read from the state itself (not from the children, whose bindings may not have caught up).
    function snapshotNow(): var {
        const s = gameState;
        const l = lichessOf(s);
        const asked = askingOf(l, confirm);
        const offer = l !== null && l.opponentOffersDraw === true && !asked && l.canDone !== true;
        const notice = offer ? l.info : (s && s.notice ? s.notice : "");
        const info = asked ? (confirm === "resign" ? Texts.gameResignQuestion : Texts.gameAbortQuestion) : (l ? l.info : "");
        const keys = l ? [l.canAbort, l.canResign, l.canOfferDraw, l.opponentOffersDraw, l.canDone, l.signInAgain, asked, s.board, s.boardAvailable] : [];
        const snap = Board.gameSnapshot(s && s.fen ? s.fen : Board.START_FEN, s && s.orientation === "black" ? "black" : "white", Board.marks(s ? s.lastMove : null, s ? s.check : null), s && s.status ? s.status : "", notice, s && s.players ? s.players : null, info, keys.join(":"));
        snap.back = s && s.back ? s.back : "none";
        return snap;
    }

    function markDirty(): void {
        const now = snapshotNow();
        dirty = Board.gameDirtySet(shown, now);
        // Back's own rectangle is redrawn when its state changes (menu-navigation, task 6.1).
        dirty.back = shown === null || shown.back !== now.back;
        shown = now;
    }

    onGameStateChanged: {
        // A server event that ends the game closes the question, in the same message.
        if (confirm !== "" && !askingOf(lichessOf(gameState), confirm))
            confirm = "";
        markDirty();
    }

    function ask(what: string): void {
        confirm = what;
        markDirty();
    }
    Component.onCompleted: {
        if (shown === null)
            markDirty();
    }

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    visible: open
    width: 1404
    height: 1872
    color: "transparent"

    // The regions, as the game screen (menu-navigation, design decision 2): the header holds the
    // status and notice lines, then 96 + 1280 + 96 + 100 + 152 = 1724, to 1872.
    readonly property int headerHeight: Geo.HEADER
    readonly property int playerBarHeight: Geo.BAR
    readonly property int boardX: Geo.BOARD_X
    readonly property int boardTop: headerHeight + playerBarHeight
    readonly property int boardSize: Geo.BOARD
    readonly property int bottomBarTop: boardTop + boardSize
    readonly property int stripTop: bottomBarTop + playerBarHeight
    readonly property int buttonRowTop: stripTop + Geo.STRIP
    readonly property int buttonRowHeight: Geo.ROW

    // The status and notice lines sit in the header (Main.qml); nothing of this screen is drawn
    // in y 0–148.

    // ---- the bar above the board: the colour at the top of it ----

    PlayerBar {
        objectName: "barTop"
        x: 0
        y: screen.headerHeight
        player: screen.players !== null ? screen.players[screen.topColour] : null
    }

    BoardView {
        id: board

        objectName: "gameBoard"
        x: screen.boardX
        y: screen.boardTop
        size: screen.boardSize
        fen: screen.gameState && screen.gameState.fen ? screen.gameState.fen : Board.START_FEN
        orientation: screen.gameState && screen.gameState.orientation === "black" ? "black" : "white"
        marks: Board.marks(screen.gameState ? screen.gameState.lastMove : null, screen.gameState ? screen.gameState.check : null)
        legalMoves: screen.gameState && screen.gameState.legalMoves ? screen.gameState.legalMoves : []
        onFenChanged: promotionPicker.visible = false
        onLegalKeyChanged: promotionPicker.visible = false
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

    // ---- the bar below the board ----

    PlayerBar {
        objectName: "barBottom"
        x: 0
        y: screen.bottomBarTop
        player: screen.players !== null ? screen.players[screen.bottomColour] : null
    }

    // ---- the info strip ----

    // The kind of game and the last move; the opponent's draw offer; the question of a confirm;
    // or the end of a game. Narrower while a button shares the strip.
    Text {
        objectName: "infoStrip"
        visible: !screen.offerShown
        x: 24
        y: screen.stripTop
        width: screen.signInAgain && !screen.asking ? 660 : 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        font.pixelSize: screen.asking ? 44 : 30
        text: screen.infoText
    }

    ScreenButton {
        objectName: "game-draw-accept"
        visible: screen.offerShown
        x: 24
        y: screen.stripTop
        width: 672
        height: 100
        label: Texts.gameAcceptDraw
        onClicked: screen.send({
                "cmd": "drawAccept"
            })
    }

    ScreenButton {
        objectName: "game-draw-decline"
        visible: screen.offerShown
        x: 708
        y: screen.stripTop
        width: 672
        height: 100
        label: Texts.gameDeclineDraw
        onClicked: screen.send({
                "cmd": "drawDecline"
            })
    }

    ScreenButton {
        objectName: "game-signin"
        visible: screen.signInAgain && !screen.asking
        x: 708
        y: screen.stripTop
        width: 672
        height: 100
        label: Texts.lichessSignInAgain
        onClicked: screen.send({
                "cmd": "signIn"
            })
    }

    // ---- the buttons (y 1720–1872), sharing the 1356 px row ----

    // How many of the row's buttons are shown, and their width: Resign or Abort, Offer draw,
    // Flip board, and Connect board where the tablet can switch the USB port.
    readonly property int rowCount: screen.asking ? 2 : (screen.canDone ? 0 : 3 + (screen.boardAvailable ? 1 : 0))
    // Integer widths that with the 12 px gaps fill the 1356 px row exactly.
    readonly property var rowWidths: Geo.buttonRowWidths(1356, Math.max(rowCount, 1), 12)

    // The x of the row's k-th button.
    function buttonX(k) {
        let x = 24;
        for (let i = 0; i < k; i++)
            x += rowWidths[i] + 12;
        return x;
    }

    ScreenButton {
        objectName: "game-resign"
        visible: !screen.canDone && !screen.asking && !screen.canAbort
        x: 24
        y: screen.buttonRowTop
        width: screen.rowWidths[0]
        height: screen.buttonRowHeight
        label: Texts.gameResign
        icon: "resign.png"
        active: screen.canResign
        onClicked: screen.ask("resign")
    }

    ScreenButton {
        objectName: "game-abort"
        visible: !screen.canDone && !screen.asking && screen.canAbort
        x: 24
        y: screen.buttonRowTop
        width: screen.rowWidths[0]
        height: screen.buttonRowHeight
        label: Texts.gameAbort
        icon: "abort.png"
        onClicked: screen.ask("abort")
    }

    ScreenButton {
        objectName: "game-draw"
        visible: !screen.canDone && !screen.asking
        x: screen.buttonX(1)
        y: screen.buttonRowTop
        width: screen.rowWidths[1]
        height: screen.buttonRowHeight
        label: Texts.gameOfferDraw
        icon: "draw.png"
        active: screen.canOfferDraw
        onClicked: screen.send({
                "cmd": "drawOffer"
            })
    }

    ScreenButton {
        objectName: "game-flip"
        visible: !screen.canDone && !screen.asking
        x: screen.buttonX(2)
        y: screen.buttonRowTop
        width: screen.rowWidths[2]
        height: screen.buttonRowHeight
        label: Texts.buttonFlip
        icon: "flip.png"
        onClicked: screen.send({
                "cmd": "flip"
            })
    }

    ScreenButton {
        objectName: "game-board"
        visible: !screen.canDone && !screen.asking && screen.boardAvailable
        x: screen.buttonX(3)
        y: screen.buttonRowTop
        width: screen.rowWidths[3]
        height: screen.buttonRowHeight
        label: screen.boardState === "disconnected" ? Texts.buttonConnectBoard : Texts.buttonDisconnectBoard
        icon: screen.boardState === "disconnected" ? "board.png" : "board-off.png"
        onClicked: screen.send({
                "cmd": screen.boardState === "disconnected" ? "connectBoard" : "disconnectBoard"
            })
    }

    // The in-place confirm view: the row is replaced, the board and the clocks stay.
    ScreenButton {
        objectName: "game-yes"
        visible: screen.asking
        x: 24
        y: screen.buttonRowTop
        width: 672
        height: screen.buttonRowHeight
        label: screen.confirm === "abort" ? Texts.gameYesAbort : Texts.gameYesResign
        onClicked: {
            const cmd = screen.confirm;
            screen.ask("");
            screen.send({
                "cmd": cmd
            });
        }
    }

    ScreenButton {
        objectName: "game-no"
        visible: screen.asking
        x: 708
        y: screen.buttonRowTop
        width: 672
        height: screen.buttonRowHeight
        label: Texts.gameNo
        onClicked: screen.ask("")
    }

    // After the end (or a game the app cannot play) the header's Back button leaves for
    // `New game` with Lichess chosen; there is no `Done` here any more.

    PromotionPicker {
        id: promotionPicker

        objectName: "gamePromotionPicker"
        anchors.fill: parent
        colour: screen.gameState && screen.gameState.userColour === "black" ? "black" : "white"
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
}
