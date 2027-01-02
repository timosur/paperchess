pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// The buttons with icons (game-screen-players section 6): the row of the game screen, the icon
// over the label, the inactive and the missing-picture cases.
TestCase {
    id: testCase

    name: "Buttons"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: screenComponent

        GameScreenWithHeader {}
    }

    Component {
        id: buttonComponent

        ScreenButton {}
    }

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    readonly property var labels: ({
            "moves": "Moves",
            "takeBack": "Take back",
            "resign": "Resign",
            "flip": "Flip board",
            "restartEngine": "Restart engine"
        })

    function icon(button) {
        return H.find(button, "buttonIcon");
    }

    function labelOf(button) {
        return button.children.find(c => c.hasOwnProperty("truncated"));
    }

    function file(image) {
        return String(image.source).split("/").pop();
    }

    // Spec scenario "Four buttons"
    function test_four_buttons_share_the_row_with_an_icon_above_the_label() {
        const screen = makeScreen(H.state({
                "boardAvailable": false,
                "engine": "idle"
            }));
        const icons = {
            "moves": "moves.png",
            "takeBack": "takeback.png",
            "resign": "resign.png",
            "flip": "flip.png"
        };
        let shown = 0;
        for (const name in icons) {
            const b = H.find(screen, "button-" + name);
            verify(b.visible, name);
            verify(Math.abs(b.width - 330) < 0.01, name + " " + b.width);
            compare(b.height, 152);
            compare(b.label, labels[name]);
            compare(file(icon(b)), icons[name]);
            tryCompare(icon(b), "status", Image.Ready);
            compare(icon(b).y, 12);
            // The icon is above the label.
            verify(icon(b).y + 56 <= labelOf(b).y + labelOf(b).anchors.topMargin, name);
            compare(labelOf(b).text, labels[name]);
            shown++;
        }
        compare(shown, 4);
        verify(!H.find(screen, "button-board").visible);
        verify(!H.find(screen, "button-restartEngine").visible);
    }

    // Spec scenario "Six and seven buttons"
    function test_six_and_seven_buttons_keep_every_label_whole() {
        const cases = [["idle", true, 5], ["stopped", true, 6]];
        for (const [engine, board, count] of cases) {
            const screen = makeScreen(H.state({
                    "boardAvailable": board,
                    "board": "connected",
                    "engine": engine
                }));
            let shown = 0;
            for (const name of ["moves", "takeBack", "resign", "flip", "board", "restartEngine"]) {
                const b = H.find(screen, "button-" + name);
                if (!b.visible)
                    continue;
                compare(b.width, count === 5 ? [262, 262, 262, 261, 261][shown] : 216, name);
                shown++;
                verify(b.width >= 120 && b.height >= 100, name);
                const text = labelOf(b);
                verify(!text.truncated, name + " is cut off");
                verify(text.contentHeight <= text.height + 0.5, name + " label does not fit");
                verify(text.contentWidth <= text.width + 0.5, name + " label is too wide");
                verify(file(icon(b)) !== "", name + " has no icon");
            }
            compare(shown, count);
        }
    }

    // Spec scenario "Connect and disconnect"
    function test_the_board_button_shows_the_plain_or_the_struck_through_icon() {
        let screen = makeScreen(H.state({
                "boardAvailable": true,
                "board": "connected"
            }));
        let b = H.find(screen, "button-board");
        compare(b.label, "Disconnect board");
        compare(file(icon(b)), "board-off.png");
        screen.backend.state = H.state({
                "boardAvailable": true,
                "board": "disconnected"
            });
        compare(b.label, "Connect board");
        compare(file(icon(b)), "board.png");
    }

    // Spec scenario "A button that cannot be used"
    function test_an_inactive_button_is_grey_and_does_nothing() {
        const screen = makeScreen(H.state({
                "gameInProgress": false
            }));
        const b = H.find(screen, "button-resign");
        compare(b.active, false);
        compare(icon(b).opacity, 0.4);
        compare(String(labelOf(b).color), "#707070");
        mouseClick(b);
        compare(screen.backend.commands, []);
        verify(!H.find(screen, "confirmResign").visible);
        // Active: full strength.
        screen.backend.state = H.state({
                "gameInProgress": true
            });
        compare(icon(b).opacity, 1);
        compare(String(labelOf(b).color), "#000000");
    }

    // Spec scenario "Missing icon file"
    function test_a_missing_icon_file_leaves_the_label_and_the_tap() {
        ignoreWarning(new RegExp("Cannot open"));
        const b = createTemporaryObject(buttonComponent, testCase, {
                "label": "Menu",
                "icon": "no-such-file.png",
                "width": 216,
                "height": 150
            });
        compare(b.label, "Menu");
        compare(labelOf(b).text, "Menu");
        verify(labelOf(b).visible);
        tryCompare(icon(b), "status", Image.Error);
        const spy = createTemporaryObject(spyComponent, testCase, {
                "target": b
            });
        mouseClick(b);
        compare(spy.count, 1);
    }

    Component {
        id: spyComponent

        SignalSpy {
            signalName: "clicked"
        }
    }

    // A choice in a menu or dialog (`chosen`) shows no icon, and a button without one is as before.
    function test_a_chosen_button_and_a_button_without_an_icon_show_no_icon() {
        const chosen = createTemporaryObject(buttonComponent, testCase, {
                "label": "Strong",
                "icon": "back.png",
                "chosen": true
            });
        verify(!icon(chosen).visible);
        compare(labelOf(chosen).font.pixelSize, 34);
        const plain = createTemporaryObject(buttonComponent, testCase, {
                "label": "Back"
            });
        verify(!icon(plain).visible);
        compare(labelOf(plain).font.pixelSize, 34);
        compare(labelOf(plain).anchors.topMargin, 8);
    }

    // icon-set: one border width of 3 px on every button, dialog, panel, picker and list row.
    function test_borders_are_3_px() {
        const plain = createTemporaryObject(buttonComponent, testCase, {
                "label": "Back"
            });
        compare(plain.border.width, 3);
        const inactive = createTemporaryObject(buttonComponent, testCase, {
                "label": "Back",
                "active": false
            });
        compare(inactive.border.width, 3);
        compare(String(inactive.border.color), "#909090");
        const screen = makeScreen(H.state({
                "gameInProgress": true
            }));
        compare(H.find(screen, "confirmResign").children[1].border.width, 3);
        compare(H.find(screen, "gameOverPanel").children[1].border.width, 3);
        const picker = H.find(screen, "promotionPicker");
        compare(picker.children[1].border.width, 3);
        compare(H.find(picker, "promotion-q").border.width, 3);
        const recent = createTemporaryObject(recentComponent, testCase, {
                "backend": (() => {
                    const f = createTemporaryObject(fakeComponent, testCase);
                    f.state = H.stateFor("recent");
                    return f;
                })()
            });
        compare(H.find(recent, "recent-row-0").border.width, 3);
    }

    Component {
        id: recentComponent

        RecentScreenWithHeader {}
    }

    // The confirmation of `Resign` is unchanged: `Resign` and `Cancel`, over the screen.
    function test_resign_keeps_its_confirmation() {
        const screen = makeScreen(H.state({
                "gameInProgress": true
            }));
        mouseClick(H.find(screen, "button-resign"));
        const dialog = H.find(screen, "confirmResign");
        verify(dialog.visible);
        compare(dialog.question, "Resign this game?");
        compare(H.find(screen, "confirmYes").label, "Resign");
        compare(H.find(screen, "confirmCancel").label, "Cancel");
        compare(screen.backend.commands, []);
    }
}
