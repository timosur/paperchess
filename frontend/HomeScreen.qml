// The home screen (menu-navigation, design decision 1): three group buttons, `Play`, `Practice`
// and `Games`, and the notice line, laid out at 1404×1872 under the header (which Main.qml draws;
// it shows no Back here). The saved game is named on `Play`'s button. It shows what the
// backend's state message says and sends commands; `backend` is Backend.qml, or a stand-in in the
// tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: home

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool ready: gameState !== null
    readonly property bool open: gameState === null || gameState.screen === "menu"
    readonly property bool gameOver: ready && gameState.gameOver === true
    readonly property bool inProgress: ready && gameState.gameInProgress === true
    readonly property bool hasGame: inProgress || gameOver

    visible: open
    width: 1404
    height: 1872
    color: "white"

    function send(command: var): void {
        if (backend && ready)
            backend.sendCommand(command);
    }

    // The save, the archive and the board notices, as the old menu had them.
    Text {
        objectName: "homeNotice"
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
        text: home.ready ? home.gameState.notice : ""
    }

    ScreenButton {
        objectName: "home-play"
        x: 72
        y: 250
        width: 1260
        height: 300
        active: home.ready
        icon: "play.png"
        label: Texts.homePlay + "\n" + (!home.hasGame ? Texts.menuNewGame : (home.gameOver ? home.gameState.status : Texts.continueLine(home.gameState.opponent, home.gameState.moves.length)))
        onClicked: home.send({
                "cmd": "openPlay"
            })
    }

    ScreenButton {
        objectName: "home-practice"
        x: 72
        y: 590
        width: 1260
        height: 300
        active: home.ready
        icon: "practice.png"
        label: Texts.homePractice + "\n" + (home.ready && home.gameState.puzzleMenu && home.gameState.puzzleMenu.progress ? home.gameState.puzzleMenu.progress : Texts.notTriedYet)
        onClicked: home.send({
                "cmd": "openPractice"
            })
    }

    ScreenButton {
        objectName: "home-games"
        x: 72
        y: 930
        width: 1260
        height: 300
        active: home.ready
        icon: "games.png"
        label: Texts.homeGames + "\n" + (home.ready && !home.gameState.recentUnreadable ? Texts.recentCountLine(home.gameState.recentCount) : Texts.recentUnreadable)
        onClicked: home.send({
                "cmd": "openGames"
            })
    }
}
