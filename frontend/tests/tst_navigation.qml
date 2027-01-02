pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H
import "../State.js" as State

// The one header and one Back button (menu-navigation): their place and size on every screen,
// the states of `back`, and hostile state values.
TestCase {
    id: testCase

    name: "Navigation"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    Component {
        id: headerComponent

        Header {}
    }

    function makeMain(state) {
        const main = createTemporaryObject(mainComponent, testCase);
        // Through the sanitizer, like a real state message.
        main.children[0].state = State.sanitize(state);
        return main;
    }

    // Spec scenario "Dialogs cover Back": an open dialog is above the header, and a tap on
    // Back's place does not reach it.
    function test_dialogs_cover_back() {
        const main = makeMain(H.state({
                "screen": "offline",
                "back": "active",
                "moves": ["e4", "e5"]
            }));
        H.find(main, "confirmResign").visible = true;
        compare(H.find(main, "confirmResign").parent.z, 2, "the screen is above the header");
        compare(H.find(main, "header").z, 1);
        // A tap on the dialog's own area (where Back is drawn below) is swallowed.
        const dialog = H.find(main, "confirmResign");
        const p = H.find(main, "backButton").mapToItem(dialog, 100, 70);
        mouseClick(dialog, p.x, p.y);
        verify(dialog.visible, "the dialog is still open");
        const sent1 = main.children[0].children[0].sent.map(function (m) {
            return m.contents;
        });
        verify(!sent1.some(function (c) {
            return c.indexOf('"back"') >= 0;
        }), "no back command was sent");
        // The same on New game with the keep-failed dialog.
        const setup = makeMain(H.state({
                "screen": "setup",
                "back": "active",
                "setupLichess": false
            }));
        const dlg2 = H.find(setup, "confirmKeepFailed");
        dlg2.visible = true;
        compare(dlg2.parent.z, 2, "the screen is above the header");
        const p2 = H.find(setup, "backButton").mapToItem(dlg2, 100, 70);
        mouseClick(dlg2, p2.x, p2.y);
        verify(dlg2.visible, "the dialog is still open");
        const sent2 = setup.children[0].children[0].sent.map(function (m) {
            return m.contents;
        });
        verify(!sent2.some(function (c) {
            return c.indexOf('"back"') >= 0;
        }), "no back command was sent");
    }

    // A full-screen dialog covers Back, but not the header's own painting: the screen root is
    // transparent above the header, so the status line stays visible under a picker.
    function test_the_status_stays_visible_under_a_picker() {
        const st = H.state({
            "screen": "offline",
            "back": "active",
            "status": "Promotion: pick a piece",
            "moves": ["e4", "e5"]
        });
        const main = makeMain(st);
        H.find(main, "promotionPicker").visible = true;
        wait(50);
        const img = grabImage(main);
        let dark = 0;
        for (let x = 248; x < 900; x += 2)
            for (let y = 20; y < 80; y += 2)
                if (img.red(x, y) < 128) dark++;
        verify(dark > 0, "the status line is still drawn");
    }

    // Spec scenario "Every screen has one header with one Back button": the header is 1404 × 148
    // with a 3 px line, Back at x 24, y 12, 200 × 121, on every screen but Home.
    function test_the_header_and_back_are_at_the_same_place_on_every_screen() {
        const screens = ["play", "setup", "practice", "games", "recent", "marks", "openings", "puzzles", "signIn", "seek", "export"];
        for (const s of screens) {
            const main = makeMain(H.stateFor(s));
            compare(main.screen, s, "rendered " + s);
            const header = H.find(main, "header");
            verify(header !== null, s);
            compare(header.x, 0, s);
            compare(header.y, 0, s);
            compare(header.width, 1404, s);
            compare(header.height, 148, s);
            const back = H.find(main, "backButton");
            verify(back.visible, s);
            compare(back.x, 24, s);
            compare(back.y, 12, s);
            compare(back.width, 200, s);
            compare(back.height, 121, s);
            compare(back.label, "Back", s);
            verify(back.active, s);
        }
        // The game screens too.
        for (const s of ["offline", "review", "game", "localPuzzle"]) {
            const st = s === "localPuzzle" ? H.puzzleState({}) : H.stateFor(s);
            st.back = s === "game" ? "inactive" : "active";
            const main = makeMain(st);
            compare(main.screen, s, "rendered " + s);
            verify(H.find(main, "backButton").visible, s);
        }
    }

    // Review N5: a damaged state that falls back to Home draws no Back button.
    function test_a_fallback_to_home_draws_no_back() {
        const main = makeMain({
            "screen": "recent",
            "back": "active",
            "recent": null
        });
        compare(main.screen, "menu");
        verify(!H.find(main, "backButton").visible);
    }

    // icon-set: 12 px of white sit between Back's bottom and the header's 3 px line, and Back's
    // vertical centre equals the title's.
    function test_back_sits_12_px_above_the_header_line() {
        const main = makeMain(H.stateFor("play"));
        const header = H.find(main, "header");
        const back = H.find(main, "backButton");
        const line = H.find(header, "headerLine");
        compare(line.y, 145);
        compare(line.height, 3);
        compare(back.y, 12);
        compare(back.y + back.height + 12, line.y);
        compare(back.y + back.height / 2, 148 / 2 - 1.5, "Back's centre is the title's within a pixel");
    }

    // Spec scenario "The home screen has a header and no Back".
    function test_the_home_screen_has_a_header_and_no_back() {
        const main = makeMain(H.state({
            "screen": "menu",
            "back": "none"
        }));
        const header = H.find(main, "header");
        verify(header.visible);
        compare(header.height, 148);
        compare(H.find(main, "headerTitle").text, "Paperchess");
        compare(H.find(main, "headerTitle").x, 248);
        verify(!H.find(main, "backButton").visible);
        // Before the first state: the same.
        const main2 = createTemporaryObject(mainComponent, testCase);
        verify(!H.find(main2, "backButton").visible);
        verify(H.find(main2, "header").visible);
    }

    // Spec scenario "The touch target": Back is 200 × 140; taps at its corners and 10 px outside.
    // The header is built alone with a fake backend, so the sent command can be read.
    function test_the_touch_target_of_back() {
        const f = createTemporaryObject(fakeComponent, testCase);
        f.state = H.state({
            "screen": "play",
            "back": "active"
        });
        const header = createTemporaryObject(headerComponent, testCase);
        header.back = "active";
        header.backTapped.connect(() => f.sendCommand({
                "cmd": "back"
            }));
        const back = H.find(header, "backButton");
        compare(back.width, 200);
        compare(back.height, 121);
        mouseClick(back, 2, 2);
        mouseClick(back, 198, 119);
        compare(f.commands, [
                {
                    "cmd": "back"
                },
                {
                    "cmd": "back"
                }
            ]);
        // 10 px outside: no tap.
        mouseClick(back, -10, 70);
        mouseClick(back, 210, 70);
        compare(f.commands.length, 2);
    }

    // Spec scenario "A tap on Back sends one back command" and the inactive state sends nothing.
    function test_an_inactive_back_sends_nothing() {
        const f = createTemporaryObject(fakeComponent, testCase);
        f.state = H.state({
            "screen": "game",
            "back": "inactive"
        });
        const header = createTemporaryObject(headerComponent, testCase);
        header.back = "inactive";
        header.backTapped.connect(() => f.sendCommand({
                "cmd": "back"
            }));
        const back = H.find(header, "backButton");
        verify(back.visible);
        verify(!back.active);
        mouseClick(back);
        compare(f.commands.length, 0);
    }

    // Hostile `back` values on a non-home screen: drawn active, so the user is never stuck.
    function test_hostile_back_values_draw_active() {
        for (const v of [7, null, "x", [], true]) {
            const main = makeMain(H.state({
                "screen": "play",
                "back": v
            }));
            verify(H.find(main, "backButton").active, JSON.stringify(v));
        }
        // On Home, even `active` draws nothing.
        const main = makeMain(H.state({
            "screen": "menu",
            "back": "active"
        }));
        verify(!H.find(main, "backButton").visible);
    }

    // The title sits at x 248 on every screen.
    function test_the_title_is_at_x_248_everywhere() {
        for (const s of ["play", "setup", "practice", "games", "recent", "export"]) {
            const main = makeMain(H.stateFor(s));
            compare(main.screen, s, "rendered " + s);
            compare(H.find(main, "headerTitle").x, 248, s);
            verify(H.find(main, "headerTitle").visible, s);
        }
    }
}
