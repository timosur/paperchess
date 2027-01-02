pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "../Board.js" as Board
import "Helpers.js" as H

// game-analysis 7.2 and 7.3: the viewer with the analysis button, the Mistakes row, the arrows
// and the evaluation bar, at 1404×1872.
TestCase {
    id: testCase

    name: "AnalysisViewer"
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

    readonly property var sans: ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]
    readonly property string fenBefore: "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2"
    readonly property string fenAfter: "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    // An archived game of 6 moves, at `ply`, with this analysis.
    function archived(ply, analysis, overrides) {
        return H.state(Object.assign({
                "screen": "review",
                "moves": sans,
                "view": {
                    "kind": "archive",
                    "ply": ply,
                    "plies": 6,
                    "mode": "viewer"
                },
                "status": "Move " + ply + " of 6",
                "legalMoves": [],
                "analysis": analysis
            }, overrides));
    }

    // The viewer at the marked move: ply 2, the position before Nf3.
    function atMark(analysis, overrides) {
        return archived(2, H.analysis(Object.assign({
                "state": "done",
                "done": 7,
                "marks": 2,
                "markedPlies": [2, 4],
                "markIndex": 0,
                "evaluation": {
                    "text": "+0.4",
                    "percent": 54.5
                }
            }, analysis)), Object.assign({
                "view": {
                    "kind": "archive",
                    "ply": 2,
                    "plies": 6,
                    "mode": "mistakes"
                },
                "fen": fenBefore,
                "status": "2. Nf3?? — Blunder",
                "notice": "Better: Nc3 (+0.4). After your move: −5.2.",
                "marks": [H.mark(), H.mark({
                        "ply": 4,
                        "number": 3,
                        "san": "Bb5"
                    })],
                "mark": H.mark()
            }, overrides));
    }

    function button(screen, name) {
        const b = H.find(screen, name);
        verify(b !== null, name);
        return b;
    }

    function labels(row) {
        const out = [];
        for (const b of row.children) {
            if (b.visible)
                out.push(b.label);
        }
        return out;
    }

    // ---- 7.2 the analysis button ----

    function test_the_analysis_button_reads_analyse_stop_or_mistakes() {
        const cases = [
            [H.analysis({
                    "state": "none"
                }), "Analyse", true],
            [H.analysis({
                    "state": "partial",
                    "marks": 0
                }), "Analyse", true],
            [H.analysis({
                    "state": "stopped",
                    "marks": 0
                }), "Analyse", true],
            [H.analysis({
                    "state": "failed"
                }), "Analyse", true],
            [H.analysis({
                    "state": "running",
                    "canStart": false
                }), "Stop", true],
            [H.analysis({
                    "state": "done",
                    "canStart": false
                }), "Mistakes", true],
            [H.analysis({
                    "state": "partial",
                    "marks": 2
                }), "Analyse", true]
        ];
        for (const [a, label, active] of cases) {
            const b = button(makeScreen(archived(3, a)), "step-analysis");
            compare(b.label, label, JSON.stringify(a));
            compare(b.active, active, JSON.stringify(a));
            compare(b.visible, true);
        }
    }

    function test_the_viewer_row_of_a_finished_game_has_seven_buttons() {
        const screen = makeScreen(archived(6, H.analysis({})));
        compare(labels(button(screen, "stepButtons")), ["Start", "Previous", "Next", "End", "Flip board", "Analyse"]);
    }

    function test_the_buttons_send_analyse_stop_and_the_list() {
        for (const [a, cmd] of [[H.analysis({}), "analyse"], [H.analysis({
                        "state": "running",
                        "canStart": false
                    }), "analysisStop"], [H.analysis({
                        "state": "done",
                        "canStart": false
                    }), "marksList"]]) {
            const screen = makeScreen(archived(3, a));
            mouseClick(button(screen, "step-analysis"));
            compare(screen.backend.commands, [{
                        "cmd": cmd
                    }]);
        }
    }

    function test_a_game_with_no_move_has_the_button_drawn_inactive_not_hidden() {
        const screen = makeScreen(archived(0, H.analysis({
                "canStart": false
            }), {
                "moves": [],
                "view": {
                    "kind": "archive",
                    "ply": 0,
                    "plies": 0,
                    "mode": "viewer"
                }
            }));
        const b = button(screen, "step-analysis");
        verify(b.visible);
        verify(!b.active);
        compare(b.label, "Analyse");
        mouseClick(b);
        compare(screen.backend.commands, []);
        // Where the analysis cannot start (the backend says so) the button is inactive too.
        const blocked = button(makeScreen(archived(3, H.analysis({
                "canStart": false
            }))), "step-analysis");
        verify(blocked.visible && !blocked.active);
    }

    function test_without_an_analysis_block_the_button_is_inactive() {
        const b = button(makeScreen(archived(3, null)), "step-analysis");
        verify(b.visible && !b.active);
        compare(b.label, "Analyse");
    }

    function test_a_complete_result_with_open_puzzles_still_opens_the_marks() {
        const screen = makeScreen(archived(3, H.analysis({
                "state": "stopped",
                "done": 7,
                "total": 7,
                "marks": 2
            })));
        const row = button(screen, "stepButtons");
        compare(labels(row), ["Start", "Previous", "Next", "End", "Flip board", "Mistakes", "Analyse"]);
        let right = row.x;
        for (const b of row.children) {
            if (!b.visible)
                continue;
            compare(row.x + b.x, right, b.objectName);
            right += b.width + row.spacing;
            verify(b.width >= 120, b.objectName);
            verify(!b.children.find(c => c.hasOwnProperty("truncated")).truncated, b.objectName + " is cut off");
        }
        verify(right <= 1404);
        mouseClick(button(screen, "step-mistakes"));
        compare(screen.backend.commands, [{
                    "cmd": "marksList"
                }]);
    }

    function test_the_look_at_the_running_game_has_no_analysis_button() {
        const screen = makeScreen(H.state({
                "screen": "offline",
                "moves": sans,
                "view": {
                    "kind": "live",
                    "ply": 3,
                    "plies": 6,
                    "mode": "viewer"
                },
                "legalMoves": []
            }));
        verify(!button(screen, "step-analysis").visible);
        verify(!button(screen, "step-mistakes").visible);
        compare(button(screen, "step-start").width, 262);
    }

    // ---- progress ----

    function test_progress_marks_only_the_notice_line_for_redraw() {
        const running = H.analysis({
            "state": "running",
            "done": 3,
            "canStart": false,
            "markedPlies": []
        });
        const screen = makeScreen(archived(3, running, {
                "notice": "Analysing… 3 of 7 · about 40 s left"
            }));
        screen.backend.state = archived(3, Object.assign({}, running, {
                "done": 4,
                "secondsLeft": 30
            }), {
                "notice": "Analysing… 4 of 7 · about 30 s left"
            });
        compare(screen.dirty.squares, []);
        compare(screen.dirty.notice, true);
        compare(screen.dirty.status, false);
        compare(screen.dirty.moveList, false);
        compare(screen.dirty.moveRows, []);
        compare(screen.dirty.buttons, false);
        compare(screen.dirty.bar, false);
        compare(screen.dirty.bars, {
                "top": false,
                "bottom": false
            });
    }

    function test_the_end_of_a_run_redraws_the_button_and_the_move_list_not_the_board() {
        const running = H.analysis({
            "state": "running",
            "done": 6,
            "canStart": false
        });
        const screen = makeScreen(archived(3, running));
        screen.backend.state = archived(3, H.analysis({
                "state": "done",
                "done": 7,
                "marks": 1,
                "canStart": false,
                "markedPlies": [2]
            }), {
                "moves": ["e4", "e5", "Nf3??", "Nc6", "Bb5", "a6"],
                "notice": "1 blunder"
            });
        compare(screen.dirty.squares, []);
        compare(screen.dirty.buttons, true);
        compare(screen.dirty.moveList, true);
    }

    // ---- marks in the move list ----

    function test_a_marked_move_is_bold_in_the_move_list_and_its_neighbour_is_not() {
        const screen = makeScreen(archived(3, H.analysis({
                "state": "done",
                "marks": 1,
                "canStart": false,
                "markedPlies": [2]
            }), {
                "moves": ["e4", "e5", "Nf3??", "Nc6", "Bb5", "a6"]
            }));
        const row = button(screen, "move-2");
        compare(row.text, "2. <b>Nf3??</b> Nc6");
        compare(button(screen, "move-1").text, "1. e4 e5");
        compare(button(screen, "move-3").text, "3. Bb5 a6");
        compare(button(screen, "moveList").marked, [2]);
    }

    function test_the_outline_of_a_move_follows_a_bold_neighbour() {
        const marked = makeScreen(archived(4, H.analysis({
                "state": "done",
                "marks": 1,
                "canStart": false,
                "markedPlies": [2]
            }), {
                "moves": ["e4", "e5", "Nf3??", "Nc6", "Bb5", "a6"]
            }));
        const plain = makeScreen(archived(4, H.analysis({}), {
                "moves": ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"]
            }));
        // The black half Nc6 is outlined further right when the white move before it is bold.
        verify(button(marked, "move-outline-2").x > button(plain, "move-outline-2").x);
    }

    function test_symbols_stay_out_of_the_running_game() {
        const screen = makeScreen(H.state({
                "screen": "offline",
                "moves": sans
            }));
        compare(button(screen, "moveList").marked, []);
        compare(button(screen, "move-2").text, "2. Nf3 Nc6");
    }

    // ---- the Mistakes row ----

    function test_the_mistakes_row_has_seven_buttons_and_the_commands() {
        const screen = makeScreen(atMark({}));
        verify(!button(screen, "stepButtons").visible);
        const row = button(screen, "marksButtons");
        verify(row.visible);
        compare(row.spacing, 12);
        for (const b of row.children)
            compare(b.width, (row.width - 60) / 6, b.objectName);
        compare(labels(row), ["List", "Previous", "Next", "Previous", "Next", "Flip board"]);
        const wanted = [["marks-list", {
                    "cmd": "marksList"
                }], ["marks-next", {
                    "cmd": "marksStep",
                    "to": "next"
                }], ["marks-previous-move", {
                    "cmd": "look",
                    "to": "back"
                }], ["marks-next-move", {
                    "cmd": "look",
                    "to": "forward"
                }], ["marks-flip", {
                    "cmd": "flip"
                }]];
        for (const [name, cmd] of wanted)
            mouseClick(button(screen, name));
        compare(screen.backend.commands, wanted.map(w => w[1]));
    }

    function test_previous_and_next_are_inactive_at_the_ends() {
        let screen = makeScreen(atMark({
                "markIndex": 0
            }));
        verify(!button(screen, "marks-previous").active);
        verify(button(screen, "marks-next").active);
        screen = makeScreen(atMark({
                "markIndex": 1
            }));
        verify(button(screen, "marks-previous").active);
        verify(!button(screen, "marks-next").active);
        mouseClick(button(screen, "marks-previous"));
        compare(screen.backend.commands, [{
                    "cmd": "marksStep",
                    "to": "previous"
                }]);
        // A single mark has no neighbour; and away from it they still go from the last mark.
        screen = makeScreen(atMark({
                "marks": 1
            }, {
                "marks": [H.mark()]
            }));
        verify(!button(screen, "marks-previous").active && !button(screen, "marks-next").active);
        screen = makeScreen(atMark({
                "markIndex": 1
            }, {
                "mark": null
            }));
        verify(button(screen, "marks-previous").active);
    }

    function test_back_and_forward_follow_the_ply() {
        let screen = makeScreen(atMark({}, {
                "view": {
                    "kind": "archive",
                    "ply": 0,
                    "plies": 6,
                    "mode": "mistakes"
                },
                "mark": null
            }));
        verify(!button(screen, "marks-previous-move").active);
        verify(button(screen, "marks-next-move").active);
        screen = makeScreen(atMark({}, {
                "view": {
                    "kind": "archive",
                    "ply": 6,
                    "plies": 6,
                    "mode": "mistakes"
                },
                "mark": null
            }));
        verify(button(screen, "marks-previous-move").active);
        verify(!button(screen, "marks-next-move").active);
    }

    // ---- layout at 1404×1872 ----

    function test_the_screen_is_a_1404_by_1872_layout_in_mistakes_mode() {
        const screen = makeScreen(atMark({}));
        const board = button(screen, "board");
        const row = button(screen, "marksButtons");
        const bar = button(screen, "evalBar");
        const list = button(screen, "moveList");
        compare(board.width, 1280);
        compare(board.height, 1280);
        compare(bar.y, 1620);
        compare(bar.height, 36);
        compare(bar.width, 1404);
        compare(list.y, bar.y + bar.height);
        compare(list.height, 64);
        compare(list.y + list.height, 1720);
        compare(row.y, 1720);
        compare(row.height, 152);
        compare(row.y + row.height, 1872);
        let right = row.x;
        for (const b of row.children) {
            verify(b.width >= 120 && b.height >= 100, b.objectName);
            compare(row.x + b.x, right, b.objectName + " touches the one before, no overlap");
            right += b.width + row.spacing;
            const text = b.children.find(c => c.hasOwnProperty("truncated"));
            verify(!text.truncated, b.objectName + " is cut off");
        }
        verify(right <= 1404);
    }

    function test_the_viewer_row_is_six_buttons_that_fill_the_row_without_overlap() {
        for (const a of [H.analysis({}), H.analysis({
                    "state": "running",
                    "canStart": false
                }), H.analysis({
                    "state": "done",
                    "canStart": false
                })]) {
            const screen = makeScreen(archived(3, a));
            const row = button(screen, "stepButtons");
            const board = button(screen, "board");
            compare(row.y, 1720);
            const list = button(screen, "moveList");
            compare(list.y, 1620);
            compare(list.height, 100, "no bar outside Mistakes mode");
            verify(!button(screen, "evalBar").visible);
            let right = row.x;
            let n = 0;
            for (const b of row.children) {
                if (!b.visible)
                    continue;
                verify(b.width >= 159 && b.width <= 261, b.objectName);
                compare(b.height, 152, b.objectName);
                compare(row.x + b.x, right, b.objectName);
                right += b.width + row.spacing;
                const text = b.children.find(c => c.hasOwnProperty("truncated"));
                verify(!text.truncated, b.objectName + " is cut off");
                n++;
            }
            compare(n, 6);
            verify(right <= 1404);
        }
    }

    // ---- 7.3 the arrows ----

    function test_arrows_run_from_square_centre_to_square_centre() {
        const screen = makeScreen(atMark({}));
        const layer = button(screen, "arrows");
        compare(layer.played, "g1f3");
        compare(layer.better, "b1c3");
        const played = button(screen, "arrow-played");
        const better = button(screen, "arrow-better");
        verify(played.visible && better.visible);
        // g1 and f3 on a board 1296 wide, white at the bottom: squares of 162 px.
        const g1 = Board.squareCentre("g1", "white", 1280);
        const f3 = Board.squareCentre("f3", "white", 1280);
        compare(played.x, g1.x);
        compare(played.y, g1.y);
        fuzzyCompare(played.width, Math.hypot(f3.x - g1.x, f3.y - g1.y), 0.001);
        fuzzyCompare(played.rotation, Math.atan2(f3.y - g1.y, f3.x - g1.x) * 180 / Math.PI, 0.001);
        const b1 = Board.squareCentre("b1", "white", 1280);
        compare(better.x, b1.x);
        compare(better.y, b1.y);
        // The hollow arrow is thin and has no fill, the other is thick and solid.
        const hollow = H.find(played, "shaft");
        const solid = H.find(better, "shaft");
        compare(hollow.color.a, 0);
        compare(solid.color.a, 1);
        verify(solid.height > hollow.height);
        const board = button(screen, "board");
        compare(layer.x, board.x);
        compare(layer.y, board.y);
        compare(layer.width, 1280);
    }

    function test_a_board_at_the_bottom_for_black_mirrors_the_arrows() {
        const screen = makeScreen(atMark({}, {
                "orientation": "black"
            }));
        const played = button(screen, "arrow-played");
        const g1 = Board.squareCentre("g1", "black", 1280);
        compare(played.x, g1.x);
        compare(played.y, g1.y);
        // The squares are 160 px wide, so the mirror is exact to a pixel.
        fuzzyCompare(g1.x, 1280 - Board.squareCentre("g1", "white", 1280).x, 1);
        fuzzyCompare(g1.y, 1280 - Board.squareCentre("g1", "white", 1280).y, 1);
        compare(button(screen, "arrows").orientation, "black");
    }

    function test_flipping_the_board_moves_the_arrows_with_it() {
        const screen = makeScreen(atMark({}));
        const before = button(screen, "arrow-better").x;
        screen.backend.state = atMark({}, {
                "orientation": "black"
            });
        verify(button(screen, "arrow-better").x !== before);
        compare(button(screen, "arrow-better").x, Board.squareCentre("b1", "black", 1280).x);
    }

    function test_stepping_away_from_the_marked_ply_hides_the_arrows_and_stepping_back_shows_them() {
        const screen = makeScreen(atMark({}));
        verify(button(screen, "arrow-played").visible);
        screen.backend.state = atMark({}, {
                "view": {
                    "kind": "archive",
                    "ply": 3,
                    "plies": 6,
                    "mode": "mistakes"
                },
                "fen": fenAfter,
                "mark": null,
                "status": "Move 3 of 6",
                "notice": ""
            });
        verify(!button(screen, "arrow-played").visible);
        verify(!button(screen, "arrow-better").visible);
        screen.backend.state = atMark({});
        verify(button(screen, "arrow-played").visible);
        verify(button(screen, "arrow-better").visible);
    }

    function test_a_plain_viewer_draws_no_arrows() {
        const screen = makeScreen(archived(2, H.analysis({
                "state": "done",
                "canStart": false
            })));
        verify(!button(screen, "arrow-played").visible);
        verify(!button(screen, "arrow-better").visible);
    }

    function test_the_arrows_take_no_touch() {
        const screen = makeScreen(atMark({}));
        mouseClick(button(screen, "arrows"), 1141, 1316);
        compare(screen.backend.commands, []);
    }

    function test_the_geometry_of_an_arrow_for_every_pair_of_squares() {
        const names = Board.allSquares();
        for (const orientation of ["white", "black"]) {
            for (const from of names) {
                for (const to of names) {
                    const a = Board.arrow(from + to, orientation, 1404);
                    if (from === to) {
                        compare(a, null);
                        continue;
                    }
                    const f = Board.squareCentre(from, orientation, 1404);
                    const t = Board.squareCentre(to, orientation, 1404);
                    verify(a.length > 150 && a.length < 2000);
                    const rad = a.angle * Math.PI / 180;
                    if (Math.abs(a.x1 + a.length * Math.cos(rad) - t.x) > 0.001 || Math.abs(a.y1 + a.length * Math.sin(rad) - t.y) > 0.001)
                        fail(from + to + " " + orientation + " does not end at the centre of its target");
                    compare(a.x1, f.x);
                    compare(a.y1, f.y);
                }
            }
        }
    }

    function test_the_corners_and_the_knight_moves_have_the_expected_geometry() {
        // a1 to h8 on the white board: from the bottom left to the top right.
        const a = Board.arrow("a1h8", "white", 1404);
        compare(a.x1, 88);
        compare(a.y1, 1316.5);
        compare(a.x2, 1316.5);
        compare(a.y2, 88);
        fuzzyCompare(a.angle, -45, 0.01);
        // The same move with Black at the bottom runs from the top right to the bottom left.
        const b = Board.arrow("a1h8", "black", 1404);
        compare(b.x1, 1316.5);
        compare(b.y1, 88);
        fuzzyCompare(b.angle, 135, 0.01);
        // Along a file and along a rank.
        fuzzyCompare(Board.arrow("e1e8", "white", 1404).angle, -90, 0.001);
        fuzzyCompare(Board.arrow("a4h4", "white", 1404).angle, 0, 0.001);
        // A knight move: one square across and two along.
        const n = Board.arrow("g1f3", "white", 1404);
        fuzzyCompare(n.length, Math.sqrt(175 * 175 + 2 * 175 * 2 * 175), 4);
        // A promotion letter does not change the arrow; a bad move gives none.
        compare(Board.arrow("e7e8q", "white", 1404).x2, Board.arrow("e7e8", "white", 1404).x2);
        for (const bad of ["", "e2", "e2e9", "i2e4", "e2e2", 7, null, undefined, "e2e4xx"])
            compare(Board.arrow(bad, "white", 1404), null, String(bad));
    }

    function test_the_squares_of_an_arrow_are_the_rectangle_of_its_two_squares() {
        compare(Board.arrowSquares("g1f3"), ["f1", "f2", "f3", "g1", "g2", "g3"]);
        compare(Board.arrowSquares("a1a2"), ["a1", "a2"]);
        compare(Board.arrowSquares(""), []);
        compare(Board.arrowSquares("g1f3 b1c3").length, 12);
    }

    // ---- dirty sets with arrows and the bar ----

    function test_opening_a_mark_marks_the_squares_of_the_arrows_the_bar_the_status_and_the_notice() {
        const plain = H.analysis({
            "state": "done",
            "canStart": false,
            "marks": 2,
            "markedPlies": [2, 4]
        });
        // The position before the move is the one shown at ply 2 anyway.
        const screen = makeScreen(archived(2, plain, {
                "fen": fenBefore
            }));
        screen.backend.state = atMark({});
        compare(screen.dirty.squares, ["b1", "b2", "b3", "c1", "c2", "c3", "f1", "f2", "f3", "g1", "g2", "g3"]);
        compare(screen.dirty.bar, true);
        compare(screen.dirty.status, true);
        compare(screen.dirty.notice, true);
        compare(screen.dirty.buttons, true);
        compare(screen.dirty.moveList, false);
    }

    function test_going_to_the_next_mark_marks_the_squares_that_differ_and_the_old_and_new_arrows() {
        const first = atMark({});
        const screen = makeScreen(first);
        const fenAtFourth = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3";
        screen.backend.state = atMark({
            "markIndex": 1,
            "evaluation": {
                "text": "−0.2",
                "percent": 49
            }
        }, {
            "view": {
                "kind": "archive",
                "ply": 4,
                "plies": 6,
                "mode": "mistakes"
            },
            "fen": fenAtFourth,
            "status": "3. Bb5?! — Inaccuracy",
            "notice": "Better: Bc4 (+0.3). After your move: −0.2.",
            "mark": H.mark({
                "ply": 4,
                "number": 3,
                "san": "Bb5",
                "bestUci": "f1c4",
                "playedUci": "f1b5",
                "fen": fenAtFourth
            })
        });
        const squares = screen.dirty.squares;
        for (const s of ["f3", "c6", "b1", "g1", "c3", "b5", "c4", "f1"])
            verify(squares.indexOf(s) >= 0, s);
        compare(squares.indexOf("h8"), -1, "a square no arrow and no piece touches");
        compare(squares.indexOf("a7"), -1);
        compare(screen.dirty.bar, true);
        compare(screen.dirty.status, true);
        compare(screen.dirty.notice, true);
        compare(screen.dirty.moveList, false);
    }

    function test_stepping_away_from_a_mark_marks_the_arrows_squares_and_no_others() {
        const screen = makeScreen(atMark({}));
        screen.backend.state = atMark({}, {
            "view": {
                "kind": "archive",
                "ply": 3,
                "plies": 6,
                "mode": "mistakes"
            },
            "fen": fenBefore,
            "mark": null,
            "status": "Move 3 of 6",
            "notice": ""
        });
        compare(screen.dirty.squares, ["b1", "b2", "b3", "c1", "c2", "c3", "f1", "f2", "f3", "g1", "g2", "g3"]);
        compare(screen.dirty.moveRows, [0, 1], "the highlight of the move list moved");
    }

    function test_the_first_draw_marks_everything_and_a_same_state_marks_nothing() {
        const screen = makeScreen(atMark({}));
        compare(screen.dirty.squares.length, 64);
        screen.backend.state = atMark({});
        compare(screen.dirty.squares, []);
        compare(screen.dirty.bar, false);
        compare(screen.dirty.status, false);
        compare(screen.dirty.notice, false);
    }

    // ---- 7.3 the evaluation bar ----

    function test_the_bar_fills_from_the_left_by_the_win_percentage() {
        const screen = makeScreen(atMark({
                "evaluation": {
                    "text": "+0.4",
                    "percent": 54.5
                }
            }));
        const bar = button(screen, "evalBar");
        verify(bar.visible);
        compare(button(screen, "evalFill").width, Math.round(1398 * 0.545));
        compare(button(screen, "evalFill").x, 3);
        const number = button(screen, "evalNumber");
        compare(number.children[0].text, "+0.4");
        verify(bar.inside, "the number is inside the fill, in a white box");
        compare(number.color.toString(), "#ffffff");
        verify(number.x + number.width <= 3 + bar.fill + 1, "the number box stays in the fill");
    }

    function test_the_number_goes_after_the_fill_when_the_fill_is_short() {
        const screen = makeScreen(atMark({
                "evaluation": {
                    "text": "−5.2",
                    "percent": 2
                }
            }));
        const bar = button(screen, "evalBar");
        verify(!bar.inside);
        verify(button(screen, "evalNumber").x >= 3 + bar.fill);
        verify(button(screen, "evalNumber").x + button(screen, "evalNumber").width <= 1404);
    }

    function test_a_mate_score_fills_the_bar() {
        const screen = makeScreen(atMark({
                "evaluation": {
                    "text": "Mate in 3",
                    "percent": 100
                }
            }));
        fuzzyCompare(button(screen, "evalFill").width, 1398, 0.01);
        compare(button(screen, "evalNumber").children[0].text, "Mate in 3");
        const mated = makeScreen(atMark({
                "evaluation": {
                    "text": "Mated in 3",
                    "percent": 0
                }
            }));
        compare(button(mated, "evalFill").width, 0);
        verify(button(mated, "evalNumber").x + button(mated, "evalNumber").width <= 1404);
    }

    function test_the_number_is_the_users_whichever_colour_they_played() {
        // The backend sends the text from the user's side; the screen shows it as it is.
        const screen = makeScreen(atMark({
                "evaluation": {
                    "text": "+0.4",
                    "percent": 54.5
                }
            }, {
                "orientation": "black"
            }));
        compare(button(screen, "evalNumber").children[0].text, "+0.4");
        compare(button(screen, "evalFill").width, Math.round(1398 * 0.545));
    }

    function test_no_bar_without_an_evaluation_or_outside_the_mode() {
        const none = makeScreen(atMark({
                "evaluation": null
            }));
        verify(!button(none, "evalBar").visible);
        compare(button(none, "moveList").height, 100);
        const viewer = makeScreen(archived(2, H.analysis({
                "state": "done",
                "evaluation": {
                    "text": "+0.4",
                    "percent": 54.5
                }
            })));
        verify(!button(viewer, "evalBar").visible);
    }

    function test_the_bar_is_not_drawn_in_the_running_game() {
        const screen = makeScreen(H.state({
                "screen": "offline",
                "moves": sans
            }));
        verify(!button(screen, "evalBar").visible);
        verify(!button(screen, "arrow-played").visible);
    }

    function test_the_current_move_stays_visible_when_the_bar_appears() {
        const moves = [];
        for (let i = 0; i < 80; i++)
            moves.push("Nf3");
        const at = (ply, mode) => ({
                "moves": moves,
                "view": {
                    "kind": "archive",
                    "ply": ply,
                    "plies": 80,
                    "mode": mode
                }
            });
        const screen = makeScreen(archived(0, H.analysis({
                "state": "done"
            }), at(0, "viewer")));
        screen.backend.state = atMark({}, at(42, "mistakes"));
        const list = button(screen, "moveList");
        const top = Math.floor(Math.floor((42 - 1) / 2) / 4) * list.rowHeight;
        tryVerify(() => top >= list.contentY && top + list.rowHeight <= list.contentY + list.height);
    }

    // The notice line reads what the backend wrote, at the marked move.
    function test_the_status_and_notice_at_a_mark_are_the_backends_texts() {
        const screen = makeScreen(atMark({}));
        compare(button(screen, "statusLine").text, "2. Nf3?? — Blunder");
        compare(button(screen, "noticeLine").text, "Better: Nc3 (+0.4). After your move: −5.2.");
    }
}
