pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// Task 6.2: the dirty set is the screen's model of what is redrawn after a state message. How
// the real e-ink refresh behaves is a manual check (10.12).
TestCase {
    id: testCase

    name: "Dirty"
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

    readonly property string afterE4: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
    readonly property string castleBefore: "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1"
    readonly property string castleAfter: "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1 b kq - 1 1"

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

    // Spec scenario "Refresh after a quiet move"
    function test_a_quiet_move_marks_two_squares_the_move_list_and_the_status() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "fen": afterE4,
                "turn": "black",
                "moves": ["e4"],
                "status": "Stockfish is thinking…"
            });
        compare(sorted(screen.dirty.squares), ["e2", "e4"]);
        compare(screen.dirty.moveList, true);
        compare(screen.dirty.status, true);
        compare(screen.dirty.bars, nothing);
        compare(screen.dirty.clocks, nothing);
    }

    // Spec scenario "Refresh after castling"
    function test_castling_marks_four_squares() {
        const screen = makeScreen(H.state({
                "fen": castleBefore
            }));
        screen.backend.state = H.state({
                "fen": castleAfter,
                "moves": ["O-O"]
            });
        compare(sorted(screen.dirty.squares), ["e1", "f1", "g1", "h1"]);
    }

    function test_en_passant_marks_three_squares() {
        const screen = makeScreen(H.state({
                "fen": "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"
            }));
        screen.backend.state = H.state({
                "fen": "4k3/8/3P4/8/8/8/8/4K3 b - - 0 1",
                "moves": ["exd6"]
            });
        compare(sorted(screen.dirty.squares), ["d5", "d6", "e5"]);
    }

    function test_a_capture_marks_two_squares() {
        const screen = makeScreen(H.state({
                "fen": "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1"
            }));
        screen.backend.state = H.state({
                "fen": "4k3/8/8/3P4/8/8/8/4K3 b - - 0 1"
            });
        compare(sorted(screen.dirty.squares), ["d5", "e4"]);
    }

    // Spec requirement "Only changed areas refresh": the unchanged areas are not marked, and
    // the squares that are not marked are not touched.
    function test_nothing_else_is_marked_and_untouched_squares_do_not_change() {
        const screen = makeScreen(H.state({
                "moves": [],
                "status": "x"
            }));
        const board = H.find(screen, "board");
        const before = {};
        for (const sq of board.children)
            if (sq.objectName.startsWith("square-"))
                before[sq.objectName] = sq.redraws;
        // Same position, same list, same status: nothing is marked.
        screen.backend.state = H.state({
                "moves": [],
                "status": "x"
            });
        compare(screen.dirty.squares, []);
        compare(screen.dirty.moveList, false);
        compare(screen.dirty.status, false);
        // A quiet move changes the status only here: still no square besides the two.
        screen.backend.state = H.state({
                "fen": afterE4,
                "moves": ["e4"],
                "status": "x"
            });
        compare(screen.dirty.moveList, true);
        compare(screen.dirty.status, false);
        let changed = [];
        for (const sq of board.children) {
            if (sq.objectName.startsWith("square-") && sq.redraws !== before[sq.objectName])
                changed.push(sq.objectName);
        }
        compare(sorted(changed), ["square-e2", "square-e4"]);
    }

    function test_flipping_the_board_marks_every_square() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "orientation": "black"
            });
        compare(screen.dirty.squares.length, 64);
    }

    function test_the_first_state_marks_everything() {
        const screen = makeScreen(null);
        compare(screen.dirty.squares.length, 64);
        compare(screen.dirty.moveList, true);
        compare(screen.dirty.status, true);
        compare(screen.dirty.bars, {
                "top": true,
                "bottom": true
            });
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": true
            });
    }

    // The status and notice lines have their own dirty flags: only the line that changed is marked.
    function test_the_dirty_set_names_each_header_line() {
        const screen = makeScreen(H.state({
                "status": "Your move",
                "notice": ""
            }));
        compare(screen.dirty.notice, true, "the first draw marks everything");
        const base = {
            "status": "Your move",
            "notice": ""
        };
        screen.backend.state = H.state(base);
        compare(screen.dirty.status, false);
        compare(screen.dirty.notice, false);
        for (const key of ["status", "notice"]) {
            const changed = Object.assign({}, base);
            changed[key] = "something else";
            screen.backend.state = H.state(changed);
            for (const other of ["status", "notice"])
                compare(screen.dirty[other], other === key, key + " changed, " + other);
            screen.backend.state = H.state(base);
        }
    }

    readonly property string afterExd5: "rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 2"
    readonly property string beforeExd5: "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    readonly property var nothing: ({
            "top": false,
            "bottom": false
        })

    // Spec scenario "Refresh after a quiet move": no bar, no clock.
    function test_a_quiet_move_marks_no_bar() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "fen": afterE4,
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            });
        compare(screen.dirty.bars, nothing);
        compare(screen.dirty.clocks, nothing);
    }

    // Spec scenario "Refresh after a capture": the bar of the side that took; the other only when
    // its lead changes.
    function test_a_capture_marks_the_capturers_bar_and_the_other_only_when_its_lead_changes() {
        const screen = makeScreen(H.state({
                "fen": beforeExd5
            }));
        // White takes and gets ahead: its bar (at the bottom) is marked, Black's (its lead stays 0) not.
        screen.backend.state = H.state({
                "fen": afterExd5,
                "players": H.players({
                    "white": {
                        "captured": "p",
                        "lead": 1
                    }
                })
            });
        compare(screen.dirty.bars, {
                "top": false,
                "bottom": true
            });
        compare(screen.dirty.clocks, nothing);
        // Black takes back and the lead goes: both bars change (White's lead goes, Black gets a piece).
        screen.backend.state = H.state({
                "fen": afterE4,
                "players": H.players({
                    "white": {
                        "captured": "p"
                    },
                    "black": {
                        "captured": "P"
                    }
                })
            });
        compare(screen.dirty.bars, {
                "top": true,
                "bottom": true
            });
    }

    // Spec scenario "Promotion": the bar of the side whose lead changed.
    function test_a_promotion_marks_the_bar_whose_lead_changed() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "players": H.players({
                    "white": {
                        "lead": 8
                    }
                })
            });
        compare(screen.dirty.bars, {
                "top": false,
                "bottom": true
            });
    }

    // Spec scenario "A clock tick": only that clock box.
    function test_a_clock_tick_marks_only_that_clock() {
        const screen = makeScreen(H.state({
                "players": H.players({
                    "black": {
                        "clock": "9:58",
                        "clockRunning": true
                    },
                    "white": {
                        "clock": "10:00"
                    }
                })
            }));
        screen.backend.state = H.state({
                "players": H.players({
                    "black": {
                        "clock": "9:57",
                        "clockRunning": true
                    },
                    "white": {
                        "clock": "10:00"
                    }
                })
            });
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": false
            });
        compare(screen.dirty.bars, nothing);
        compare(screen.dirty.squares.length, 0);
        compare(screen.dirty.moveList, false);
        compare(screen.dirty.status, false);
        compare(screen.dirty.notice, false);
        compare(screen.dirty.buttons, false);
        // The inversion alone marks the box too.
        screen.backend.state = H.state({
                "players": H.players({
                    "black": {
                        "clock": "9:57"
                    },
                    "white": {
                        "clock": "10:00"
                    }
                })
            });
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": false
            });
    }

    // Spec scenario "The board is flipped": all squares, both bars, both clocks, once.
    function test_flip_board_marks_all_squares_both_bars_and_both_clocks() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "orientation": "black"
            });
        compare(screen.dirty.squares.length, 64);
        compare(screen.dirty.bars, {
                "top": true,
                "bottom": true
            });
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": true
            });
        // The same state again marks nothing.
        screen.backend.state = H.state({
                "orientation": "black"
            });
        compare(screen.dirty.squares.length, 0);
        compare(screen.dirty.bars, nothing);
        compare(screen.dirty.clocks, nothing);
    }

    // The bars are marked by place: after a flip the same change marks the other bar.
    function test_the_marked_bar_follows_the_board() {
        const screen = makeScreen(H.state({
                "orientation": "black"
            }));
        screen.backend.state = H.state({
                "orientation": "black",
                "players": H.players({
                    "white": {
                        "captured": "p",
                        "lead": 1
                    }
                })
            });
        compare(screen.dirty.bars, {
                "top": true,
                "bottom": false
            });
    }

    // Spec scenario "Refresh after a quiet move": the squares of the move before it are marked too.
    function test_a_quiet_move_marks_the_squares_of_the_move_before_it() {
        const screen = makeScreen(H.state({
                "fen": afterE4,
                "moves": ["e4"],
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            }));
        screen.backend.state = H.state({
                "fen": "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2",
                "moves": ["e4", "e5"],
                "lastMove": {
                    "from": "e7",
                    "to": "e5"
                }
            });
        compare(sorted(screen.dirty.squares), ["e2", "e4", "e5", "e7"]);
        compare(screen.dirty.moveList, true);
    }

    // The first move of a game marks only its two squares.
    function test_the_first_move_marks_only_its_two_squares() {
        const screen = makeScreen(H.state({}));
        screen.backend.state = H.state({
                "fen": afterE4,
                "moves": ["e4"],
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            });
        compare(sorted(screen.dirty.squares), ["e2", "e4"]);
    }

    // Spec scenario "Refresh after castling"
    function test_castling_marks_the_squares_of_the_move_before_it() {
        const screen = makeScreen(H.state({
                "fen": castleBefore,
                "lastMove": {
                    "from": "b8",
                    "to": "c8"
                }
            }));
        screen.backend.state = H.state({
                "fen": castleAfter,
                "moves": ["O-O"],
                "lastMove": {
                    "from": "e1",
                    "to": "g1"
                }
            });
        compare(sorted(screen.dirty.squares), ["b8", "c8", "e1", "f1", "g1", "h1"]);
    }

    // Spec scenario "Refresh after a check"
    function test_a_check_marks_the_king_square_when_it_appears_and_when_it_goes() {
        const base = "4k3/8/8/8/8/8/4R3/4K3 b - - 0 1";
        const screen = makeScreen(H.state({
                "fen": base
            }));
        screen.backend.state = H.state({
                "fen": base,
                "check": "e8"
            });
        compare(screen.dirty.squares, ["e8"]);
        screen.backend.state = H.state({
                "fen": base
            });
        compare(screen.dirty.squares, ["e8"]);
    }
}
