pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// The fake follows `rm-appload` df974a6 `resources/qml/window.qml` (supportsScaling: false): the
// root QML sits in a Loader of 1404×1872 (manifest `width` with `aspectRatio: "original"`),
// centred in the window, under a uniform Scale of min(window width / 1404, window height / 1872).
// The Loader sets the root's size, as it does there.
TestCase {
    id: testCase

    name: "Fit"
    when: windowShown
    visible: true
    width: 1620
    height: 2160

    Component {
        id: windowComponent

        Item {
            id: win

            Loader {
                id: loader

                width: 1404
                height: 1872
                anchors.centerIn: parent
                transform: Scale {
                    origin.x: loader.width / 2
                    origin.y: loader.height / 2
                    xScale: Math.min(win.width / 1404, win.height / 1872)
                    yScale: xScale
                }
                sourceComponent: Main {}
            }
        }
    }

    function makeWindow(w, h, screen) {
        const win = createTemporaryObject(windowComponent, testCase, {
                "width": w,
                "height": h
            });
        const main = win.children[0].item;
        verify(main !== null, "Main.qml did not load");
        main.children[0].children[0].messageReceived(2, JSON.stringify(H.state({
                "screen": screen || "offline"
            })));
        return win;
    }

    function rectOf(win, name) {
        const item = H.find(win, name);
        verify(item !== null, name);
        const tl = item.mapToItem(win, 0, 0);
        const br = item.mapToItem(win, item.width, item.height);
        return {
            "x": tl.x,
            "y": tl.y,
            "width": br.x - tl.x,
            "height": br.y - tl.y
        };
    }

    function tapSquare(win, name) {
        const item = H.find(win, name);
        const p = item.mapToItem(win, item.width / 2, item.height / 2);
        mouseClick(win, p.x, p.y);
    }

    // Every visible item of the app with a size, as a rectangle in the window.
    function outsideItems(item, win, area, found) {
        const tl = item.mapToItem(win, 0, 0);
        const br = item.mapToItem(win, item.width, item.height);
        if (item.visible && item.width > 0 && item.height > 0 && (tl.x < area.x - 0.5 || tl.y < area.y - 0.5 || br.x > area.x + area.width + 0.5 || br.y > area.y + area.height + 0.5))
            found.push(String(item.objectName || item));
        for (const kid of item.children)
            outsideItems(kid, win, area, found);
        return found;
    }

    // A tap 10 % inside each of the four edges of e2 (towards e3, d2, f2 and e1): e2 is selected,
    // not the neighbour.
    function checkEdgeTaps(w, h) {
        for (const [fx, fy] of [[0.5, 0.1], [0.1, 0.5], [0.9, 0.5], [0.5, 0.9]]) {
            const win = makeWindow(w, h);
            const item = H.find(win, "square-e2");
            const p = item.mapToItem(win, item.width * fx, item.height * fy);
            mouseClick(win, p.x, p.y);
            compare(H.find(win, "board").selected, "e2", "at " + fx + "," + fy + " of e2");
        }
    }

    function checkMove(win) {
        const fake = win.children[0].item.children[0];
        tapSquare(win, "square-e2");
        compare(H.find(win, "board").selected, "e2");
        tapSquare(win, "square-e4");
        const sent = fake.children[0].sent.map(m => JSON.parse(m.contents)).filter(c => c.cmd === "move");
        compare(sent, [
                {
                    "cmd": "move",
                    "from": "e2",
                    "to": "e4"
                }
            ]);
    }

    // Spec scenarios "Same shape as the layout" and "A tap after scaling"
    function test_the_board_is_scaled_with_the_content_at_1404x1872_and_1620x2160_data() {
        return [
            {
                "tag": "1404x1872",
                "w": 1404,
                "h": 1872
            },
            {
                "tag": "1620x2160",
                "w": 1620,
                "h": 2160
            }
        ];
    }

    function test_the_board_is_scaled_with_the_content_at_1404x1872_and_1620x2160(data) {
        const win = makeWindow(data.w, data.h);
        const r = rectOf(win, "board");
        const scale = data.w / 1404;
        fuzzyCompare(r.x, 54 * scale, 0.5);
        fuzzyCompare(r.width, 1296 * scale, 0.5);
        fuzzyCompare(r.height, 1296 * scale, 0.5);
        checkMove(win);
        // Windows made earlier still exist and overlap this one.
        checkEdgeTaps(data.w, data.h);
    }

    // Spec scenarios "Paper Pro Move" and "A tap after scaling"
    function test_the_board_is_scaled_on_954x1696_with_the_band_left_over_empty() {
        const win = makeWindow(954, 1696);
        const r = rectOf(win, "board");
        fuzzyCompare(r.x, 54 * 954 / 1404, 0.5);
        fuzzyCompare(r.width, 1296 * 954 / 1404, 0.5);
        fuzzyCompare(r.height, 1296 * 954 / 1404, 0.5);
        // The content is 954×1271 and centred: the same band above and below it stays empty.
        const content = rectOf(win, "statusLine");
        const bottom = rectOf(win, "buttons");
        const band = (1696 - 1872 * 954 / 1404) / 2;
        fuzzyCompare(content.y, band, 0.5);
        fuzzyCompare(bottom.y + bottom.height, 1696 - band, 0.5);
        // Nothing of the app is drawn into the band: all of it lies in the content rectangle.
        const area = {
            "x": 0,
            "y": band,
            "width": 954,
            "height": 1696 - 2 * band
        };
        compare(outsideItems(win.children[0].item, win, area, []), []);
        checkMove(win);
        // Windows made earlier still exist and overlap this one.
        checkEdgeTaps(954, 1696);
    }

    // The menu lies in the same scaled content, and a tap on it lands on the right button.
    function test_the_menu_fills_the_scaled_content_and_takes_taps() {
        const win = makeWindow(954, 1696, "menu");
        const band = (1696 - 1872 * 954 / 1404) / 2;
        const area = {
            "x": 0,
            "y": band,
            "width": 954,
            "height": 1696 - 2 * band
        };
        compare(outsideItems(win.children[0].item, win, area, []), []);
        const fake = win.children[0].item.children[0];
        tapSquare(win, "menu-start");
        const sent = fake.children[0].sent.map(m => JSON.parse(m.contents)).filter(c => c.cmd === "newGame");
        compare(sent.length, 1);
    }
}
