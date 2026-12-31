// The choices for puzzles (local-puzzles design decisions 9 and 10), laid out at 1404×1872: the
// source, the difficulty, the theme, the count line, `Start` and `Back`. One of each group is
// always chosen. It shows what the backend's state message says and sends commands; `backend` is
// Backend.qml, or a stand-in in the tests. Nothing moves between the states: parts that are
// missing leave their place empty or inactive.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "puzzles"
    // {source, difficulty, theme, matching, solved, failed, countLine, canStart, bundledAvailable, notice}
    readonly property var choices: open && gameState.puzzles ? gameState.puzzles : null
    readonly property bool mine: choices !== null && choices.source === "mine"

    // The parts marked for redraw by the last state message: a tap on an option changes only the
    // buttons of its group and the count line (and `Start` and the notice when they change).
    property var dirty: ({
            "source": false,
            "difficulty": false,
            "theme": false,
            "count": false,
            "start": false,
            "notice": false
        })
    property var shown: null

    function snapshotNow(): var {
        const s = gameState;
        const c = s !== null && s.screen === "puzzles" && s.puzzles ? s.puzzles : null;
        return {
            "source": c ? c.source + (c.bundledAvailable ? "" : "!") : "",
            "difficulty": c ? c.difficulty + c.source : "",
            "theme": c ? c.theme + c.source : "",
            "count": c ? c.countLine : "",
            "start": c ? c.canStart : false,
            "notice": c ? c.notice : ""
        };
    }

    function markDirty(): void {
        const now = snapshotNow();
        if (shown === null) {
            dirty = {
                "source": true,
                "difficulty": true,
                "theme": true,
                "count": true,
                "start": true,
                "notice": true
            };
        } else {
            dirty = {
                "source": shown.source !== now.source,
                "difficulty": shown.difficulty !== now.difficulty,
                "theme": shown.theme !== now.theme,
                "count": shown.count !== now.count,
                "start": shown.start !== now.start,
                "notice": shown.notice !== now.notice
            };
        }
        shown = now;
    }

    onGameStateChanged: markDirty()
    Component.onCompleted: {
        if (shown === null)
            markDirty();
    }

    function send(command: var): void {
        if (backend && gameState !== null)
            backend.sendCommand(command);
    }

    function choose(key: string, value: string): void {
        const command = {
            "cmd": "puzzleChoose"
        };
        command[key] = value;
        send(command);
    }

    visible: open
    width: 1404
    height: 1872
    color: "white"

    Text {
        objectName: "puzzlesTitle"
        x: 48
        y: 20
        width: 1308
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 64
        font.bold: true
        text: Texts.puzzlesTitle
    }

    // ---- source ----
    Text {
        objectName: "puzzlesHeadingSource"
        x: 48
        y: 140
        width: 1308
        height: 40
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 32
        text: Texts.puzzlesSource
    }

    Repeater {
        model: [
            {
                "name": "bundled",
                "label": Texts.puzzlesSourceBundled
            },
            {
                "name": "mine",
                "label": Texts.puzzlesSourceMine
            }
        ]

        ScreenButton {
            id: sourceButton

            required property var modelData
            required property int index

            objectName: "source-" + modelData.name
            x: 48 + index * 668
            y: 185
            width: 640
            height: 110
            active: screen.choices !== null && (modelData.name === "mine" || screen.choices.bundledAvailable)
            chosen: screen.choices !== null && screen.choices.source === modelData.name
            label: modelData.label
            onClicked: screen.choose("source", modelData.name)
        }
    }

    // ---- difficulty ----
    Text {
        objectName: "puzzlesHeadingDifficulty"
        x: 48
        y: 315
        width: 500
        height: 40
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 32
        text: Texts.puzzlesDifficulty
    }

    Text {
        objectName: "notUsedDifficulty"
        visible: screen.mine
        x: 548
        y: 315
        width: 808
        height: 40
        horizontalAlignment: Text.AlignRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        font.italic: true
        text: Texts.puzzlesNotUsed
    }

    Repeater {
        model: Texts.difficulties

        ScreenButton {
            id: difficultyButton

            required property var modelData
            required property int index

            objectName: "difficulty-" + modelData.name
            x: 48 + index * 329
            y: 360
            width: 320
            height: 110
            active: screen.choices !== null && !screen.mine
            chosen: screen.choices !== null && !screen.mine && screen.choices.difficulty === modelData.name
            label: modelData.label
            onClicked: screen.choose("difficulty", modelData.name)
        }
    }

    // The band under each difficulty, small.
    Repeater {
        model: Texts.difficulties

        Text {
            id: band

            required property var modelData
            required property int index

            objectName: "band-" + modelData.name
            x: 48 + index * 329
            y: 472
            width: 320
            height: 32
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: 24
            color: screen.mine ? "#707070" : "black"
            text: modelData.band
        }
    }

    // ---- theme ----
    Text {
        objectName: "puzzlesHeadingTheme"
        x: 48
        y: 520
        width: 500
        height: 40
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 32
        text: Texts.puzzlesTheme
    }

    Text {
        objectName: "notUsedTheme"
        visible: screen.mine
        x: 548
        y: 520
        width: 808
        height: 40
        horizontalAlignment: Text.AlignRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        font.italic: true
        text: Texts.puzzlesNotUsed
    }

    Repeater {
        model: Texts.themes

        ScreenButton {
            id: themeButton

            required property var modelData
            required property int index

            objectName: "theme-" + modelData.name
            x: 24 + (index % 3) * 454
            y: 565 + Math.floor(index / 3) * 120
            width: 440
            height: 110
            active: screen.choices !== null && !screen.mine
            chosen: screen.choices !== null && !screen.mine && screen.choices.theme === modelData.name
            label: modelData.label
            onClicked: screen.choose("theme", modelData.name)
        }
    }

    // ---- count line, Start, notice ----
    Text {
        objectName: "puzzlesCount"
        x: 48
        y: 950
        width: 1308
        height: 80
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 40
        minimumPixelSize: 28
        fontSizeMode: Text.Fit
        text: screen.choices !== null ? screen.choices.countLine : ""
    }

    ScreenButton {
        objectName: "puzzles-start"
        x: 202
        y: 1060
        width: 1000
        height: 140
        active: screen.choices !== null && screen.choices.canStart
        label: Texts.puzzlesStart
        onClicked: screen.send({
                "cmd": "puzzleStart"
            })
    }

    Text {
        objectName: "puzzlesNotice"
        x: 48
        y: 1220
        width: 1308
        height: 100
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 36
        minimumPixelSize: 26
        fontSizeMode: Text.Fit
        font.italic: true
        text: screen.choices !== null ? screen.choices.notice : ""
    }

    ScreenButton {
        objectName: "puzzles-back"
        x: 48
        y: 1700
        width: 500
        height: 100
        label: Texts.puzzlesBack
        onClicked: screen.send({
                "cmd": "menu"
            })
    }
}
