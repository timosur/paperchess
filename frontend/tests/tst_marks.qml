pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// The marks and the coordinates of the board (spec requirements "The last move and a check are
// marked" and "The board shows coordinates"). How they look on e-ink is a manual check.
TestCase {
    id: testCase

    name: "Marks"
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
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    function square(screen, name) {
        return H.find(screen, "square-" + name);
    }

    // The squares whose mark of this kind ("mark-last", "mark-check") is shown.
    function marked(screen, kind) {
        const out = [];
        for (const name of ["a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1", "a2", "b2", "c2", "d2", "e2", "f2", "g2", "h2", "a3", "b3", "c3", "d3", "e3", "f3", "g3", "h3", "a4", "b4", "c4", "d4", "e4", "f4", "g4", "h4", "a5", "b5", "c5", "d5", "e5", "f5", "g5", "h5", "a6", "b6", "c6", "d6", "e6", "f6", "g6", "h6", "a7", "b7", "c7", "d7", "e7", "f7", "g7", "h7", "a8", "b8", "c8", "d8", "e8", "f8", "g8", "h8"]) {
            if (H.find(square(screen, name), kind).visible)
                out.push(name);
        }
        return out;
    }

    // Spec scenario "Stockfish's move"
    function test_the_two_squares_of_the_last_move_are_marked_and_no_other() {
        const screen = makeScreen(H.state({
                "lastMove": {
                    "from": "g8",
                    "to": "f6"
                }
            }));
        compare(marked(screen, "mark-last"), ["g8", "f6"].sort());
        compare(marked(screen, "mark-check"), []);
    }

    // Spec scenario "Check"
    function test_the_king_in_check_is_marked_and_the_mark_goes_with_the_check() {
        const screen = makeScreen(H.state({
                "check": "e1"
            }));
        compare(marked(screen, "mark-check"), ["e1"]);
        screen.backend.state = H.state({});
        compare(marked(screen, "mark-check"), []);
    }

    // Spec scenario "Take back to the start"
    function test_no_square_is_marked_when_there_is_no_move() {
        const screen = makeScreen(H.state({
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            }));
        compare(marked(screen, "mark-last").length, 2);
        screen.backend.state = H.state({});
        compare(marked(screen, "mark-last"), []);
        compare(marked(screen, "mark-check"), []);
    }

    // Spec scenario "Hostile marks" (State.js cleans the state; the board does not trust it either)
    function test_hostile_marks_draw_nothing() {
        const bad = [
            {
                "check": "z9"
            },
            {
                "lastMove": {
                    "from": "e2",
                    "to": "z9"
                }
            },
            {
                "lastMove": {
                    "from": "e2"
                }
            },
            {
                "lastMove": [1, 2],
                "check": 5
            }
        ];
        for (const state of bad) {
            const screen = makeScreen(H.state(state));
            compare(marked(screen, "mark-last"), []);
            compare(marked(screen, "mark-check"), []);
        }
    }

    function test_a_selected_square_of_the_last_move_shows_the_selection_frame_only() {
        const screen = makeScreen(H.state({
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                }
            }));
        const board = H.find(screen, "board");
        board.tap("e2");
        compare(board.selected, "e2");
        compare(square(screen, "e2").border.width, 10);
        verify(!H.find(square(screen, "e2"), "mark-last").visible);
        verify(H.find(square(screen, "e4"), "mark-last").visible);
    }

    function childIndex(item, predicate) {
        for (let i = 0; i < item.children.length; i++) {
            if (predicate(item.children[i]))
                return i;
        }
        return -1;
    }

    // A capture target is drawn under the piece, not as a ring over it; an empty target is a dot.
    function test_a_capture_target_is_drawn_under_the_piece_and_an_empty_target_is_a_dot() {
        const screen = makeScreen(H.state({
                "fen": "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1",
                "legalMoves": ["e4e5", "e4d5"]
            }));
        const board = H.find(screen, "board");
        board.tap("e4");
        compare(board.selected, "e4");
        const capture = square(screen, "d5");
        const capMark = H.find(capture, "mark-capture");
        verify(capMark !== null, "capture mark exists");
        verify(capMark.visible);
        verify(!H.find(capture, "mark-target").visible);
        const markIndex = childIndex(capture, c => c === capMark);
        const pieceIndex = childIndex(capture, c => c.piece !== undefined);
        verify(pieceIndex >= 0);
        verify(markIndex < pieceIndex, "the capture mark is below the piece");
        const empty = square(screen, "e5");
        verify(H.find(empty, "mark-target").visible);
        verify(!H.find(empty, "mark-capture").visible);
        verify(!H.find(square(screen, "a1"), "mark-target").visible);
    }

    // Spec scenario "Flipped board"
    function test_coordinates_follow_the_side_at_the_bottom() {
        const white = makeScreen(H.state({}));
        const bottom = ["a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1"];
        const left = ["a8", "a7", "a6", "a5", "a4", "a3", "a2", "a1"];
        compare(bottom.map(n => H.find(square(white, n), "coord-file").text).join(""), "abcdefgh");
        compare(left.map(n => H.find(square(white, n), "coord-rank").text).join(""), "87654321");
        const black = makeScreen(H.state({
                "orientation": "black"
            }));
        // Left to right on screen the bottom row is h..a; top to bottom the left column 1..8.
        compare(["h8", "g8", "f8", "e8", "d8", "c8", "b8", "a8"].map(n => H.find(square(black, n), "coord-file").text).join(""), "hgfedcba");
        compare(["h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8"].map(n => H.find(square(black, n), "coord-rank").text).join(""), "12345678");
    }

    function test_only_the_bottom_row_and_the_left_column_carry_coordinates() {
        const screen = makeScreen(H.state({}));
        let files = 0;
        let ranks = 0;
        for (const name of ["a1", "b1", "c4", "h8", "a8", "h1", "d5"]) {
            files += H.find(square(screen, name), "coord-file").visible ? 1 : 0;
            ranks += H.find(square(screen, name), "coord-rank").visible ? 1 : 0;
        }
        compare(files, 3, "a1, b1, h1");
        compare(ranks, 2, "a1, a8");
    }
}
