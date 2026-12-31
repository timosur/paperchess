// The Lichess game screen at 1404×1872 (lichess-play, design decision 14): the status and notice
// strip, the opponent's bar with its clock box, a 1296 px board (162 px squares), the own bar and
// clock box, the info strip, and a row of four buttons of 330 px. `Resign` and `Abort` ask in
// place: the row becomes `Yes, …` and `No`, the info strip the question; the board and the clocks
// stay. It shows what the backend's state says (the `lichess` object and the usual game fields)
// and has no chess rules and no move list. Nothing is animated; a clock tick changes one box.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts
import "Board.js" as Board

Rectangle {
    id: screen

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
    readonly property string running: info !== null && info.running ? info.running : ""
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
            "opponent": false,
            "own": false,
            "clocks": {
                "opponent": false,
                "own": false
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
        const clocks = l ? l.clocks : {
            "opponent": "",
            "own": ""
        };
        const asked = askingOf(l, confirm);
        const offer = l !== null && l.opponentOffersDraw === true && !asked && l.canDone !== true;
        const notice = offer ? l.info : (s && s.notice ? s.notice : "");
        const info = asked ? (confirm === "resign" ? Texts.gameResignQuestion : Texts.gameAbortQuestion) : (l ? l.info : "");
        const keys = l ? [l.canAbort, l.canResign, l.canOfferDraw, l.opponentOffersDraw, l.canDone, l.signInAgain, asked, s.board, s.boardAvailable] : [];
        return Board.gameSnapshot(s && s.fen ? s.fen : Board.START_FEN, s && s.orientation === "black" ? "black" : "white", Board.marks(s ? s.lastMove : null, s ? s.check : null), s && s.status ? s.status : "", notice, l ? l.opponent : "", l ? l.own : "", clocks, l ? l.running : null, info, keys.join(":"));
    }

    function markDirty(): void {
        const now = snapshotNow();
        dirty = Board.gameDirtySet(shown, now);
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
    color: "white"

    // What to do or know now: two lines at most, shrinking to 34 px.
    Text {
        objectName: "gameStatus"
        x: 0
        y: 0
        width: screen.width
        height: 86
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

    // What does not stop play: the lock notice (`Offline play will be available again in …`).
    Text {
        objectName: "gameNotice"
        visible: text !== ""
        x: 0
        y: 86
        width: screen.width
        height: 44
        leftPadding: 24
        rightPadding: 24
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: screen.noticeText
    }

    // ---- the opponent's bar ----

    Text {
        objectName: "opponentBar"
        x: 24
        y: 130
        width: 980
        height: 96
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 44
        text: screen.info !== null ? screen.info.opponent : ""
    }

    // The box of the side to move is drawn inverted (white on black): the turn is visible
    // without colour.
    Rectangle {
        objectName: "clockOpponent"
        x: 1020
        y: 130
        width: 360
        height: 96
        color: screen.running === "opponent" ? "black" : "white"
        border.width: 3
        border.color: "black"

        Text {
            objectName: "clockOpponentText"
            anchors.fill: parent
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 56
            font.bold: true
            color: screen.running === "opponent" ? "white" : "black"
            text: screen.info !== null ? screen.info.clocks.opponent : ""
        }
    }

    BoardView {
        id: board

        objectName: "gameBoard"
        x: 54
        y: 226
        size: 1296
        fen: screen.gameState && screen.gameState.fen ? screen.gameState.fen : Board.START_FEN
        orientation: screen.gameState && screen.gameState.orientation === "black" ? "black" : "white"
        marks: Board.marks(screen.gameState ? screen.gameState.lastMove : null, screen.gameState ? screen.gameState.check : null)
        legalMoves: screen.gameState && screen.gameState.legalMoves ? screen.gameState.legalMoves : []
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

    // ---- the own bar ----

    Text {
        objectName: "ownBar"
        x: 24
        y: 1522
        width: 980
        height: 96
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 44
        text: screen.info !== null ? screen.info.own : ""
    }

    Rectangle {
        objectName: "clockOwn"
        x: 1020
        y: 1522
        width: 360
        height: 96
        color: screen.running === "own" ? "black" : "white"
        border.width: 3
        border.color: "black"

        Text {
            objectName: "clockOwnText"
            anchors.fill: parent
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 56
            font.bold: true
            color: screen.running === "own" ? "white" : "black"
            text: screen.info !== null ? screen.info.clocks.own : ""
        }
    }

    // ---- the info strip (y 1618–1722) ----

    // The kind of game and the last move; the opponent's draw offer; the question of a confirm;
    // or the end of a game. Narrower while a button shares the strip.
    Text {
        objectName: "infoStrip"
        visible: !screen.offerShown
        x: 24
        y: 1618
        width: screen.signInAgain && !screen.asking ? 660 : 1356
        height: 104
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
        y: 1620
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
        y: 1620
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
        y: 1620
        width: 672
        height: 100
        label: Texts.lichessSignInAgain
        onClicked: screen.send({
                "cmd": "signIn"
            })
    }

    // ---- the buttons (y 1722–1872): 4 × 330 px, gaps of 12 px ----

    ScreenButton {
        objectName: "game-resign"
        visible: !screen.canDone && !screen.asking && !screen.canAbort
        x: 24
        y: 1722
        width: 330
        height: 150
        label: Texts.gameResign
        active: screen.canResign
        onClicked: screen.ask("resign")
    }

    ScreenButton {
        objectName: "game-abort"
        visible: !screen.canDone && !screen.asking && screen.canAbort
        x: 24
        y: 1722
        width: 330
        height: 150
        label: Texts.gameAbort
        onClicked: screen.ask("abort")
    }

    ScreenButton {
        objectName: "game-draw"
        visible: !screen.canDone && !screen.asking
        x: 366
        y: 1722
        width: 330
        height: 150
        label: Texts.gameOfferDraw
        active: screen.canOfferDraw
        onClicked: screen.send({
                "cmd": "drawOffer"
            })
    }

    ScreenButton {
        objectName: "game-flip"
        visible: !screen.canDone && !screen.asking
        x: 708
        y: 1722
        width: 330
        height: 150
        label: Texts.buttonFlip
        onClicked: screen.send({
                "cmd": "flip"
            })
    }

    ScreenButton {
        objectName: "game-board"
        visible: !screen.canDone && !screen.asking && screen.boardAvailable
        x: 1050
        y: 1722
        width: 330
        height: 150
        label: screen.boardState === "disconnected" ? Texts.buttonConnectBoard : Texts.buttonDisconnectBoard
        onClicked: screen.send({
                "cmd": screen.boardState === "disconnected" ? "connectBoard" : "disconnectBoard"
            })
    }

    // The in-place confirm view: the row is replaced, the board and the clocks stay.
    ScreenButton {
        objectName: "game-yes"
        visible: screen.asking
        x: 24
        y: 1722
        width: 672
        height: 150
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
        y: 1722
        width: 672
        height: 150
        label: Texts.gameNo
        onClicked: screen.ask("")
    }

    // After the end (or a game the app cannot play): `Done` leaves for the Lichess menu.
    ScreenButton {
        objectName: "game-done"
        visible: screen.canDone
        x: 24
        y: 1722
        width: 1356
        height: 150
        label: Texts.gameDone
        onClicked: screen.send({
                "cmd": "done"
            })
    }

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
