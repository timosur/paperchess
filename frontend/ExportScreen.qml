// The export screen (pdf-export design decisions 2 and 6): the subject line, three buttons and
// a result area, laid out at 1404×1872. Only the result area changes when an export runs, so
// only it needs a redraw. It shows what the backend's state message says and sends commands;
// `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "export"
    readonly property var info: open && gameState.export ? gameState.export : null
    readonly property bool isPuzzle: info !== null && info.subject === "puzzle"
    // An export was asked for and no state has come back yet.
    property bool working: false

    // What the user reads in the result area: nothing, `Working…`, the saved path or the error.
    readonly property string resultText: working ? Texts.exportWorking : (info ? info.text : "")
    readonly property string hintText: !working && info && info.ok ? info.hint : ""

    // The areas marked for redraw by the last state message: the subject line and the result
    // area. The buttons and `Back` never change.
    property var dirty: ({
            "subject": false,
            "result": false
        })
    property var shown: null

    function snapshotNow(): var {
        // From the state itself: the bindings above may not have caught up inside a change handler.
        const s = gameState;
        const e = s !== null && s.screen === "export" && s.export ? s.export : null;
        return {
            "subject": e ? e.line : "",
            "result": JSON.stringify([working, e ? [e.kind, e.ok, e.text, e.hint] : null])
        };
    }

    function markDirty(): void {
        const now = snapshotNow();
        dirty = shown === null ? {
                "subject": true,
                "result": true
            } : {
                "subject": shown.subject !== now.subject,
                "result": shown.result !== now.result
            };
        shown = now;
    }

    onGameStateChanged: {
        working = false;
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

    function run(kind: string): void {
        if (!open)
            return;
        working = true;
        markDirty();
        send({
            "cmd": "export",
            "kind": kind
        });
    }

    visible: open
    width: 1404
    height: 1872
    color: "white"

    Text {
        objectName: "exportTitle"
        x: 72
        y: 40
        width: 1260
        height: 90
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        text: Texts.exportTitle
    }

    Text {
        objectName: "exportSubject"
        x: 72
        y: 140
        width: 1260
        height: 70
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        font.pixelSize: 38
        text: screen.info ? screen.info.line : ""
    }

    Repeater {
        model: [
            {
                "name": "export-game-pdf",
                "kind": "gamePdf",
                "label": Texts.exportGamePdf
            },
            {
                "name": "export-game-pgn",
                "kind": "gamePgn",
                "label": Texts.exportGamePgn
            },
            {
                "name": "export-position-pdf",
                "kind": "positionPdf",
                "label": Texts.exportPositionPdf
            },
            {
                "name": "export-puzzle-pdf",
                "kind": "puzzlePdf",
                "label": Texts.exportPuzzlePdf
            }
        ]

        ScreenButton {
            id: choice

            required property var modelData
            required property int index

            objectName: choice.modelData.name
            x: 72
            y: 240 + (choice.index === 3 ? 0 : choice.index) * 190
            visible: choice.index === 3 ? screen.isPuzzle : !screen.isPuzzle
            width: 1260
            height: 160
            active: screen.gameState !== null && !screen.working
            label: choice.modelData.label
            onClicked: screen.run(choice.modelData.kind)
        }
    }

    // The result area: the only part that changes after a tap.
    Rectangle {
        objectName: "exportResultArea"
        x: 72
        y: 830
        width: 1260
        height: 820
        color: "white"
        border.width: 3
        border.color: "black"

        Text {
            objectName: "exportResult"
            x: 24
            y: 20
            width: parent.width - 48
            height: 360
            wrapMode: Text.WrapAnywhere
            elide: Text.ElideRight
            verticalAlignment: Text.AlignTop
            font.pixelSize: 36
            font.bold: screen.info !== null && !screen.info.ok && screen.resultText !== ""
            text: screen.resultText
        }

        Text {
            objectName: "exportHint"
            x: 24
            y: 400
            width: parent.width - 48
            height: 400
            wrapMode: Text.WordWrap
            verticalAlignment: Text.AlignTop
            font.pixelSize: 30
            text: screen.hintText
        }
    }

    ScreenButton {
        objectName: "export-back"
        x: 24
        y: 1722
        width: 600
        height: 150
        active: screen.gameState !== null
        label: Texts.exportBack
        onClicked: screen.send({
                "cmd": "exportBack"
            })
    }
}
