// `New game` (menu-navigation, design decision 1): the opponent choice `Stockfish` | `Lichess` and
// the panel of the chosen one, in the same area for both, so nothing moves when the choice
// changes. Stockfish is chosen when the screen opens; after a Lichess game the backend says so
// (`setupLichess`). Choosing Lichess sends nothing while signed out. Laid out at 1404×1872
// under the header. It shows what the backend's state message says and sends commands; `backend`
// is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: setup
    // A full-screen dialog covers the header and its Back button (menu-navigation N3).
    readonly property bool modalOpen: confirmNewGame.visible || keepFailed.visible
    z: modalOpen ? 2 : 0

    // The root is transparent above the header, so a full-screen dialog does not paint over it.
    Rectangle { x: 0; y: 148; width: parent.width; height: parent.height - 148; color: "white" }

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    readonly property bool open: gameState !== null && gameState.screen === "setup"
    readonly property var info: ready && gameState.lichess ? gameState.lichess : null
    readonly property bool signedIn: info !== null && info.account === "in"
    readonly property bool expired: info !== null && info.account === "expired"
    readonly property bool inProgress: ready && gameState.gameInProgress === true

    // The opponent chosen: `stockfish` (default) or `lichess`.
    property string opponent: "stockfish"
    // The Stockfish choices, preselected as on the old menu.
    property string colour: "white"
    property int strength: 1800
    property bool seeded: false

    visible: open
    width: 1404
    height: 1872
    color: "transparent"

    function seed(): void {
        if (seeded || gameState === null || gameState.screen !== "setup")
            return;
        seeded = true;
        opponent = gameState.setupLichess === true ? "lichess" : "stockfish";
        colour = gameState.userColour === "black" ? "black" : "white";
        strength = gameState.strength;
    }

    onOpenChanged: {
        seeded = false;
        seed();
    }
    onGameStateChanged: seed()
    Component.onCompleted: seed()

    function send(command: var): void {
        if (backend && ready)
            backend.sendCommand(command);
    }

    function startGame(): void {
        send({
            "cmd": "newGame",
            "colour": colour === "random" ? (Math.random() < 0.5 ? "white" : "black") : colour,
            "strength": strength
        });
    }

    Text {
        objectName: "setupNotice"
        x: 72
        y: 156
        width: 1260
        height: 70
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: setup.ready ? setup.gameState.notice : ""
    }

    // The opponent choice: the chosen one is white on black; nothing moves when it changes.
    ScreenButton {
        objectName: "choice-stockfish"
        x: 72
        y: 236
        width: 620
        height: 140
        active: setup.ready
        chosen: setup.opponent === "stockfish"
        label: Texts.opponentStockfish
        onClicked: setup.opponent = "stockfish"
    }

    ScreenButton {
        objectName: "choice-lichess"
        x: 712
        y: 236
        width: 620
        height: 140
        active: setup.ready
        chosen: setup.opponent === "lichess"
        label: Texts.opponentLichess
        onClicked: {
            setup.opponent = "lichess";
            setup.send({
                "cmd": "lichess"
            });
        }
    }

    // ---- the Stockfish panel ----

    Text {
        objectName: "setupColourHeading"
        visible: setup.opponent === "stockfish"
        x: 72
        y: 416
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: Texts.colourHeading
    }

    Repeater {
        model: [
            {
                "name": "white",
                "label": Texts.colourWhite
            },
            {
                "name": "black",
                "label": Texts.colourBlack
            },
            {
                "name": "random",
                "label": Texts.colourRandom
            }
        ]

        ScreenButton {
            id: colourButton

            required property var modelData
            required property int index

            objectName: "choice-" + modelData.name
            visible: setup.opponent === "stockfish"
            x: 72 + index * 427
            y: 476
            width: 406
            height: 140
            active: setup.ready
            chosen: setup.colour === modelData.name
            label: modelData.label
            onClicked: setup.colour = modelData.name
        }
    }

    Text {
        objectName: "setupStrengthHeading"
        visible: setup.opponent === "stockfish"
        x: 72
        y: 646
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: Texts.strengthHeading
    }

    Repeater {
        model: Texts.levels

        ScreenButton {
            id: level

            required property var modelData
            required property int index

            objectName: "level-" + modelData.label
            visible: setup.opponent === "stockfish"
            x: 72 + index * 212
            y: 706
            width: 200
            height: 140
            active: setup.ready
            chosen: setup.strength === modelData.strength
            label: modelData.label
            onClicked: setup.strength = modelData.strength
        }
    }

    Text {
        objectName: "strengthNote"
        visible: setup.opponent === "stockfish"
        x: 72
        y: 856
        width: 1260
        height: 32
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 22
        elide: Text.ElideRight
        text: Texts.strengthNote
    }

    ScreenButton {
        objectName: "setup-start"
        visible: setup.opponent === "stockfish"
        x: 72
        y: 916
        width: 1260
        height: 160
        active: setup.ready
        label: Texts.start
        onClicked: {
            if (setup.inProgress)
                confirmNewGame.visible = true;
            else
                setup.startGame();
        }
    }

    // ---- the Lichess panel ----

    // The account line: `Signed in as <name>`, `Not signed in. Needs Wi-Fi.` or the expired text.
    Text {
        objectName: "lichessAccount"
        visible: setup.opponent === "lichess"
        x: 72
        y: 416
        width: 1260
        height: 100
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        font.pixelSize: 34
        text: setup.opponent === "lichess" ? (setup.signedIn ? (setup.info && setup.info.text !== "" ? setup.info.text : "Signed in as " + (setup.info ? setup.info.name : "")) : (setup.expired ? (setup.info ? setup.info.text : "") : Texts.lichessNeedsWifi)) : ""
    }

    // The one action: `Sign in to Lichess`, `Sign in again` or `Find a game`.
    ScreenButton {
        objectName: "lichess-action"
        visible: setup.opponent === "lichess"
        x: 72
        y: 536
        width: 1260
        height: 160
        active: setup.ready
        label: setup.expired ? Texts.lichessSignInAgain : (setup.signedIn ? Texts.lichessPlay : Texts.lichessSignIn)
        onClicked: setup.send({
                "cmd": setup.signedIn ? "play" : "signIn"
            })
    }

    Text {
        objectName: "lichessNote"
        visible: setup.opponent === "lichess"
        x: 72
        y: 716
        width: 1260
        height: 100
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        maximumLineCount: 3
        elide: Text.ElideRight
        font.pixelSize: 28
        minimumPixelSize: 22
        fontSizeMode: Text.Fit
        font.italic: true
        text: setup.opponent !== "lichess" ? "" : (setup.info && setup.info.status !== "" ? setup.info.status : (!setup.signedIn ? Texts.lichessNothingSent : ""))
    }

    ScreenButton {
        objectName: "lichess-signout"
        visible: setup.opponent === "lichess"
        x: 72
        y: 836
        width: 1260
        height: 120
        active: setup.ready && setup.signedIn
        label: Texts.lichessSignOut
        onClicked: setup.send({
                "cmd": "signOut"
            })
    }

    ConfirmDialog {
        id: confirmNewGame

        objectName: "confirmNewGame"
        anchors.fill: parent
        question: Texts.confirmNewGame
        yesLabel: Texts.confirmNewGameYes
        onAccepted: {
            visible = false;
            setup.startGame();
        }
        onCancelled: visible = false
    }

    // The old game could not be added to Recent games: the backend waits for the answer.
    ConfirmDialog {
        id: keepFailed
        objectName: "confirmKeepFailed"
        anchors.fill: parent
        visible: setup.gameState !== null && setup.gameState.keepFailed === true
        question: Texts.confirmKeepFailed
        yesLabel: Texts.confirmNewGameYes
        onAccepted: setup.send({
                "cmd": "confirmNewGame"
            })
        onCancelled: setup.send({
                "cmd": "cancelNewGame"
            })
    }
}
