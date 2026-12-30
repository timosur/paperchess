// The seek screen (lichess-seek, design decision 14): the choice `Casual` / `Rated`, five time
// controls and `Back`; while a seek is open `Looking for an opponent…` and `Cancel seek`. It shows
// what the backend's `lichess` object says and sends `seek`, `seekCancel`, `seekBack` and `signIn`.
// The choice `Casual` / `Rated` is not remembered: every visit starts as `Casual`.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null
    // The casual / rated choice of this visit.
    property bool rated: false

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property var info: gameState && gameState.lichess ? gameState.lichess : null
    readonly property bool open: gameState !== null && gameState.screen === "seek" && info !== null
    readonly property bool waiting: open && info.phase === "waiting"
    readonly property bool locked: open && info.phase === "locked"
    readonly property bool choosing: open && !waiting && !locked
    readonly property bool signInAgain: open && info.signInAgain === true
    // The mode that is shown: the seek's own while one is open, else the choice.
    readonly property bool shownRated: waiting ? info.rated === true : rated

    visible: open
    width: 1404
    height: 1872
    color: "white"

    // A new visit starts as `Casual`.
    onOpenChanged: {
        if (!open)
            rated = false;
    }

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    Text {
        objectName: "seekStatus"
        x: 24
        y: 0
        width: 1356
        height: 130
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
        elide: Text.ElideRight
        font.pixelSize: 34
        text: screen.info ? screen.info.status : ""
    }

    Text {
        objectName: "seekTitle"
        x: 24
        y: 130
        width: 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        text: Texts.lichessPlay
    }

    Text {
        objectName: "seekLine"
        x: 24
        y: 230
        width: 1356
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 34
        text: Texts.seekLine(screen.shownRated)
    }

    ScreenButton {
        objectName: "seek-casual"
        visible: screen.choosing && !screen.signInAgain
        x: 24
        y: 290
        width: 672
        height: 120
        chosen: !screen.rated
        label: Texts.seekCasual
        onClicked: screen.rated = false
    }

    ScreenButton {
        objectName: "seek-rated"
        visible: screen.choosing && !screen.signInAgain
        x: 708
        y: 290
        width: 672
        height: 120
        chosen: screen.rated
        label: Texts.seekRated
        onClicked: screen.rated = true
    }

    Repeater {
        model: screen.info ? screen.info.controls : []

        ScreenButton {
            id: control

            required property var modelData
            required property int index

            objectName: "seek-control-" + index
            visible: screen.choosing && !screen.signInAgain
            x: 24
            y: 450 + 170 * index
            width: 1356
            height: 150
            label: control.modelData.label
            onClicked: screen.send({
                    "cmd": "seek",
                    "control": control.modelData.key,
                    "rated": screen.rated
                })
        }
    }

    ScreenButton {
        objectName: "seek-signin"
        visible: screen.signInAgain
        x: 24
        y: 450
        width: 1356
        height: 150
        label: Texts.lichessSignInAgain
        onClicked: screen.send({
                "cmd": "signIn"
            })
    }

    Text {
        objectName: "seekLooking"
        visible: screen.waiting
        x: 24
        y: 330
        width: 1356
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 48
        text: Texts.seekLooking
    }

    Text {
        objectName: "seekChosen"
        visible: screen.waiting
        x: 24
        y: 440
        width: 1356
        height: 80
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        text: screen.info && screen.info.label ? Texts.seekChosen(screen.info.label, screen.info.rated === true) : ""
    }

    ScreenButton {
        objectName: "seek-cancel"
        visible: screen.waiting
        x: 24
        y: 600
        width: 1356
        height: 150
        label: Texts.seekCancel
        onClicked: screen.send({
                "cmd": "seekCancel"
            })
    }

    // Only where no seek request was sent: the backend says so with `back`.
    ScreenButton {
        objectName: "seek-back"
        visible: screen.choosing && screen.info.back === true
        x: 24
        y: 1722
        width: 600
        height: 150
        label: Texts.seekBack
        onClicked: screen.send({
                "cmd": "seekBack"
            })
    }
}
