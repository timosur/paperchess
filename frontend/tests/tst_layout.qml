pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "Helpers.js" as H
import "../GameGeometry.js" as Geo

TestCase {
    id: testCase

    name: "Layout"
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

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
        verify(screen !== null, "GameScreen did not load");
        return screen;
    }

    // Spec scenario "Full layout on the tablet resolution" (of "The layout fits 1404×1872 portrait")
    function test_layout_fits_1404x1872_portrait() {
        const screen = makeScreen(H.state({
                "status": "Your move"
            }));
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        const status = H.find(screen, "statusLine");
        const notice = H.find(screen, "noticeLine");
        const top = H.find(screen, "barTop");
        const board = H.find(screen, "board");
        const bottom = H.find(screen, "barBottom");
        const list = H.find(screen, "moveList");
        const buttons = H.find(screen, "buttons");
        // The header holds the status and notice lines (x 248, 1132 px wide); the regions start
        // at y 148, 244, 1524, 1620 and 1720, one under the other.
        compare(status.x, 248);
        compare(status.y, 6);
        compare(status.height, 86);
        compare(status.width, 1132);
        compare(notice.y, 96);
        compare(notice.height, 44);
        compare(top.y, 148);
        compare(top.height, 96);
        compare(board.y, 244);
        compare(board.x, 62);
        compare(board.width, 1280);
        compare(board.height, 1280);
        compare(bottom.y, 1524);
        compare(bottom.height, 96);
        compare(list.y, 1620);
        compare(list.height, 100);
        compare(buttons.y, 1720);
        compare(buttons.height, 152);
        compare(buttons.y + buttons.height, 1872);
        // Nothing overlaps and everything is visible and inside the screen.
        const regions = [status, top, board, bottom, list, buttons];
        for (let i = 0; i < regions.length; i++) {
            const item = regions[i];
            verify(item.visible, item.objectName);
            verify(item.x >= 0 && item.x + item.width <= screen.width, item.objectName);
            verify(item.y >= 0 && item.y + item.height <= screen.height, item.objectName);
            if (i > 0)
                verify(item.y >= regions[i - 1].y + regions[i - 1].height, item.objectName + " overlaps");
        }
        // There is no opponent line any more.
        compare(H.find(screen, "opponentLine"), null);
        // The board has 64 whole-pixel squares of 160 px, and they add up to 1280.
        let squares = 0;
        for (const file of "abcdefgh") {
            for (let rank = 1; rank <= 8; rank++) {
                const sq = H.find(board, "square-" + file + rank);
                verify(sq !== null, file + rank);
                compare(sq.width, 160);
                compare(sq.height, 160);
                squares++;
            }
        }
        compare(squares, 64);
        // a1 is bottom-left for White and top-right when the board is flipped.
        const a1 = H.find(board, "square-a1");
        compare(a1.x, 0);
        compare(a1.y, 7 * 160);
        screen.backend.state = H.state({
                "orientation": "black"
            });
        compare(H.find(board, "square-a1").x, 7 * 160);
        compare(H.find(board, "square-a1").y, 0);
    }

    function test_the_move_list_scrolls_inside_its_own_area() {
        const moves = [];
        for (let i = 0; i < 160; i++)
            moves.push(i % 2 === 0 ? "Nf3" : "Nf6");
        const screen = makeScreen(H.state({
                "moves": moves
            }));
        const list = H.find(screen, "moveList");
        verify(list.contentHeight > list.height, "the list must be longer than its area");
        verify(list.clip);
        // It shows the latest moves and can be scrolled back; the screen itself stays put.
        verify(list.contentY > 0);
        list.contentY = 0;
        compare(list.contentY, 0);
        compare(screen.y, 0);
        compare(H.find(screen, "board").y, 244);
        compare(H.find(screen, "move-1").text, "1. Nf3 Nf6");
    }

    // Spec scenarios "A tablet without the role file" and "A reMarkable 2"
    function test_button_row_shares_its_width_by_the_visible_buttons() {
        const cases = [[true, "idle", 5], [false, "idle", 4], [false, "stopped", 5], [true, "stopped", 6]];
        for (const [available, engine, count] of cases) {
            const screen = makeScreen(H.state({
                    "boardAvailable": available,
                    "engine": engine
                }));
            compare(H.find(screen, "button-board").visible, available);
            const widths = Geo.buttonRowWidths(1356, count, 12);
            let shown = 0;
            for (const name of ["moves", "takeBack", "resign", "flip", "board", "restartEngine"]) {
                const b = H.find(screen, "button-" + name);
                if (!b.visible)
                    continue;
                compare(b.width, widths[shown], name);
                verify(b.height >= 100 && b.width >= 120, name);
                shown++;
            }
            compare(shown, count);
        }
    }

    // Spec scenario "Buttons are large enough"
    function test_buttons_are_large_enough() {
        const screen = makeScreen(H.state({
                "engine": "stopped",
                "gameInProgress": true
            }));
        for (const name of ["button-moves", "button-takeBack", "button-resign", "button-flip", "button-board", "button-restartEngine"]) {
            const b = H.find(screen, name);
            verify(b !== null, name);
            verify(b.visible, name);
            verify(b.width >= 120, name + " width " + b.width);
            verify(b.height >= 100, name + " height " + b.height);
        }
        // Squares are 160 px.
        compare(H.find(screen, "square-e4").width, 160);
        // Together the buttons fit the row.
        const row = H.find(screen, "buttons");
        let total = 0;
        for (const b of row.children)
            total += b.width;
        verify(total + 12 * (row.children.length - 1) <= row.width + 0.5);
    }

    function test_buttons_in_dialogs_and_the_promotion_picker_are_large_enough() {
        const screen = makeScreen(H.state({
                "gameInProgress": true,
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                }
            }));
        const names = ["confirmYes", "confirmCancel"];
        for (const name of names) {
            const b = H.find(screen, name);
            verify(b !== null, name);
            verify(b.width >= 120 && b.height >= 100, name + " " + b.width + "x" + b.height);
        }
        const picker = H.find(screen, "promotionPicker");
        for (const p of ["q", "r", "b", "n"]) {
            const b = H.find(picker, "promotion-" + p);
            verify(b.width >= 120 && b.height >= 120, p);
        }
    }

    function test_the_fresh_state_shows_the_start_position_and_an_empty_move_list() {
        // Before any state message: the start position, no moves, no text.
        const screen = makeScreen(null);
        compare(H.find(screen, "statusLine").text, "");
        const board = H.find(screen, "board");
        compare(board.placement["e1"], "K");
        compare(board.placement["e8"], "k");
        compare(board.placement["a2"], "P");
        compare(Object.keys(board.placement).length, 32);
        compare(H.find(screen, "move-1"), null);
        // A start state without moves: the same.
        screen.backend.state = H.state({});
        compare(H.find(screen, "move-1"), null);
        compare(Object.keys(board.placement).length, 32);
    }

    function test_a_damaged_or_odd_state_does_not_break_the_screen() {
        const screen = makeScreen({});
        compare(H.find(screen, "statusLine").text, "");
        screen.backend.state = {
            "fen": "garbage///",
            "legalMoves": "no",
            "moves": 5,
            "orientation": 7
        };
        compare(H.find(screen, "board").orientation, "white");
        screen.backend.state = {
            "fen": "9/9/9/9/9/9/9/9 w - - 0 1",
            "moves": []
        };
        compare(Object.keys(H.find(screen, "board").placement).length, 0);
    }

    function test_the_hidden_restart_button_leaves_no_gap() {
        const screen = makeScreen(H.state({
                "engine": "idle",
                "boardAvailable": false
            }));
        const row = H.find(screen, "buttons");
        const shown = () => row.children.filter(b => b.visible && b.width > 0);
        let total = 0;
        for (const b of shown())
            total += b.width;
        verify(Math.abs(total + (shown().length - 1) * 12 - row.width) < 0.5, "the four buttons fill the row: " + total);
        screen.backend.state = H.state({
                "engine": "stopped",
                "boardAvailable": false
            });
        total = 0;
        for (const b of shown())
            total += b.width;
        verify(Math.abs(total + (shown().length - 1) * 12 - row.width) < 0.5, "the five buttons fill the row: " + total);
    }

    function test_the_move_list_does_not_coast_after_a_flick() {
        const list = H.find(makeScreen(H.state({})), "moveList");
        verify(list.flickDeceleration >= 100000);
    }

    // The button rows split 1356 px into integer widths that with the 12 px gaps fill x 24–1380
    // exactly, for 4 to 8 buttons.
    function test_button_rows_have_integer_widths_that_fill_the_row() {
        for (let count = 4; count <= 8; count++) {
            const widths = Geo.buttonRowWidths(1356, count, 12);
            compare(widths.length, count, count + " buttons");
            let x = 24;
            for (const w of widths) {
                verify(Number.isInteger(w), count + " buttons: width " + w);
                x += w + 12;
            }
            compare(x - 12, 1380, count + " buttons end at 1380");
        }
        // On the screen: 4, 5 and 6 visible buttons in the game screen's row.
        const cases = [[false, "idle", 4], [true, "idle", 5], [true, "stopped", 6]];
        for (const [available, engine, count] of cases) {
            const screen = makeScreen(H.state({
                    "boardAvailable": available,
                    "engine": engine
                }));
            const row = H.find(screen, "buttons");
            let x = 0;
            let shown = 0;
            for (const b of row.children) {
                if (!b.visible)
                    continue;
                shown++;
                verify(Number.isInteger(b.x) && Number.isInteger(b.width), b.objectName + " " + b.x + " " + b.width);
                compare(b.x, x, b.objectName);
                x += b.width + 12;
            }
            compare(shown, count);
            compare(row.x + x - 12, 1380, count + " buttons end at 1380");
        }
    }
}
