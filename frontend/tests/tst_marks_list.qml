pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// game-analysis 7.4: the list of the marked moves, and its routing in Main.qml.
TestCase {
    id: testCase

    name: "MarksList"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: listComponent

        MarksScreenWithHeader {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function makeList(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(listComponent, testCase, {
                "backend": fake
            });
    }

    function title(i) {
        return (i + 2) + ". Qxf7??  Blunder";
    }

    // A page of `from` .. `from + n - 1` of `count` marks.
    function page(from, n, count, number, pages, tag) {
        const rows = [];
        for (let i = from; i < from + n; i++)
            rows.push({
                "index": i,
                "title": title(i),
                "detail": "You had +0.8, now −4.1 · better Nc3" + (tag || "")
            });
        return H.state({
            "screen": "marks",
            "moves": ["e4", "e5"],
            "view": {
                "kind": "archive",
                "ply": 2,
                "plies": 2,
                "mode": "viewer"
            },
            "analysis": H.analysis({
                "state": "done",
                "canStart": false
            }),
            "marksView": {
                "page": number,
                "pages": pages,
                "count": count,
                "rows": rows,
                "empty": ""
            }
        });
    }

    function visibleRows(screen) {
        const out = [];
        for (let i = 0; i < 8; i++) {
            if (H.find(screen, "marks-row-" + i).visible)
                out.push(i);
        }
        return out;
    }

    function test_eleven_marks_are_eight_rows_and_three_on_the_second_page() {
        const screen = makeList(page(0, 8, 11, 1, 2));
        compare(visibleRows(screen), [0, 1, 2, 3, 4, 5, 6, 7]);
        compare(H.find(screen, "headerTitle").text, "Mistakes");
        compare(H.find(screen, "marksPage").text, "Page 1 of 2");
        compare(H.find(screen, "marks-row-title-0").text, "2. Qxf7??  Blunder");
        compare(H.find(screen, "marks-row-detail-0").text, "You had +0.8, now −4.1 · better Nc3");
        verify(!H.find(screen, "marks-earlier").active);
        verify(H.find(screen, "marks-later").active);
        mouseClick(H.find(screen, "marks-later"));
        compare(screen.backend.commands, [{
                    "cmd": "marksPage",
                    "page": 2
                }]);
        screen.backend.state = page(8, 3, 11, 2, 2);
        compare(visibleRows(screen), [0, 1, 2]);
        compare(H.find(screen, "marksPage").text, "Page 2 of 2");
        verify(H.find(screen, "marks-earlier").active);
        verify(!H.find(screen, "marks-later").active, "Later is drawn inactive on the last page");
        verify(H.find(screen, "marks-later").visible, "and not hidden");
        mouseClick(H.find(screen, "marks-later"));
        mouseClick(H.find(screen, "marks-earlier"));
        compare(screen.backend.commands.length, 2);
        compare(screen.backend.commands[1], {
            "cmd": "marksPage",
            "page": 1
        });
    }

    function test_no_marks_says_so_and_has_back() {
        const state = page(0, 0, 0, 1, 1);
        state.marksView.empty = "No mistakes found.";
        const screen = makeList(state);
        compare(visibleRows(screen), []);
        compare(H.find(screen, "marksMessage").text, "No mistakes found.");
        verify(H.find(screen, "marksMessage").visible);
        compare(H.find(screen, "marksPage").text, "");
        verify(H.find(screen, "backButton").active);
        verify(!H.find(screen, "marks-earlier").active && !H.find(screen, "marks-later").active);
        mouseClick(H.find(screen, "backButton"));
        compare(screen.backend.commands, [{
                    "cmd": "back"
                }]);
        // The text is there even when the backend sent none.
        state.marksView.empty = "";
        screen.backend.state = state;
        compare(H.find(screen, "marksMessage").text, "No mistakes found.");
    }

    function test_a_row_opens_the_mark_with_its_index() {
        const screen = makeList(page(8, 3, 11, 2, 2));
        mouseClick(H.find(screen, "marks-row-1"));
        compare(screen.backend.commands, [{
                    "cmd": "marksOpen",
                    "index": 9
                }]);
        // An empty row does nothing.
        mouseClick(H.find(screen, "marks-row-6"));
        compare(screen.backend.commands.length, 1);
    }

    function test_paging_marks_only_the_rows_that_changed() {
        const screen = makeList(page(0, 8, 11, 1, 2));
        compare(screen.dirty.rows, [0, 1, 2, 3, 4, 5, 6, 7], "the first draw is everything");
        screen.backend.state = page(0, 8, 11, 1, 2);
        compare(screen.dirty.rows, []);
        compare(screen.dirty.page, false);
        compare(screen.dirty.later, false);
        screen.backend.state = page(8, 3, 11, 2, 2);
        compare(screen.dirty.rows, [0, 1, 2, 3, 4, 5, 6, 7]);
        compare(screen.dirty.page, true);
        compare(screen.dirty.earlier, true);
        compare(screen.dirty.later, true);
        compare(screen.dirty.message, false);
        compare(screen.dirty.notice, false);
        // The same rows with one other line: that row only.
        const changed = page(8, 3, 11, 2, 2);
        changed.marksView.rows[1].detail = "other";
        screen.backend.state = changed;
        compare(screen.dirty.rows, [1]);
        compare(screen.dirty.page, false);
    }

    function test_the_list_is_a_1404_by_1872_layout_without_overlap() {
        const screen = makeList(page(0, 8, 11, 1, 2));
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        let bottom = 0;
        for (let i = 0; i < 8; i++) {
            const r = H.find(screen, "marks-row-" + i);
            compare(r.height, 150);
            // Neighbouring rows overlap by 3 px: their borders share one line.
            verify(r.y >= bottom - 3, "row " + i);
            bottom = r.y + r.height;
            const t = H.find(screen, "marks-row-title-" + i);
            verify(!t.truncated, "the title of row " + i + " is cut off");
        }
        let right = 0;
        for (const name of ["marks-earlier", "marks-later"]) {
            const b = H.find(screen, name);
            compare(b.height, 150);
            verify(b.y >= bottom);
            verify(b.x >= right, name);
            right = b.x + b.width;
            verify(b.y + b.height <= 1872);
        }
        verify(right <= 1404);
        verify(H.find(screen, "marksNotice").y + 50 <= 1872);
    }

    function test_the_list_is_hidden_on_other_screens() {
        const state = page(0, 3, 3, 1, 1);
        state.screen = "review";
        verify(!makeList(state).visible);
        verify(makeList(page(0, 3, 3, 1, 1)).visible);
        // No state at all: nothing to show, nothing sent.
        const none = makeList(null);
        verify(!none.visible);
    }

    function test_main_shows_the_list_for_its_screen_and_the_game_for_review() {
        const main = createTemporaryObject(mainComponent, testCase);
        const loader = main.children[0].children[0];
        loader.messageReceived(2, JSON.stringify(page(0, 3, 3, 1, 1)));
        verify(H.find(main, "marksPage").visible);
        verify(!H.find(main, "board").visible);
        const viewer = page(0, 3, 3, 1, 1);
        viewer.screen = "review";
        viewer.marksView = null;
        loader.messageReceived(2, JSON.stringify(viewer));
        verify(!H.find(main, "marksPage").visible);
        verify(H.find(main, "board").visible);
        // A list screen without a list falls back to Home: neither is shown.
        const broken = page(0, 3, 3, 1, 1);
        broken.marksView = null;
        loader.messageReceived(2, JSON.stringify(broken));
        verify(!H.find(main, "marksPage").visible);
        verify(!H.find(main, "board").visible);
        verify(H.find(main, "home-play").visible);
    }
}
