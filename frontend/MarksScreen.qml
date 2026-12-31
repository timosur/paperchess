// The list of the user's marked moves of an archived game (game-analysis design decision 7): a
// header, eight rows of two lines, and the row of `Game`, `Earlier` and `Later`, laid out at
// 1404×1872 like the list of recent games. Nothing scrolls (a drag ghosts on e-ink); paging
// replaces the rows. It shows what the backend's state message says and sends commands;
// `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "marks"
    // The page of marks: {page, pages, count, rows, empty}, or null before there is one.
    readonly property var list: open && gameState.marksView ? gameState.marksView : null
    readonly property var rows: list ? list.rows : []
    readonly property int page: list ? list.page : 1
    readonly property int pages: list ? list.pages : 1
    readonly property string pageText: list && list.count > 0 ? Texts.pageLine(page, pages) : ""
    readonly property string message: list && list.count === 0 ? (list.empty !== "" ? list.empty : Texts.marksEmpty) : ""

    readonly property int rowCount: 8
    readonly property int rowHeight: 150
    readonly property int rowsTop: 176
    readonly property int navTop: rowsTop + rowCount * rowHeight + 24

    // The areas marked for redraw by the last state message: the rows whose two lines changed
    // (by index), and whether the page line, the message, the notice, `Earlier` or `Later`
    // changed. A page change marks only these; no full-screen refresh is asked for.
    property var dirty: ({
            "rows": [],
            "page": false,
            "message": false,
            "notice": false,
            "earlier": false,
            "later": false
        })
    property var shown: null

    // Read from the state itself (not from the properties above, which may not have caught up
    // inside a change handler).
    function snapshotNow(): var {
        const s = gameState;
        const l = s !== null && s.screen === "marks" && s.marksView ? s.marksView : null;
        const list = l ? l.rows : [];
        const out = {
            "rows": [],
            "page": l && l.count > 0 ? Texts.pageLine(l.page, l.pages) : "",
            "message": l && l.count === 0 ? (l.empty !== "" ? l.empty : Texts.marksEmpty) : "",
            "notice": l !== null && s.notice ? s.notice : "",
            "earlier": l !== null && l.page > 1,
            "later": l !== null && l.page < l.pages
        };
        for (let i = 0; i < rowCount; i++)
            out.rows.push(i < list.length ? list[i].title + "\n" + list[i].detail : "");
        return out;
    }

    function markDirty(): void {
        const now = snapshotNow();
        if (shown === null) {
            dirty = {
                "rows": [0, 1, 2, 3, 4, 5, 6, 7],
                "page": true,
                "message": true,
                "notice": true,
                "earlier": true,
                "later": true
            };
        } else {
            const changed = [];
            for (let i = 0; i < rowCount; i++) {
                if (shown.rows[i] !== now.rows[i])
                    changed.push(i);
            }
            dirty = {
                "rows": changed,
                "page": shown.page !== now.page,
                "message": shown.message !== now.message,
                "notice": shown.notice !== now.notice,
                "earlier": shown.earlier !== now.earlier,
                "later": shown.later !== now.later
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

    visible: open
    width: 1404
    height: 1872
    color: "white"

    Text {
        objectName: "marksTitle"
        x: 72
        y: 20
        width: 1260
        height: 90
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 64
        font.bold: true
        text: Texts.marksTitle
    }

    Text {
        objectName: "marksPage"
        x: 72
        y: 112
        width: 1260
        height: 50
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 36
        text: screen.pageText
    }

    Repeater {
        model: screen.rowCount

        Rectangle {
            id: row

            required property int index
            readonly property var mark: index < screen.rows.length ? screen.rows[index] : null

            objectName: "marks-row-" + index
            visible: mark !== null
            x: 72
            y: screen.rowsTop + index * screen.rowHeight
            width: 1260
            height: screen.rowHeight
            color: "white"
            border.width: 3
            border.color: "black"

            Text {
                objectName: "marks-row-title-" + row.index
                x: 20
                y: 18
                width: parent.width - 40
                height: 62
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                font.pixelSize: 44
                font.bold: true
                text: row.mark ? row.mark.title : ""
            }

            Text {
                objectName: "marks-row-detail-" + row.index
                x: 20
                y: 84
                width: parent.width - 40
                height: 46
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                font.pixelSize: 30
                minimumPixelSize: 22
                fontSizeMode: Text.Fit
                text: row.mark ? row.mark.detail : ""
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (row.mark)
                        screen.send({
                            "cmd": "marksOpen",
                            "index": row.mark.index
                        });
                }
            }
        }
    }

    Text {
        objectName: "marksMessage"
        visible: screen.message !== ""
        x: 72
        y: screen.rowsTop + 100
        width: 1260
        height: 100
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 44
        text: screen.message
    }

    ScreenButton {
        objectName: "marks-game"
        x: 72
        y: screen.navTop
        width: 400
        height: 150
        active: screen.gameState !== null
        label: Texts.marksGame
        onClicked: screen.send({
                "cmd": "marksClose"
            })
    }

    ScreenButton {
        objectName: "marks-earlier"
        x: 502
        y: screen.navTop
        width: 400
        height: 150
        active: screen.page > 1
        label: Texts.marksEarlier
        onClicked: screen.send({
                "cmd": "marksPage",
                "page": screen.page - 1
            })
    }

    ScreenButton {
        objectName: "marks-later"
        x: 932
        y: screen.navTop
        width: 400
        height: 150
        active: screen.page < screen.pages
        label: Texts.marksLater
        onClicked: screen.send({
                "cmd": "marksPage",
                "page": screen.page + 1
            })
    }

    Text {
        objectName: "marksNotice"
        x: 72
        y: screen.navTop + 170
        width: 1260
        height: 50
        elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 28
        font.italic: true
        text: screen.open ? screen.gameState.notice : ""
    }
}
