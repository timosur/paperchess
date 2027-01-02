pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// local-puzzles section 7: the `Puzzles` screen, the puzzle screen, the menu button and the
// routing. They show what the state says and send commands; the rules are the backend's.
TestCase {
    id: testCase

    name: "Puzzles"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: choicesComponent

        PuzzlesScreenWithHeader {}
    }

    Component {
        id: puzzleComponent

        PuzzleScreenWithHeader {}
    }

    Component {
        id: practiceComponent

        PracticeScreen {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function make(component, state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(component, testCase, {
                "backend": fake
            });
    }

    function last(screen) {
        const c = screen.backend.commands;
        return c.length ? c[c.length - 1] : null;
    }

    function tap(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null, name);
        verify(item.visible, name + " is not visible");
        mouseClick(item);
    }

    function rect(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null, name);
        const tl = item.mapToItem(screen, 0, 0);
        return {
            "x": tl.x,
            "y": tl.y,
            "width": item.width,
            "height": item.height,
            "item": item
        };
    }

    function overlap(a, b) {
        return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
    }

    // No two of these overlap, and all lie inside 1404×1872.
    function checkLayout(screen, names) {
        const rects = names.map(n => rect(screen, n));
        for (let i = 0; i < rects.length; i++) {
            verify(rects[i].x >= 0 && rects[i].y >= 0 && rects[i].x + rects[i].width <= 1404 && rects[i].y + rects[i].height <= 1872, names[i] + " is outside the screen");
            for (let j = i + 1; j < rects.length; j++)
                verify(!overlap(rects[i], rects[j]), names[i] + " overlaps " + names[j]);
        }
        return rects;
    }

    readonly property var choiceNames: {
        const n = ["headerTitle", "puzzlesHeadingSource", "source-bundled", "source-mine", "puzzlesHeadingDifficulty", "puzzlesHeadingTheme", "puzzlesCount", "puzzles-start", "puzzlesNotice", "backButton"];
        for (const d of ["easy", "medium", "hard", "expert"])
            n.push("difficulty-" + d, "band-" + d);
        for (const t of ["any", "mateIn1", "mateIn2", "fork", "pin", "backRankMate", "discoveredAttack", "endgame", "hangingPiece"])
            n.push("theme-" + t);
        return n;
    }

    // ---- the Puzzles screen ----

    // Spec scenario "Layout of `Puzzles`" (a match, none, the bundled file unavailable)
    function test_the_puzzles_screen_fits_with_a_match_with_none_and_without_the_file_data() {
        return [
            {
                "tag": "match",
                "puzzles": {}
            },
            {
                "tag": "none",
                "puzzles": {
                    "matching": 0,
                    "canStart": false,
                    "countLine": "0 puzzles · 41 solved · 7 failed",
                    "notice": "No puzzles match. Choose another difficulty or theme."
                }
            },
            {
                "tag": "unavailable",
                "puzzles": {
                    "matching": 0,
                    "canStart": false,
                    "bundledAvailable": false,
                    "countLine": "0 puzzles · 0 solved · 0 failed",
                    "notice": "The puzzle file could not be read."
                }
            }
        ];
    }

    function test_the_puzzles_screen_fits_with_a_match_with_none_and_without_the_file(data) {
        const s = make(choicesComponent, H.puzzlesState({}, data.puzzles));
        verify(s.visible);
        const rects = checkLayout(s, choiceNames);
        // Every button is at least 120 wide and 100 tall, and the text parts are not cut off.
        for (let i = 0; i < choiceNames.length; i++) {
            const n = choiceNames[i];
            if (n.startsWith("source-") || n.startsWith("difficulty-") || n.startsWith("theme-") || n === "puzzles-start" || n === "backButton") {
                verify(rects[i].width >= 120 && rects[i].height >= 100, n + " is too small");
            }
        }
        const notice = H.find(s, "puzzlesNotice");
        verify(notice.truncated === false, "the notice is cut off");
        verify(H.find(s, "puzzlesCount").truncated === false, "the count line is cut off");
        return;
    }

    // The positions do not depend on the state: nothing moves between the three.
    function test_nothing_moves_between_match_none_and_unavailable() {
        const a = make(choicesComponent, H.puzzlesState({}, {}));
        const b = make(choicesComponent, H.puzzlesState({}, {
                "matching": 0,
                "canStart": false,
                "bundledAvailable": false,
                "notice": "The puzzle file could not be read."
            }));
        for (const n of choiceNames) {
            const ra = rect(a, n);
            const rb = rect(b, n);
            compare([ra.x, ra.y, ra.width, ra.height], [rb.x, rb.y, rb.width, rb.height], n);
        }
    }

    function test_one_of_each_group_is_chosen_white_on_black() {
        const s = make(choicesComponent, H.puzzlesState({}, {
                "difficulty": "hard",
                "theme": "fork"
            }));
        for (const [name, on] of [["source-bundled", true], ["source-mine", false], ["difficulty-easy", false], ["difficulty-hard", true], ["theme-fork", true], ["theme-any", false], ["theme-pin", false]]) {
            const b = H.find(s, name);
            compare(b.chosen, on, name);
            compare(String(b.color), on ? "#000000" : "#ffffff", name);
        }
        compare(H.find(s, "puzzlesCount").text, "312 puzzles · 41 solved · 7 failed");
    }

    // Spec scenario "Choosing a band and theme"
    function test_a_tap_on_an_option_sends_that_choice() {
        const s = make(choicesComponent, H.puzzlesState({}, {}));
        tap(s, "difficulty-hard");
        compare(last(s), {
                "cmd": "puzzleChoose",
                "difficulty": "hard"
            });
        tap(s, "theme-backRankMate");
        compare(last(s), {
                "cmd": "puzzleChoose",
                "theme": "backRankMate"
            });
        tap(s, "source-mine");
        compare(last(s), {
                "cmd": "puzzleChoose",
                "source": "mine"
            });
        tap(s, "puzzles-start");
        compare(last(s), {
                "cmd": "puzzleStart"
            });
        tap(s, "backButton");
        compare(last(s), {
                "cmd": "back"
            });
    }

    // Spec scenario "My mistakes ignores difficulty and theme"
    function test_my_mistakes_greys_difficulty_and_theme() {
        const s = make(choicesComponent, H.puzzlesState({}, {
                "source": "mine",
                "countLine": "0 puzzles · 0 solved · 0 failed",
                "matching": 0,
                "canStart": false,
                "notice": "No puzzles from your games yet. Analyse a game under Recent games."
            }));
        verify(H.find(s, "notUsedDifficulty").visible);
        verify(H.find(s, "notUsedTheme").visible);
        compare(H.find(s, "notUsedTheme").text, "Not used for My mistakes");
        for (const n of ["difficulty-easy", "difficulty-expert", "theme-any", "theme-pin"]) {
            const b = H.find(s, n);
            compare(b.active, false, n);
            compare(b.chosen, false, n);
            mouseClick(b);
        }
        compare(s.backend.commands.length, 0, "a grey option sends nothing");
        const ok = make(choicesComponent, H.puzzlesState({}, {}));
        verify(!H.find(ok, "notUsedTheme").visible);
    }

    // Spec scenario "Nothing matches"
    function test_nothing_matching_shows_the_notice_and_start_is_inactive() {
        const s = make(choicesComponent, H.puzzlesState({}, {
                "matching": 0,
                "canStart": false,
                "countLine": "0 puzzles · 41 solved · 7 failed",
                "notice": "No puzzles match. Choose another difficulty or theme."
            }));
        compare(H.find(s, "puzzlesCount").text, "0 puzzles · 41 solved · 7 failed");
        compare(H.find(s, "puzzlesNotice").text, "No puzzles match. Choose another difficulty or theme.");
        compare(H.find(s, "puzzles-start").active, false);
        mouseClick(H.find(s, "puzzles-start"));
        compare(s.backend.commands.length, 0);
    }

    // Spec scenario "A hostile file": the screen says so and `Start` is inactive for it
    function test_an_unreadable_puzzle_file_shows_its_text_and_blocks_the_source() {
        const s = make(choicesComponent, H.puzzlesState({}, {
                "matching": 0,
                "canStart": false,
                "bundledAvailable": false,
                "notice": "The puzzle file could not be read."
            }));
        compare(H.find(s, "puzzlesNotice").text, "The puzzle file could not be read.");
        compare(H.find(s, "source-bundled").active, false);
        compare(H.find(s, "source-mine").active, true);
        compare(H.find(s, "puzzles-start").active, false);
    }

    // Spec scenario "Choices change only what they should"
    function test_a_tap_on_a_difficulty_redraws_only_the_difficulty_and_the_count() {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = H.puzzlesState({}, {});
        const s = createTemporaryObject(choicesComponent, testCase, {
                "backend": fake
            });
        compare(s.dirty.source && s.dirty.difficulty && s.dirty.theme && s.dirty.count, true, "the first draw is everything");
        fake.state = H.puzzlesState({}, {
                "difficulty": "hard",
                "matching": 90,
                "countLine": "90 puzzles · 41 solved · 7 failed"
            });
        compare(s.dirty, {
                "source": false,
                "difficulty": true,
                "theme": false,
                "count": true,
                "start": false,
                "notice": false
            });
        // The same state again marks nothing.
        fake.state = H.puzzlesState({}, {
                "difficulty": "hard",
                "matching": 90,
                "countLine": "90 puzzles · 41 solved · 7 failed"
            });
        compare(s.dirty, {
                "source": false,
                "difficulty": false,
                "theme": false,
                "count": false,
                "start": false,
                "notice": false
            });
    }

    function test_the_choices_do_nothing_before_the_first_state() {
        const s = make(choicesComponent, null);
        verify(!s.visible);
        tap2(s);
    }

    function tap2(s) {
        mouseClick(H.find(s, "puzzles-start"));
        compare(s.backend.commands.length, 0);
    }

    // ---- the puzzle screen ----

    // Spec scenario "A puzzle starts"
    function test_a_puzzle_shows_its_status_rating_and_no_theme() {
        const s = make(puzzleComponent, H.puzzleState({}, {}));
        verify(s.visible);
        compare(H.find(s, "statusLine").text, "White played Nf3. Find the best move for Black.");
        compare(H.find(s, "puzzleInfo").text, "Puzzle rating 600");
        compare(H.find(s, "puzzleCounts").text, "Solved 41 · Failed 7");
        compare(H.find(s, "puzzleBoard").orientation, "black");
        compare(H.find(s, "puzzleBoard").width, 1384);
        verify(H.find(s, "square-f3").children.length > 0);
        verify(String(H.find(s, "puzzleInfo").text).indexOf("Fork") < 0);
    }

    // Spec scenario "Layout of a puzzle": the longest status and the longest theme line
    function test_the_puzzle_screen_fits_with_a_long_status_and_the_longest_themes() {
        const themes = "Mate in 1 · Mate in 2 · Fork · Pin · Back rank · Discovered attack · Endgame · Hanging piece";
        const s = make(puzzleComponent, H.puzzleState({
                "status": "Black played Qxh5. Find the best move for White. Your progress could not be saved."
            }, {
                "solved": true,
                "themes": ["Mate in 1", "Mate in 2", "Fork", "Pin", "Back rank", "Discovered attack", "Endgame", "Hanging piece"],
                "info": themes
            }));
        const names = ["statusLine", "puzzleBoard", "puzzle-hint", "puzzle-retry", "puzzle-next", "puzzle-flip", "puzzleInfo", "puzzleCounts", "backButton"];
        const rects = checkLayout(s, names);
        verify(rects[1].width === 1384 && rects[1].height === 1384);
        for (const i of [2, 3, 4, 5]) {
            verify(rects[i].width >= 120 && rects[i].height >= 100);
            compare(rects[i].y, 1532, names[i]);
            compare(rects[i].width, 351, names[i]);
        }
        verify(rects[8].width >= 120 && rects[8].height >= 100);
        compare(H.find(s, "puzzleInfo").truncated, false, "the themes are cut off");
        compare(H.find(s, "statusLine").truncated, false, "the status is cut off");
    }

    // Spec scenario "Solving by touch" and "Castling and promotion": taps become `move`
    function test_taps_send_moves_and_a_promotion_asks_for_the_piece() {
        const s = make(puzzleComponent, H.puzzleState({
                "orientation": "white",
                "userColour": "white",
                "fen": "8/P6k/8/8/8/8/8/4K3 w - - 0 1",
                "legalMoves": ["a7a8q", "a7a8r", "a7a8b", "a7a8n", "e1e2"]
            }, {}));
        const board = H.find(s, "puzzleBoard");
        mouseClick(H.find(s, "square-e1"));
        mouseClick(H.find(s, "square-e2"));
        compare(last(s), {
                "cmd": "move",
                "from": "e1",
                "to": "e2"
            });
        mouseClick(H.find(s, "square-a7"));
        mouseClick(H.find(s, "square-a8"));
        const picker = H.find(s, "puzzlePromotionPicker");
        verify(picker.visible);
        picker.chosen("n");
        compare(last(s), {
                "cmd": "move",
                "from": "a7",
                "to": "a8",
                "promotion": "n"
            });
        verify(!picker.visible);
        verify(board.selected === "");
    }

    // Spec scenario "Try again and next"
    function test_the_buttons_send_their_commands() {
        const s = make(puzzleComponent, H.puzzleState({}, {}));
        const pairs = [["puzzle-hint", {
                        "cmd": "puzzleHint"
                    }], ["puzzle-retry", {
                        "cmd": "puzzleRetry"
                    }], ["puzzle-next", {
                        "cmd": "puzzleNext"
                    }], ["puzzle-flip", {
                        "cmd": "flip"
                    }], ["backButton", {
                        "cmd": "back"
                    }]];
        for (const pair of pairs) {
            const name = pair[0];
            const command = pair[1];
            tap(s, name);
            compare(last(s), command, name);
        }
    }

    // After the end: Hint inactive, the themes shown, Next puzzle is the main button, no moves.
    function test_a_solved_puzzle_shows_the_themes_and_has_no_hint() {
        const s = make(puzzleComponent, H.puzzleState({
                "status": "Solved!",
                "legalMoves": []
            }, {
                "solved": true,
                "themes": ["Fork"],
                "info": "Fork"
            }));
        compare(H.find(s, "puzzleInfo").text, "Fork");
        compare(H.find(s, "puzzle-hint").active, false);
        compare(H.find(s, "puzzle-next").chosen, true);
        const before = s.backend.commands.length;
        mouseClick(H.find(s, "puzzle-hint"));
        mouseClick(H.find(s, "square-e5"));
        compare(s.backend.commands.length, before);
    }

    // Spec scenario "First and second step": the marked squares
    function test_a_hint_marks_the_from_square_and_then_the_move() {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = H.puzzleState({}, {});
        const s = createTemporaryObject(puzzleComponent, testCase, {
                "backend": fake
            });
        const marked = () => {
            const out = [];
            for (const sq of ["b8", "c6", "g8", "f6", "d7"]) {
                if (H.find(H.find(s, "square-" + sq), "mark-hint").visible)
                    out.push(sq);
            }
            return out;
        };
        compare(marked(), []);
        fake.state = H.puzzleState({
                "status": "Hint: move the piece on b8."
            }, {
                "hint": {
                    "from": "b8",
                    "to": null
                }
            });
        compare(marked(), ["b8"]);
        fake.state = H.puzzleState({
                "status": "Hint: b8 to c6."
            }, {
                "hint": {
                    "from": "b8",
                    "to": "c6"
                }
            });
        compare(marked(), ["b8", "c6"]);
    }

    // Spec scenarios "A hint redraws little" and "The hint resets"
    function test_a_hint_redraws_only_the_marked_squares_and_the_status() {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = H.puzzleState({}, {});
        const s = createTemporaryObject(puzzleComponent, testCase, {
                "backend": fake
            });
        fake.state = H.puzzleState({
                "status": "Hint: move the piece on b8."
            }, {
                "hint": {
                    "from": "b8",
                    "to": null
                }
            });
        compare(s.dirty, {
                "squares": ["b8"],
                "status": true,
                "info": false
            });
        fake.state = H.puzzleState({
                "status": "Hint: b8 to c6."
            }, {
                "hint": {
                    "from": "b8",
                    "to": "c6"
                }
            });
        compare(s.dirty.squares, ["c6"]);
        compare(s.dirty.status, true);
        // After the user's move: the hint is gone, the squares that changed are redrawn.
        fake.state = H.puzzleState({
                "status": "Correct. Keep going.",
                "fen": "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
                "lastMove": {
                    "from": "b8",
                    "to": "c6"
                }
            }, {});
        verify(s.dirty.squares.indexOf("b8") >= 0 && s.dirty.squares.indexOf("c6") >= 0);
        compare(H.find(H.find(s, "square-b8"), "mark-hint").visible, false);
        compare(H.find(H.find(s, "square-c6"), "mark-hint").visible, false);
        verify(s.dirty.squares.length < 64);
    }

    // Spec scenario "Hints on the board": the screen shows the hint; the board's lights are the
    // backend's and it never lights a hint (tested there)
    function test_the_puzzle_screen_is_hidden_on_other_screens() {
        const s = make(puzzleComponent, H.state({}));
        verify(!s.visible);
        const c = make(choicesComponent, H.puzzleState({}, {}));
        verify(!c.visible);
    }

    // ---- the menu and the routing ----

    // Spec scenario "The user chooses..." and the start menu's `Puzzles`
    function test_the_practice_screen_has_a_puzzles_button_with_its_counts_that_opens_puzzles() {
        const m = make(practiceComponent, H.state({
                "screen": "practice",
                "puzzleMenu": {
                    "available": true,
                    "notice": "",
                    "progress": "Solved 41 · Failed 7"
                }
            }));
        const b = H.find(m, "practice-puzzles");
        verify(b.visible && b.active);
        compare(b.label, "Puzzles\nSolved 41 · Failed 7");
        verify(b.width >= 120 && b.height >= 100);
        mouseClick(b);
        compare(last(m), {
                "cmd": "puzzles"
            });
        const fresh = make(practiceComponent, H.state({
                "screen": "practice"
            }));
        compare(H.find(fresh, "practice-puzzles").label, "Puzzles\nNot tried yet");
    }

    // Before the first state the button does nothing
    function test_the_puzzles_button_does_nothing_before_the_first_state() {
        const m = make(practiceComponent, null);
        const b = H.find(m, "practice-puzzles");
        verify(!m.visible, "the screen is hidden before the first state");
        compare(b.active, false);
        compare(b.label, "Puzzles\nNot tried yet");
        mouseClick(b);
        compare(m.backend.commands.length, 0);
    }

    // Spec scenario "Lichess game open"
    function test_the_puzzles_button_is_inactive_with_the_reason_while_a_lichess_game_is_open() {
        const m = make(practiceComponent, H.state({
                "screen": "practice",
                "puzzleMenu": {
                    "available": false,
                    "notice": "Puzzles are not available while a Lichess game is open.",
                    "progress": "Solved 41 · Failed 7"
                }
            }));
        const b = H.find(m, "practice-puzzles");
        compare(b.active, false);
        compare(b.label, "Puzzles\nPuzzles are not available while a Lichess game is open.");
        mouseClick(b);
        compare(m.backend.commands.length, 0);
    }

    // The menu with `Recent games`, the board button and a game in progress still fits.
    function test_the_practice_screen_with_both_buttons_fits_1404x1872() {
        const m = make(practiceComponent, H.state({
                "screen": "practice",
                "gameInProgress": true,
                "moves": ["e4", "e5"],
                "puzzleMenu": {
                    "available": true,
                    "notice": "",
                    "progress": "Solved 41 · Failed 7"
                }
            }));
        const names = ["practice-puzzles", "practice-openings"];
        checkLayout(m, names);
        const p = rect(m, "practice-puzzles");
        verify(p.y + p.height <= 1872 && p.height >= 100);
        verify(H.find(m, "practice-puzzles").visible);
    }

    function test_main_routes_the_two_puzzle_screens() {
        const main = createTemporaryObject(mainComponent, testCase);
        const loader = main.children[0].children[0];
        loader.messageReceived(2, JSON.stringify(H.puzzlesState({}, {})));
        verify(H.find(main, "puzzles-start").visible);
        verify(!H.find(main, "puzzle-hint").visible);
        verify(!H.find(main, "home-play").visible);
        loader.messageReceived(2, JSON.stringify(H.puzzleState({}, {})));
        verify(H.find(main, "puzzle-hint").visible);
        verify(!H.find(main, "puzzles-start").visible);
        verify(!H.find(main, "home-play").visible);
        loader.messageReceived(2, JSON.stringify(H.state({})));
        verify(H.find(main, "home-play").visible);
        verify(!H.find(main, "puzzle-hint").visible);
    }

    // ---- hostile state messages ----

    function backendWith(message) {
        const main = createTemporaryObject(mainComponent, testCase);
        const loader = main.children[0].children[0];
        loader.messageReceived(2, JSON.stringify(message));
        return main.children[0];
    }

    function test_hostile_puzzle_fields_are_cleaned_and_a_screen_without_its_part_shows_the_menu() {
        for (const [screen, field] of [["puzzles", "puzzles"], ["localPuzzle", "puzzle"]]) {
            for (const bad of [null, 5, "x", [], true]) {
                const b = backendWith(H.state({
                        "screen": screen,
                        [field]: bad
                    }));
                compare(b.state.screen, "menu", screen + " with " + JSON.stringify(bad));
            }
        }
        const b = backendWith(H.puzzlesState({}, {
                "source": "elsewhere",
                "difficulty": 9,
                "theme": "crushing",
                "matching": -5,
                "solved": "7",
                "failed": 1e12,
                "countLine": "x".repeat(10000),
                "canStart": "yes",
                "notice": 42
            }));
        const p = b.state.puzzles;
        compare(b.state.screen, "puzzles");
        compare(p.source, "bundled");
        compare(p.difficulty, "easy");
        compare(p.theme, "any");
        compare(p.matching, 0);
        compare(p.solved, 0);
        compare(p.failed, 0);
        compare(p.countLine.length, 300);
        compare(p.canStart, false);
        compare(p.notice, "");
        const q = backendWith(H.puzzleState({}, {
                "rating": 99999,
                "solved": "yes",
                "themes": ["Fork", 5, null, "x".repeat(100), "a", "b", "c", "d", "e", "f", "g"],
                "hint": {
                    "from": "e9",
                    "to": "e4"
                },
                "counts": "many",
                "id": "y".repeat(100)
            })).state.puzzle;
        compare(q.rating, 0);
        compare(q.solved, false);
        compare(q.themes.length, 8);
        compare(q.themes[1].length, 40);
        compare(q.hint, null);
        compare(q.counts, {
                "solved": 0,
                "failed": 0
            });
        compare(q.id.length, 16);
        const h = backendWith(H.puzzleState({}, {
                "hint": {
                    "from": "e2",
                    "to": "zz"
                }
            })).state.puzzle;
        compare(h.hint, {
                "from": "e2",
                "to": null
            });
        const m = backendWith(H.state({
                "puzzleMenu": {
                    "available": "no",
                    "notice": 5,
                    "progress": {}
                }
            })).state.puzzleMenu;
        compare(m, {
                "available": true,
                "notice": "",
                "progress": ""
            });
        compare(backendWith(H.state({
                "puzzleMenu": {
                    "available": false
                }
            })).state.puzzleMenu.available, false);
        compare(backendWith(H.state({})).state.puzzleMenu.available, true);
    }
}
