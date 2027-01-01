pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "Helpers.js" as H

// Looking back in the running game and the viewer of an archived game (game-archive, section 7).
TestCase {
    id: testCase

    name: "Viewer"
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

    readonly property string fenAfterE4: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
    readonly property string fenAfterE4E5: "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2"
    readonly property var sans: ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    function sorted(list) {
        return list.slice().sort();
    }

    function live(overrides) {
        return H.state(Object.assign({
                "screen": "offline",
                "moves": sans,
                "gameInProgress": true,
                "status": "Your move"
            }, overrides));
    }

    function looking(ply, overrides) {
        return live(Object.assign({
                "view": {
                    "kind": "live",
                    "ply": ply,
                    "plies": 6
                },
                "status": "Looking at move " + ply + " of 6",
                "legalMoves": []
            }, overrides));
    }

    function archived(ply, overrides) {
        return H.state(Object.assign({
                "screen": "review",
                "moves": sans,
                "view": {
                    "kind": "archive",
                    "ply": ply,
                    "plies": 6
                },
                "status": ply === 6 ? "Checkmate — you win." : "Move " + ply + " of 6",
                "legalMoves": []
            }, overrides));
    }

    function labels(row) {
        const out = [];
        for (const b of row.children)
            if (b.visible)
                out.push(b.label);
        return out;
    }

    // Spec scenarios "Look one move back" and "Moves with no move played"
    function test_moves_button_sends_look_back_and_is_inactive_without_a_move() {
        const fresh = makeScreen(H.state({
                "screen": "offline"
            }));
        const none = H.find(fresh, "button-moves");
        verify(none.visible);
        verify(!none.active);
        mouseClick(none);
        compare(fresh.backend.commands, []);
        const screen = makeScreen(live({}));
        compare(labels(H.find(screen, "buttons")).slice(0, 2), ["Moves", "Take back"]);
        verify(!H.find(screen, "stepButtons").visible);
        mouseClick(H.find(screen, "button-moves"));
        compare(screen.backend.commands, [{
                    "cmd": "look",
                    "to": "back"
                }]);
    }

    function test_looking_shows_the_step_row_instead_of_the_normal_one() {
        const screen = makeScreen(looking(5));
        verify(!H.find(screen, "buttons").visible);
        const row = H.find(screen, "stepButtons");
        verify(row.visible);
        compare(row.spacing, 12);
        compare(labels(row), ["Start", "Previous", "Next", "End", "Flip board"]);
        // The last button ends at the row's right edge (1356 px with 12 px gaps).
        const vis = row.children.filter(c => c.visible);
        const last = vis[vis.length - 1];
        compare(Math.round(last.mapToItem(screen, 0, 0).x + last.width), 24 + 1356);
        compare(H.find(screen, "statusLine").text, "Looking at move 5 of 6");
        const pairs = [["start", {
                        "cmd": "look",
                        "to": "start"
                    }], ["previous", {
                        "cmd": "look",
                        "to": "back"
                    }], ["next", {
                        "cmd": "look",
                        "to": "forward"
                    }], ["end", {
                        "cmd": "look",
                        "to": "end"
                    }], ["flip", {
                        "cmd": "flip"
                    }]];
        for (const pair of pairs) {
            const name = pair[0];
            const cmd = pair[1];
            const before = screen.backend.commands.length;
            mouseClick(H.find(screen, "step-" + name));
            compare(screen.backend.commands.length, before + 1, name);
            compare(screen.backend.commands[before], cmd);
        }
    }

    // Inactive buttons are drawn inactive, not hidden, and send nothing.
    function test_the_ends_draw_the_steps_inactive_and_keep_their_place() {
        const screen = makeScreen(looking(0));
        const places = {};
        for (const name of ["start", "previous", "next", "end", "flip"]) {
            const b = H.find(screen, "step-" + name);
            verify(b.visible, name);
            places[name] = [b.x, b.y, b.width, b.height];
        }
        verify(!H.find(screen, "step-start").active);
        verify(!H.find(screen, "step-previous").active);
        verify(H.find(screen, "step-next").active);
        mouseClick(H.find(screen, "step-previous"));
        compare(screen.backend.commands, []);
        screen.backend.state = looking(6);
        verify(!H.find(screen, "step-next").active);
        verify(H.find(screen, "step-end").active, "End leaves the running game");
        for (const name of Object.keys(places)) {
            const b = H.find(screen, "step-" + name);
            compare([b.x, b.y, b.width, b.height], places[name], name + " moved");
        }
        const view = makeScreen(archived(6));
        verify(!H.find(view, "step-end").active);
        verify(!H.find(view, "step-next").active);
        verify(H.find(view, "step-start").active);
    }

    // Spec scenario "Close" and "Step and return"
    function test_close_returns_to_the_normal_row() {
        const screen = makeScreen(looking(3));
        verify(H.find(screen, "stepButtons").visible);
        screen.backend.state = live({});
        verify(!H.find(screen, "stepButtons").visible);
        verify(H.find(screen, "buttons").visible);
    }

    function test_the_viewer_row_has_recent_games_and_goes_back_to_the_list() {
        const screen = makeScreen(archived(6));
        compare(labels(H.find(screen, "stepButtons")), ["Start", "Previous", "Next", "End", "Flip board", "Analyse"]);
        compare(H.find(screen, "statusLine").text, "Checkmate — you win.");
        verify(H.find(screen, "step-leave") === null, "no own exit in the viewer row; Back in the header goes to the list");
    }

    // Spec scenarios "Taps do nothing" and "Taps on the board do nothing"
    function test_taps_on_the_board_do_nothing_while_a_view_is_shown() {
        for (const state of [looking(2, {
                    "fen": fenAfterE4E5,
                    "legalMoves": ["d2d4", "g1f3"]
                }), archived(2, {
                    "fen": fenAfterE4E5,
                    "legalMoves": ["d2d4"]
                })]) {
            const screen = makeScreen(state);
            const board = H.find(screen, "board");
            for (const sq of ["d2", "g1", "e4", "e5", "d4"]) {
                mouseClick(H.find(screen, "square-" + sq));
                compare(board.selected, "", sq);
            }
            compare(screen.backend.commands, []);
        }
    }

    // Spec scenario "The game ends while the user looks"
    function test_no_game_over_panel_while_looking_or_in_the_viewer() {
        const screen = makeScreen(looking(2));
        const panel = H.find(screen, "gameOverPanel");
        screen.backend.state = looking(2, {
                "gameOver": true,
                "status": "Checkmate — you win."
            });
        verify(!panel.visible);
        const view = makeScreen(archived(6, {
                "gameOver": true
            }));
        verify(!H.find(view, "gameOverPanel").visible);
    }

    // Spec scenario "Open a game": the highlight is an outline and bold, not colour only
    function test_the_current_move_has_an_outline_and_a_bold_row() {
        const screen = makeScreen(archived(3));
        const list = H.find(screen, "moveList");
        compare(list.current, 3);
        compare(H.find(screen, "move-outline-2").visible, true);
        compare(H.find(screen, "move-outline-1").visible, false);
        compare(H.find(screen, "move-2").font.bold, true);
        compare(H.find(screen, "move-1").font.bold, false);
        const white = H.find(screen, "move-outline-2");
        verify(white.border.width >= 3);
        screen.backend.state = archived(4);
        const black = H.find(screen, "move-outline-2");
        verify(black.x > white.x - 1, "the outline moves to the other half");
        verify(H.find(screen, "move-outline-2").visible);
        screen.backend.state = archived(0);
        for (const n of [1, 2, 3])
            compare(H.find(screen, "move-outline-" + n).visible, false);
        // The running game marks nothing.
        const running = makeScreen(live({}));
        compare(H.find(running, "moveList").current, -1);
        for (const n of [1, 2, 3])
            compare(H.find(running, "move-outline-" + n).visible, false);
    }

    function test_the_list_scrolls_only_as_far_as_the_current_move_needs() {
        const moves = [];
        for (let i = 0; i < 160; i++)
            moves.push(i % 2 === 0 ? "Nf3" : "Nf6");
        const screen = makeScreen(archived(160, {
                "moves": moves,
                "view": {
                    "kind": "archive",
                    "ply": 160,
                    "plies": 160
                }
            }));
        const list = H.find(screen, "moveList");
        const bottom = list.contentY;
        verify(bottom > 0, "scrolled to the last move");
        const step = ply => screen.backend.state = archived(ply, {
                "moves": moves,
                "view": {
                    "kind": "archive",
                    "ply": ply,
                    "plies": 160
                }
            });
        step(159);
        compare(list.contentY, bottom, "a step that stays visible does not scroll");
        step(1);
        compare(list.contentY, 0);
        step(40);
        verify(list.contentY <= 4 * 46 && list.contentY + list.height >= 5 * 46, "the line of move 40 is visible");
    }

    // Spec scenario "Layout"
    function test_layout_of_the_three_rows() {
        for (const state of [live({
                    "boardAvailable": true,
                    "engine": "stopped"
                }), looking(3, {
                    "boardAvailable": true,
                    "engine": "stopped"
                }), archived(3)]) {
            const screen = makeScreen(state);
            const row = H.find(screen, state.view ? "stepButtons" : "buttons");
            const board = H.find(screen, "board");
            const list = H.find(screen, "moveList");
            verify(row.visible);
            compare(row.y, 1720);
            compare(list.y, 1620);
            compare(list.y + list.height, row.y);
            compare(row.y + row.height, 1872);
            verify(board.y + board.height + 96 <= list.y);
            let total = 0;
            for (const b of row.children) {
                if (!b.visible)
                    continue;
                verify(b.width >= 120 && b.height >= 100, b.objectName);
                const text = b.children.find(c => c.hasOwnProperty("truncated"));
                verify(!text.truncated, b.objectName + " is cut off");
                total += b.width + row.spacing;
            }
            verify(total - row.spacing <= row.width + 0.5, "the buttons and gaps fill the row");
            if (state.view)
                verify(H.find(screen, "step-end").width >= 200);
        }
    }

    // Spec scenario "Only what changed is redrawn"
    function test_one_step_marks_the_two_squares_two_list_rows_and_the_status() {
        const screen = makeScreen(looking(2, {
                "fen": fenAfterE4E5,
                "lastMove": {
                    "from": "e7",
                    "to": "e5"
                }
            }));
        screen.backend.state = looking(1, {
                "fen": fenAfterE4,
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            });
        compare(sorted(screen.dirty.squares), ["e2", "e4", "e5", "e7"]);
        compare(screen.dirty.moveList, false, "the list itself is the same");
        compare(screen.dirty.moveRows, [0]);
        compare(screen.dirty.status, true);
        compare(screen.dirty.buttons, false);
        compare(screen.dirty.bars, {
                "top": false,
                "bottom": false
            });
        // Ply 2 to 3 moves the highlight from row 0 to row 1.
        screen.backend.state = looking(2, {
                "fen": fenAfterE4E5
            });
        screen.backend.state = looking(3, {
                "fen": fenAfterE4E5
            });
        compare(sorted(screen.dirty.moveRows), [0, 1]);
    }

    function test_entering_and_leaving_the_step_row_marks_the_row_and_the_status_only() {
        const screen = makeScreen(live({}));
        screen.backend.state = looking(5, {
                "fen": fenAfterE4,
                "notice": "Your move is waiting. Tap End."
            });
        compare(screen.dirty.buttons, true);
        compare(screen.dirty.status, true);
        compare(screen.dirty.notice, true);
        compare(screen.dirty.squares.length > 0, true, "the squares that differ");
        compare(screen.dirty.moveList, false);
        compare(screen.dirty.moveRows, [2]);
        screen.backend.state = live({});
        compare(screen.dirty.buttons, true);
        compare(screen.dirty.moveRows, [2]);
        compare(screen.dirty.status, true);
    }

    // Spec scenario "Castling and en passant"
    function test_a_step_over_castling_marks_four_squares_and_en_passant_three() {
        const before = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1";
        const after = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1 b kq - 1 1";
        const screen = makeScreen(archived(0, {
                "fen": before
            }));
        screen.backend.state = archived(1, {
            "fen": after,
            "lastMove": {
                "from": "e1",
                "to": "g1"
            }
        });
        compare(sorted(screen.dirty.squares), ["e1", "f1", "g1", "h1"]);
        const ep = makeScreen(archived(0, {
                "fen": "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"
            }));
        ep.backend.state = archived(1, {
            "fen": "4k3/8/3P4/8/8/8/8/4K3 b - - 0 1",
            "lastMove": {
                "from": "e5",
                "to": "d6"
            }
        });
        compare(sorted(ep.dirty.squares), ["d5", "d6", "e5"]);
    }

    function test_a_jump_marks_the_squares_that_differ_and_never_the_whole_board() {
        const screen = makeScreen(archived(2, {
                "fen": fenAfterE4E5
            }));
        screen.backend.state = archived(0);
        verify(screen.dirty.squares.length < 64);
        verify(screen.dirty.squares.length >= 4);
    }
}
