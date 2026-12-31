// The list of the opening catalogue (opening-library design decision 5): the title, the two side
// buttons, up to 14 rows and `Back to menu`, laid out at 1404×1872. Nothing scrolls; the list area
// has a fixed height. It shows what the backend's state message says and sends commands;
// `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "openings"
    readonly property string side: gameState ? gameState.openingsSide : "white"
    readonly property var rows: open ? gameState.openings : []

    readonly property int rowHeight: 100
    readonly property int listTop: 310
    readonly property int maxRows: 14

    // The areas marked for redraw by the last state message: the two side buttons and the list
    // area, which change together on a change of side.
    property var dirty: ({
            "tabs": false,
            "list": false
        })
    property var shown: null

    function snapshotNow(): var {
        const s = gameState;
        const on = s !== null && s.screen === "openings";
        return {
            "side": s ? s.openingsSide : "white",
            "rows": JSON.stringify(on ? s.openings : [])
        };
    }

    function markDirty(): void {
        const now = snapshotNow();
        dirty = shown === null ? {
                "tabs": true,
                "list": true
            } : {
                "tabs": shown.side !== now.side,
                "list": shown.rows !== now.rows
            };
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

    visible: open
    width: 1404
    height: 1872
    color: "white"

    Text {
        objectName: "openingsTitle"
        x: 72
        y: 40
        width: 1260
        height: 90
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 56
        font.bold: true
        text: Texts.openingsTitle
    }

    ScreenButton {
        objectName: "openings-white"
        x: 72
        y: 150
        width: 620
        height: 140
        active: screen.gameState !== null
        chosen: screen.side === "white"
        label: Texts.openingsWhite
        onClicked: screen.send({
                "cmd": "openingsSide",
                "side": "white"
            })
    }

    ScreenButton {
        objectName: "openings-black"
        x: 712
        y: 150
        width: 620
        height: 140
        active: screen.gameState !== null
        chosen: screen.side === "black"
        label: Texts.openingsBlack
        onClicked: screen.send({
                "cmd": "openingsSide",
                "side": "black"
            })
    }

    Repeater {
        model: screen.maxRows

        Rectangle {
            id: row

            required property int index
            readonly property var opening: index < screen.rows.length ? screen.rows[index] : null

            objectName: "openings-row-" + index
            visible: opening !== null
            x: 72
            y: screen.listTop + index * screen.rowHeight
            width: 1260
            height: screen.rowHeight
            color: "white"
            border.width: 3
            border.color: "black"

            Text {
                objectName: "openings-row-name-" + row.index
                x: 20
                width: parent.width - 200
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                font.pixelSize: 44
                font.bold: true
                text: row.opening ? row.opening.name : ""
            }

            Text {
                objectName: "openings-row-eco-" + row.index
                x: parent.width - 160
                width: 140
                height: parent.height
                horizontalAlignment: Text.AlignRight
                verticalAlignment: Text.AlignVCenter
                font.pixelSize: 36
                text: row.opening ? row.opening.eco : ""
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (row.opening)
                        screen.send({
                            "cmd": "openOpening",
                            "id": row.opening.id
                        });
                }
            }
        }
    }

    Text {
        objectName: "openingsEmpty"
        visible: screen.open && screen.rows.length === 0
        x: 72
        y: screen.listTop + 20
        width: 1260
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 44
        text: Texts.openingsEmpty
    }

    ScreenButton {
        objectName: "openings-menu"
        x: 24
        y: 1722
        width: 600
        height: 150
        active: screen.gameState !== null
        label: Texts.openingsBackToMenu
        onClicked: screen.send({
                "cmd": "menu"
            })
    }
}
