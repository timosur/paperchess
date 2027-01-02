pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "Helpers.js" as H

// The list of archived games (game-archive, section 6.2).
TestCase {
    id: testCase

    name: "Recent"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: recentComponent

        RecentScreenWithHeader {}
    }

    function makeList(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(recentComponent, testCase, {
                "backend": fake
            });
    }

    function row(i, tag) {
        return {
            "id": "00000000000000" + (i < 10 ? "0" : "") + String(i),
            "title": "You won — checkmate",
            "detail": "Stockfish · 1800 · You played White · " + (i + 4) + " moves · 30 Dec" + tag
        };
    }

    function page(n, page, pages, tag) {
        const rows = [];
        for (let i = 0; i < n; i++)
            rows.push(row(i, tag || ""));
        return H.state({
                "screen": "recent",
                "recentCount": 11,
                "recent": {
                    "count": 11,
                    "page": page,
                    "pages": pages,
                    "unreadable": false,
                    "rows": rows
                }
            });
    }

    // Spec scenario "A page of games"
    function test_a_page_shows_the_rows_the_page_line_and_the_buttons() {
        const list = makeList(page(8, 1, 2));
        verify(list.visible);
        compare(H.find(list, "recentPage").text, "Page 1 of 2");
        for (let i = 0; i < 8; i++) {
            const r = H.find(list, "recent-row-" + i);
            verify(r.visible);
            compare(H.find(list, "recent-row-title-" + i).text, "You won — checkmate");
            compare(H.find(list, "recent-row-detail-" + i).text, "Stockfish · 1800 · You played White · " + (i + 4) + " moves · 30 Dec");
        }
        verify(!H.find(list, "recent-newer").active, "Newer is inactive on page 1");
        verify(H.find(list, "recent-older").active);
        verify(H.find(list, "backButton").active);
        compare(H.find(list, "recentMessage").visible, false);
        mouseClick(H.find(list, "recent-newer"));
        compare(list.backend.commands, [], "an inactive button sends nothing");
        mouseClick(H.find(list, "recent-older"));
        compare(list.backend.commands, [{
                    "cmd": "recentPage",
                    "page": 2
                }]);
        list.backend.state = page(3, 2, 2);
        compare(H.find(list, "recentPage").text, "Page 2 of 2");
        verify(H.find(list, "recent-newer").active);
        verify(!H.find(list, "recent-older").active);
        verify(!H.find(list, "recent-row-3").visible, "only three rows on the last page");
        mouseClick(H.find(list, "recent-newer"));
        compare(list.backend.commands[1], {
                "cmd": "recentPage",
                "page": 1
            });
    }

    function test_tapping_a_row_opens_that_game_and_back_goes_back() {
        const state = page(5, 1, 1);
        const list = makeList(state);
        mouseClick(H.find(list, "recent-row-2"));
        compare(list.backend.commands, [{
                    "cmd": "openGame",
                    "id": state.recent.rows[2].id
                }]);
        mouseClick(H.find(list, "recent-row-6"));
        compare(list.backend.commands.length, 1, "an empty place sends nothing");
        mouseClick(H.find(list, "backButton"));
        compare(list.backend.commands[1], {
                "cmd": "back"
            });
    }

    // Spec scenario "No games"
    function test_no_games_says_so_and_back_works() {
        const list = makeList(H.state({
                "screen": "recent",
                "recent": {
                    "count": 0,
                    "page": 1,
                    "pages": 1,
                    "unreadable": false,
                    "rows": []
                }
            }));
        compare(H.find(list, "recentMessage").text, "No games yet.");
        verify(H.find(list, "recentMessage").visible);
        compare(H.find(list, "recentPage").text, "");
        verify(!H.find(list, "recent-row-0").visible);
        verify(!H.find(list, "recent-newer").active);
        verify(!H.find(list, "recent-older").active);
        mouseClick(H.find(list, "backButton"));
        compare(list.backend.commands, [{
                    "cmd": "back"
                }]);
    }

    // Spec scenario "Directory unreadable"
    function test_an_unreadable_folder_says_so() {
        const list = makeList(H.state({
                "screen": "recent",
                "recentUnreadable": true,
                "recent": {
                    "count": 0,
                    "page": 1,
                    "pages": 1,
                    "unreadable": true,
                    "rows": []
                }
            }));
        compare(H.find(list, "recentMessage").text, "Recent games could not be read.");
        verify(H.find(list, "backButton").active);
    }

    function test_a_notice_from_the_backend_shows_under_the_buttons() {
        const state = page(2, 1, 1);
        state.notice = "This game could not be read.";
        const list = makeList(state);
        compare(H.find(list, "recentNotice").text, "This game could not be read.");
    }

    function test_the_list_is_hidden_on_other_screens_and_before_the_first_state() {
        verify(!makeList(null).visible);
        verify(!makeList(H.state({})).visible);
        verify(!makeList(H.state({
                "screen": "offline"
            })).visible);
    }

    // Spec scenario "Layout"
    function test_layout_eight_rows_and_three_buttons_fit_without_overlap() {
        const list = makeList(page(8, 1, 2));
        const names = ["headerTitle", "recentPage"];
        for (let i = 0; i < 8; i++)
            names.push("recent-row-" + i);
        names.push("backButton", "recent-newer", "recent-older", "recentNotice");
        const shown = [];
        for (const name of names) {
            const item = H.find(list, name);
            verify(item !== null, name);
            verify(item.visible, name);
            verify(item.x >= 0 && item.y >= 0 && item.x + item.width <= 1404 && item.y + item.height <= 1872, name + " is off the screen");
            if (name.startsWith("recent-"))
                verify(item.width >= 120 && item.height >= 100, name + " is too small");
            shown.push([name, item]);
        }
        for (let i = 0; i < shown.length; i++) {
            for (let j = i + 1; j < shown.length; j++) {
                const [, a] = shown[i];
                const [, b] = shown[j];
                // Neighbouring rows overlap by 3 px: their borders share one line.
                verify(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y + 3 || b.y + b.height <= a.y + 3, shown[i][0] + " overlaps " + shown[j][0]);
            }
        }
        for (let i = 0; i < 8; i++) {
            compare(H.find(list, "recent-row-" + i).height, 150);
            for (const part of ["recent-row-title-", "recent-row-detail-"]) {
                const t = H.find(list, part + i);
                verify(!t.truncated, part + i + " is cut off");
                verify(t.contentHeight <= t.height + 0.5);
            }
        }
        const buttons = ["backButton", "recent-newer", "recent-older"];
        for (const name of buttons) {
            const text = H.find(list, name).children.find(c => c.hasOwnProperty("truncated"));
            verify(!text.truncated);
        }
        verify(H.find(list, "headerTitle").contentWidth <= 1260);
    }

    // icon-set: stacked rows are placed at `top + i*(height-3)`, so neighbouring borders overlap
    // into one 3 px line while each row keeps its full height as touch area.
    function test_stacked_rows_share_one_line() {
        const list = makeList(page(8, 1, 2));
        for (let i = 0; i < 8; i++) {
            const r = H.find(list, "recent-row-" + i);
            compare(r.height, 150, "row " + i);
            if (i > 0)
                compare(r.y, H.find(list, "recent-row-" + (i - 1)).y + 150 - 3, "row " + i);
        }
    }

    // The longest row texts still fit in two lines.
    function test_the_longest_row_texts_fit() {
        const state = page(8, 1, 2);
        for (const r of state.recent.rows) {
            r.title = "Draw — insufficient material";
            r.detail = "Stockfish · 1800 · You played Black · 540 moves · 30 Dec 2025";
        }
        const list = makeList(state);
        for (let i = 0; i < 8; i++) {
            const title = H.find(list, "recent-row-title-" + i);
            verify(!title.truncated);
            verify(title.contentWidth <= title.width);
            const detail = H.find(list, "recent-row-detail-" + i);
            verify(!detail.truncated);
            verify(detail.contentWidth <= detail.width);
        }
    }

    // Spec scenario "Layout", the dirty set: paging marks only what changes.
    function test_a_page_change_marks_only_the_rows_and_buttons_that_changed() {
        const list = makeList(page(8, 1, 2));
        compare(list.dirty.rows, [0, 1, 2, 3, 4, 5, 6, 7], "the first draw is everything");
        // The same page again: nothing.
        list.backend.state = page(8, 1, 2);
        compare(list.dirty.rows, []);
        compare(list.dirty.page, false);
        compare(list.dirty.message, false);
        compare(list.dirty.newer, false);
        compare(list.dirty.older, false);
        // Page 2 of 2 with three games: the three rows change, five go empty, the line and both arrows change.
        list.backend.state = page(3, 2, 2, "x");
        compare(list.dirty.rows, [0, 1, 2, 3, 4, 5, 6, 7]);
        compare(list.dirty.page, true);
        compare(list.dirty.newer, true);
        compare(list.dirty.older, true);
        compare(list.dirty.message, false);
        // One row of the same page changes: only that one.
        const state = page(3, 2, 2, "x");
        state.recent.rows[1].detail = "Stockfish · 1800 · You played White · 40 moves · 1 Jan";
        list.backend.state = state;
        compare(list.dirty.rows, [1]);
        compare(list.dirty.page, false);
        compare(list.dirty.newer, false);
        compare(list.dirty.notice, false);
        // A notice from the backend (a row that could not be opened) is marked, and only it.
        const noticed = page(3, 2, 2, "x");
        noticed.recent.rows[1].detail = state.recent.rows[1].detail;
        noticed.notice = "This game could not be read.";
        list.backend.state = noticed;
        compare(list.dirty.notice, true);
        compare(list.dirty.rows, []);
        compare(list.dirty.page, false);
        list.backend.state = noticed;
        compare(list.dirty.notice, false);
    }
}
