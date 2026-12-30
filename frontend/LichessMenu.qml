// The Lichess menu (lichess-auth, design decision 14): sign in, or what a signed-in user can do.
// It shows what the backend's `lichess` object says and sends commands. `Play a game` sends `play`
// once `playEnabled` is set (with the game screen, section 5: until then a matched game would lead
// to a screen that cannot show it, so the button is shown greyed). `Puzzles` has no command yet.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: menu

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property var info: gameState && gameState.lichess ? gameState.lichess : null
    readonly property bool open: gameState !== null && gameState.screen === "lichessMenu" && info !== null
    readonly property bool signedIn: info !== null && info.account === "in"
    readonly property bool expired: info !== null && info.account === "expired"
    // The one switch for `Play a game`: section 5 (the game screen) turns it on.
    readonly property bool playEnabled: false

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    Text {
        objectName: "lichessStatus"
        x: 24
        y: 0
        width: 1356
        height: 130
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        elide: Text.ElideRight
        font.pixelSize: 34
        text: menu.info ? menu.info.status : ""
    }

    Text {
        objectName: "lichessTitle"
        x: 24
        y: 140
        width: 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        text: Texts.lichessTitle
    }

    Text {
        objectName: "lichessText"
        x: 24
        y: 245
        width: 1356
        height: 70
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        font.pixelSize: 34
        text: menu.info ? menu.info.text : ""
    }

    // A refusal from the backend (a game that could not start), in the style of the start menu.
    Text {
        objectName: "lichessNotice"
        x: 24
        y: 1120
        width: 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        elide: Text.ElideRight
        font.pixelSize: 28
        font.italic: true
        text: menu.gameState ? (menu.gameState.notice || "") : ""
    }

    ScreenButton {
        objectName: "lichess-signin"
        visible: !menu.signedIn
        x: 24
        y: 330
        width: 1356
        height: 160
        active: menu.gameState !== null
        label: menu.expired ? Texts.lichessSignInAgain : Texts.lichessSignIn
        onClicked: menu.send({
                "cmd": "signIn"
            })
    }

    ScreenButton {
        objectName: "lichess-play"
        visible: menu.signedIn
        x: 24
        y: 330
        width: 1356
        height: 160
        active: menu.playEnabled && menu.gameState !== null
        label: Texts.lichessPlay
        onClicked: menu.send({
                "cmd": "play"
            })
    }

    ScreenButton {
        objectName: "lichess-puzzles"
        visible: menu.signedIn
        x: 24
        y: 530
        width: 1356
        height: 160
        active: false
        label: Texts.lichessPuzzles
    }

    ScreenButton {
        objectName: "lichess-signout"
        visible: menu.signedIn
        x: 24
        y: 730
        width: 1356
        height: 160
        active: menu.gameState !== null
        label: Texts.lichessSignOut
        onClicked: menu.send({
                "cmd": "signOut"
            })
    }

    ScreenButton {
        objectName: "lichess-back"
        x: 24
        y: menu.signedIn ? 930 : 530
        width: 1356
        height: 160
        active: menu.gameState !== null
        label: Texts.lichessBack
        onClicked: menu.send({
                "cmd": "lichessBack"
            })
    }
}
