// The list of archived games (game-archive design decision 4): a header, eight rows of two
// lines, and the row of `Menu`, `Newer` and `Older`, laid out at 1404×1872. Nothing scrolls (a
// drag ghosts on e-ink); paging replaces the rows. It shows what the backend's state message says
// and sends commands; `backend` is Backend.qml, or a stand-in in the tests.
pragma ComponentBehavior: Bound
import QtQuick
import "Texts.js" as Texts

Rectangle {
    id: screen

    property var backend: null

    readonly property var gameState: backend && backend.state ? backend.state : null
    readonly property bool open: gameState !== null && gameState.screen === "recent"
    // The page of games: {count, page, pages, unreadable, rows}, or null before there is one.
    readonly property var list: open && gameState.recent ? gameState.recent : null
    readonly property var rows: list ? list.rows : []
    readonly property int page: list ? list.page : 1
    readonly property int pages: list ? list.pages : 1
    readonly property string pageText: list && list.count > 0 ? Texts.pageLine(page, pages) : ""
    readonly property string message: list && rows.length === 0 ? (list.unreadable ? Texts.recentUnreadable : Texts.recentEmpty) : ""

    readonly property int rowCount: 8
    readonly property int rowHeight: 150
    readonly property int rowsTop: 176
    readonly property int navTop: rowsTop + rowCount * rowHeight + 24

    // The areas marked for redraw by the last state message: the rows whose two lines changed
    // (by index), and whether the page line, the message, the notice, `Newer` or `Older` changed. A page
    // change marks only these; no full-screen refresh is asked for.
    property var dirty: ({
            "rows": [],
            "page": false,
            "message": false,
            "notice": false,
            "newer": false,
            "older": false
        })
    property var shown: null

    // Read from the state itself (not from the properties above, which may not have caught up
    // inside a change handler).
    function snapshotNow(): var {
        const s = gameState;
        const l = s !== null && s.screen === "recent" && s.recent ? s.recent : null;
        const list = l ? l.rows : [];
        const out = {
            "rows": [],
            "page": l && l.count > 0 ? Texts.pageLine(l.page, l.pages) : "",
            "message": l && list.length === 0 ? (l.unreadable ? Texts.recentUnreadable : Texts.recentEmpty) : "",
            "notice": l !== null && s.notice ? s.notice : "",
            "newer": l !== null && l.page > 1,
            "older": l !== null && l.page < l.pages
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
                "newer": true,
                "older": true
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
                "newer": shown.newer !== now.newer,
                "older": shown.older !== now.older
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
        objectName: "recentTitle"
        x: 72
        y: 20
        width: 1260
        height: 90
        verticalAlignment: Text.AlignVCenter
        font.pixelSize: 64
        font.bold: true
        text: Texts.menuRecent
    }

    Text {
        objectName: "recentPage"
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
            readonly property var game: index < screen.rows.length ? screen.rows[index] : null

            objectName: "recent-row-" + index
            visible: game !== null
            x: 72
            y: screen.rowsTop + index * screen.rowHeight
            width: 1260
            height: screen.rowHeight
            color: "white"
            border.width: 3
            border.color: "black"

            Text {
                objectName: "recent-row-title-" + row.index
                x: 20
                y: 18
                width: parent.width - 40
                height: 62
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                font.pixelSize: 44
                font.bold: true
                text: row.game ? row.game.title : ""
            }

            Text {
                objectName: "recent-row-detail-" + row.index
                x: 20
                y: 84
                width: parent.width - 40
                height: 46
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                font.pixelSize: 30
                minimumPixelSize: 22
                fontSizeMode: Text.Fit
                text: row.game ? row.game.detail : ""
            }

            MouseArea {
                anchors.fill: parent
                onClicked: {
                    if (row.game)
                        screen.send({
                            "cmd": "openGame",
                            "id": row.game.id
                        });
                }
            }
        }
    }

    Text {
        objectName: "recentMessage"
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
        objectName: "recent-menu"
        x: 72
        y: screen.navTop
        width: 400
        height: 150
        active: screen.gameState !== null
        label: Texts.recentMenu
        onClicked: screen.send({
                "cmd": "menu"
            })
    }

    ScreenButton {
        objectName: "recent-newer"
        x: 502
        y: screen.navTop
        width: 400
        height: 150
        active: screen.page > 1
        label: Texts.recentNewer
        onClicked: screen.send({
                "cmd": "recentPage",
                "page": screen.page - 1
            })
    }

    ScreenButton {
        objectName: "recent-older"
        x: 932
        y: screen.navTop
        width: 400
        height: 150
        active: screen.page < screen.pages
        label: Texts.recentOlder
        onClicked: screen.send({
                "cmd": "recentPage",
                "page": screen.page + 1
            })
    }

    // A row that could not be opened, or what else the backend has to say.
    Text {
        objectName: "recentNotice"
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
