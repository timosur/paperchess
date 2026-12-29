// The whole screen at 1404×1872 portrait: status line, board, buttons, move list (design
// decision 6), and the dialogs on top. It shows what the backend's state message says and sends
// commands; it has no chess rules. `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    // The last state message, or null: then the start position is shown.
    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool inProgress: gameState !== null && gameState.gameInProgress === true
    readonly property bool engineStopped: gameState !== null && gameState.engine === "stopped"
    readonly property string boardState: gameState !== null && gameState.board ? gameState.board : "disconnected"
    readonly property var correction: gameState !== null && gameState.promotionCorrection ? gameState.promotionCorrection : null
    // The correction the user dismissed (so that it does not come back until the next one).
    property string dismissedCorrection: ""

    readonly property int statusHeight: 90
    readonly property int boardSize: 1404
    readonly property int buttonRowHeight: 150
    readonly property int moveListHeight: 228

    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend)
            backend.sendCommand(command);
    }

    function askNewGame(): void {
        if (inProgress)
            confirmNewGame.visible = true;
        else
            openNewGameChoices();
    }

    function openNewGameChoices(): void {
        newGameDialog.reset();
        newGameDialog.visible = true;
    }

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
        font.pixelSize: 34
        text: screen.gameState && screen.gameState.status ? screen.gameState.status : ""
    }

    BoardView {
        id: board

        objectName: "board"
        x: 0
        y: screen.statusHeight
        width: screen.boardSize
        height: screen.boardSize
        fen: screen.gameState && screen.gameState.fen ? screen.gameState.fen : "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        orientation: screen.gameState && screen.gameState.orientation === "black" ? "black" : "white"
        legalMoves: screen.gameState && screen.gameState.legalMoves ? screen.gameState.legalMoves : []
        lastMove: screen.gameState && screen.gameState.lastMove ? screen.gameState.lastMove : null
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
        y: screen.statusHeight + screen.boardSize
        width: screen.width
        height: screen.buttonRowHeight

        ScreenButton {
            objectName: "button-newGame"
            width: buttons.width / buttons.children.length
            height: buttons.height
            label: Texts.buttonNewGame
            onClicked: screen.askNewGame()
        }

        ScreenButton {
            objectName: "button-takeBack"
            width: buttons.width / buttons.children.length
            height: buttons.height
            label: Texts.buttonTakeBack
            onClicked: screen.send({
                    "cmd": "takeBack"
                })
        }

        ScreenButton {
            objectName: "button-resign"
            width: buttons.width / buttons.children.length
            height: buttons.height
            label: Texts.buttonResign
            active: screen.inProgress
            onClicked: confirmResign.visible = true
        }

        ScreenButton {
            objectName: "button-flip"
            width: buttons.width / buttons.children.length
            height: buttons.height
            label: Texts.buttonFlip
            onClicked: screen.send({
                    "cmd": "flip"
                })
        }

        ScreenButton {
            objectName: "button-board"
            width: buttons.width / buttons.children.length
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
            width: visible ? buttons.width / buttons.children.length : 0
            height: buttons.height
            label: Texts.buttonRestartEngine
            onClicked: screen.send({
                    "cmd": "restartEngine"
                })
        }
    }

    MoveList {
        id: moveList

        objectName: "moveList"
        x: 0
        y: screen.statusHeight + screen.boardSize + screen.buttonRowHeight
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

    ConfirmDialog {
        id: confirmNewGame

        objectName: "confirmNewGame"
        anchors.fill: parent
        question: Texts.confirmNewGame
        yesLabel: Texts.confirmNewGameYes
        onAccepted: {
            visible = false;
            screen.openNewGameChoices();
        }
        onCancelled: visible = false
    }

    NewGameDialog {
        id: newGameDialog

        objectName: "newGameDialog"
        anchors.fill: parent
        onAccepted: (colour, strength) => {
            visible = false;
            screen.send({
                "cmd": "newGame",
                "colour": colour,
                "strength": strength
            });
        }
        onCancelled: visible = false
    }
}
