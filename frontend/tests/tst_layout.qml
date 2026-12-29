pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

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

        GameScreen {}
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

    // Spec scenario "The layout fits 1404×1872 portrait"
    function test_layout_fits_1404x1872_portrait() {
        const screen = makeScreen(H.state({}));
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        const status = H.find(screen, "statusLine");
        const board = H.find(screen, "board");
        const buttons = H.find(screen, "buttons");
        const list = H.find(screen, "moveList");
        // Top to bottom, in order, one under the other, nothing overlapping.
        const opponent = H.find(screen, "opponentLine");
        const notice = H.find(screen, "noticeLine");
        compare(opponent.y, 0);
        compare(opponent.height, 46);
        compare(status.y, 46);
        compare(status.height, 86);
        compare(status.width, 1404);
        compare(notice.y, 132);
        compare(notice.height, 44);
        compare(board.y, 176);
        compare(list.height, 142);
        compare(board.width, 1404);
        compare(board.height, 1404);
        compare(buttons.y, board.y + board.height);
        compare(list.y, buttons.y + buttons.height);
        compare(list.y + list.height, 1872);
        // All of them are visible and inside the screen: no page scrolling is needed.
        for (const item of [opponent, status, board, buttons, list]) {
            verify(item.visible);
            verify(item.x >= 0 && item.x + item.width <= screen.width, item.objectName);
            verify(item.y >= 0 && item.y + item.height <= screen.height, item.objectName);
        }
        // The board has 64 whole-pixel squares of 175 or 176 px, and they add up to 1404.
        let squares = 0;
        for (const file of "abcdefgh") {
            for (let rank = 1; rank <= 8; rank++) {
                const sq = H.find(board, "square-" + file + rank);
                verify(sq !== null, file + rank);
                verify(sq.width === 175 || sq.width === 176, sq.width);
                verify(sq.height === 175 || sq.height === 176, sq.height);
                squares++;
            }
        }
        compare(squares, 64);
        // Row 8 (a8..h8) and column a (a1..a8) tile the board exactly: no gaps, total 1404.
        let across = 0;
        let down = 0;
        for (const file of "abcdefgh")
            across += H.find(board, "square-" + file + "8").width;
        for (let rank = 1; rank <= 8; rank++)
            down += H.find(board, "square-a" + rank).height;
        compare(across, 1404);
        compare(down, 1404);
        // a1 is bottom-left for White and top-right when the board is flipped.
        const a1 = H.find(board, "square-a1");
        compare(a1.x, 0);
        compare(a1.y, Math.round(7 * 1404 / 8));
        screen.backend.state = H.state({
                "orientation": "black"
            });
        compare(H.find(board, "square-a1").x, Math.round(7 * 1404 / 8));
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
        compare(H.find(screen, "board").y, 176);
        compare(H.find(screen, "move-1").text, "1. Nf3 Nf6");
    }

    // Spec scenarios "A tablet without the role file" and "A reMarkable 2"
    function test_button_row_shares_its_width_by_the_visible_buttons() {
        const cases = [[true, "idle", 5, 280.8], [false, "idle", 4, 351], [false, "stopped", 5, 280.8], [true, "stopped", 6, 234]];
        for (const [available, engine, count, width] of cases) {
            const screen = makeScreen(H.state({
                    "boardAvailable": available,
                    "engine": engine
                }));
            compare(H.find(screen, "button-board").visible, available);
            let shown = 0;
            for (const name of ["newGame", "takeBack", "resign", "flip", "board", "restartEngine"]) {
                const b = H.find(screen, "button-" + name);
                if (!b.visible)
                    continue;
                shown++;
                verify(Math.abs(b.width - width) < 0.01, name + " " + b.width);
                verify(b.height >= 100 && b.width >= 120, name);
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
        for (const name of ["button-newGame", "button-takeBack", "button-resign", "button-flip", "button-board", "button-restartEngine"]) {
            const b = H.find(screen, name);
            verify(b !== null, name);
            verify(b.visible, name);
            verify(b.width >= 120, name + " width " + b.width);
            verify(b.height >= 100, name + " height " + b.height);
        }
        // Squares are about 175 px.
        verify(Math.abs(H.find(screen, "square-e4").width - 175) < 2);
        // Together the buttons fit the row.
        const row = H.find(screen, "buttons");
        let total = 0;
        for (const b of row.children)
            total += b.width;
        verify(total <= row.width + 0.5);
    }

    function test_buttons_in_dialogs_and_the_promotion_picker_are_large_enough() {
        const screen = makeScreen(H.state({
                "gameInProgress": true,
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                }
            }));
        const names = ["confirmYes", "confirmCancel", "choice-white", "choice-black", "level-Gentle", "level-Easy", "level-Normal", "level-Strong", "level-Max", "newGameStart", "newGameCancel"];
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
                "engine": "idle"
            }));
        const row = H.find(screen, "buttons");
        let total = 0;
        for (const b of row.children)
            total += b.width;
        verify(Math.abs(total - row.width) < 0.5, "the five buttons fill the row: " + total);
        screen.backend.state = H.state({
                "engine": "stopped"
            });
        total = 0;
        for (const b of row.children)
            total += b.width;
        verify(Math.abs(total - row.width) < 0.5, "the six buttons fill the row: " + total);
    }

    function test_the_move_list_does_not_coast_after_a_flick() {
        const list = H.find(makeScreen(H.state({})), "moveList");
        verify(list.flickDeceleration >= 100000);
    }
}
