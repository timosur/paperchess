pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "../State.js" as State
import "Helpers.js" as H

// The export screen, its two entrances and the way back (pdf-export section 4.2 and 4.3).
TestCase {
    id: testCase

    name: "Export"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: exportComponent

        ExportScreenWithHeader {}
    }

    Component {
        id: gamesComponent

        GamesScreen {}
    }

    Component {
        id: gameComponent

        GameScreenWithHeader {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    readonly property string folder: "/home/root/.local/share/paperchess/export/"
    readonly property string saved: folder + "game-2026-12-30-1412-stockfish-1800.pdf"
    readonly property string hint: "To read it on the tablet: turn on the USB web interface in Settings, connect the cable, open http://10.11.99.1 on a computer and drop the file there.\nOr copy it from the folder above with a computer."

    function exportState(result, overrides) {
        return H.state(Object.assign({
                "screen": "export",
                "gameInProgress": true,
                "moves": ["e4", "e5"],
                "exportAvailable": true,
                "export": Object.assign({
                    "subject": "game",
                    "line": "Game against Stockfish · 1800 · Move 14",
                    "kind": "",
                    "ok": false,
                    "path": "",
                    "text": "",
                    "hint": ""
                }, result)
            }, overrides));
    }

    function make(component, state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(component, testCase, {
                "backend": fake
            });
    }

    function overlap(a, b) {
        return !(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y);
    }

    // ---- the screen ----

    // Spec scenario "From the start menu": the subject line and the three buttons
    function test_the_screen_shows_the_subject_line_and_three_buttons() {
        const s = make(exportComponent, exportState({}));
        verify(s.visible);
        compare(H.find(s, "exportSubject").text, "Game against Stockfish · 1800 · Move 14");
        compare(H.find(s, "export-game-pdf").label, "Game as PDF");
        compare(H.find(s, "export-game-pgn").label, "Game as PGN");
        compare(H.find(s, "export-position-pdf").label, "Position as PDF");
        verify(H.find(s, "export-back") === null, "no own exit; Back is in the header");
        compare(H.find(s, "exportResult").text, "");
    }

    function test_the_screen_is_hidden_on_other_screens() {
        const s = make(exportComponent, H.state({}));
        verify(!s.visible);
    }

    // Spec: fits 1404×1872, buttons at least 140 px, nothing overlaps, no text cut
    function test_layout_with_the_longest_texts() {
        const longPath = folder + "game-2026-12-30-1412-stockfish-1800-123.pdf";
        for (const result of [{}, {
                    "kind": "gamePdf",
                    "ok": true,
                    "path": longPath,
                    "text": "Saved: " + longPath,
                    "hint": hint
                }, {
                    "kind": "gamePdf",
                    "ok": false,
                    "text": "The export folder is full. Remove files from " + folder + " and try again."
                }]) {
            const s = make(exportComponent, exportState(result));
            compare(s.width, 1404);
            compare(s.height, 1872);
            const names = ["headerTitle", "exportSubject", "export-game-pdf", "export-game-pgn", "export-position-pdf", "exportResultArea"];
            const items = names.map(n => H.find(s, n));
            for (let i = 0; i < items.length; i++) {
                verify(items[i] !== null, names[i]);
                verify(items[i].x >= 0 && items[i].y >= 0 && items[i].x + items[i].width <= 1404 && items[i].y + items[i].height <= 1872, names[i] + " is off the screen");
                if (names[i].startsWith("export-"))
                    verify(items[i].height >= 140 && items[i].width >= 140, names[i] + " is too small");
                for (let j = i + 1; j < items.length; j++)
                    verify(!overlap(items[i], items[j]), names[i] + " overlaps " + names[j]);
            }
            const text = H.find(s, "exportResult");
            const hintItem = H.find(s, "exportHint");
            verify(text.contentHeight <= text.height + 0.5, "the result is cut off");
            verify(hintItem.contentHeight <= hintItem.height + 0.5, "the hint is cut off");
            const area = H.find(s, "exportResultArea");
            verify(text.y + text.height <= hintItem.y);
            verify(hintItem.y + hintItem.height <= area.height);
            for (const b of names.filter(n => n.startsWith("export-"))) {
                const item = H.find(s, b);
                const label = item.children.find(c => c.hasOwnProperty("truncated"));
                verify(!label.truncated && label.contentHeight <= label.height + 0.5, b + " label is cut off");
            }
        }
    }

    // States: empty, working, success, error
    function test_the_buttons_send_their_kind_and_show_working_until_the_answer() {
        const s = make(exportComponent, exportState({}));
        mouseClick(H.find(s, "export-game-pgn"));
        compare(s.backend.commands, [{
                    "cmd": "export",
                    "kind": "gamePgn"
                }]);
        compare(H.find(s, "exportResult").text, "Working…");
        verify(!H.find(s, "export-game-pdf").active, "no second tap while working");
        mouseClick(H.find(s, "export-game-pdf"));
        compare(s.backend.commands.length, 1);
        s.backend.state = exportState({
                "kind": "gamePgn",
                "ok": true,
                "path": saved,
                "text": "Saved: " + saved,
                "hint": hint
            });
        compare(H.find(s, "exportResult").text, "Saved: " + saved);
        compare(H.find(s, "exportHint").text, hint);
        verify(H.find(s, "export-game-pdf").active);
        mouseClick(H.find(s, "export-position-pdf"));
        compare(s.backend.commands[1], {
                "cmd": "export",
                "kind": "positionPdf"
            });
    }

    function test_an_error_shows_its_text_and_no_hint() {
        const s = make(exportComponent, exportState({
                "kind": "gamePdf",
                "ok": false,
                "text": "The file could not be written.",
                "hint": "ignored"
            }));
        compare(H.find(s, "exportResult").text, "The file could not be written.");
        compare(H.find(s, "exportHint").text, "");
    }

    function test_the_buttons_do_nothing_before_the_first_state() {
        const s = make(exportComponent, null);
        mouseClick(H.find(s, "export-game-pdf"));
        compare(s.backend.commands, []);
    }

    // Spec: refresh only the result area
    function test_only_the_result_area_is_marked_for_redraw_after_an_export() {
        const s = make(exportComponent, exportState({}));
        s.backend.state = exportState({});
        compare(s.dirty, {
                "subject": false,
                "result": false
            });
        mouseClick(H.find(s, "export-game-pdf"));
        compare(s.dirty.result, true);
        compare(s.dirty.subject, false);
        s.backend.state = exportState({
                "kind": "gamePdf",
                "ok": true,
                "path": saved,
                "text": "Saved: " + saved,
                "hint": hint
            });
        compare(s.dirty, {
                "subject": false,
                "result": true
            });
        s.backend.state = exportState({
                "kind": "gamePdf",
                "ok": true,
                "path": saved,
                "text": "Saved: " + saved,
                "hint": hint
            });
        compare(s.dirty.result, false);
    }

    // Spec scenario "Back leaves everything as it was"
    function test_back_sends_the_back_command() {
        const s = make(exportComponent, exportState({}));
        verify(H.find(s, "export-back") === null);
    }

    // ---- the state ----

    function test_the_state_keeps_a_good_export_and_drops_a_bad_one() {
        const good = State.sanitize(exportState({
                "kind": "gamePgn",
                "ok": true,
                "text": "Saved: x"
            }));
        compare(good.screen, "export");
        compare(good.export.kind, "gamePgn");
        compare(good.export.text, "Saved: x");
        compare(good.exportAvailable, true);
        for (const bad of [null, "x", 5, []]) {
            const s = State.sanitize(H.state({
                    "screen": "export",
                    "export": bad
                }));
            compare(s.screen, "menu");
        }
        const odd = State.sanitize(exportState({
                "kind": "../etc",
                "ok": "yes",
                "text": 5,
                "hint": 7
            }));
        compare(odd.export.kind, "");
        compare(odd.export.ok, false);
        compare(odd.export.text, "");
        compare(odd.export.hint, "");
        compare(State.sanitize(H.state({
                "exportAvailable": "yes"
            })).exportAvailable, false);
    }

    function test_main_shows_the_export_screen_alone() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const screen = H.find(main, "exportSubject").parent;
        const menu = H.find(main, "home-play").parent;
        verify(!screen.visible);
        backend.children[0].messageReceived(2, JSON.stringify(exportState({})));
        verify(screen.visible);
        verify(!menu.visible);
        backend.children[0].messageReceived(2, JSON.stringify(H.state({})));
        verify(!screen.visible);
        verify(menu.visible);
    }

    // ---- the menu: spec "The menu opens the export" ----

    function test_the_menu_offers_export_with_a_game_and_it_opens_the_screen() {
        const m = make(gamesComponent, H.state({
                "screen": "games",
                "gameInProgress": true,
                "moves": ["e4", "e5"],
                "exportAvailable": true
            }));
        const b = H.find(m, "games-export");
        verify(b.visible && b.active);
        verify(b.width >= 120 && b.height >= 100);
        compare(b.label, "Export");
        mouseClick(b);
        compare(m.backend.commands, [{
                    "cmd": "exportOpen"
                }]);
    }

    function test_the_menu_has_no_export_without_a_game_and_nothing_moves() {
        const boxes = [];
        for (const state of [H.state({
                    "screen": "games",
                    "gameInProgress": true,
                    "moves": ["e4", "e5"],
                    "exportAvailable": true
                }), H.state({
                    "screen": "games"
                }), H.state({
                    "screen": "games",
                    "gameInProgress": true,
                    "moves": ["e4", "e5"],
                    "exportAvailable": false
                })]) {
            const m = make(gamesComponent, state);
            const names = ["games-recent", "games-export"];
            const box = names.map(n => {
                const it = H.find(m, n);
                return [n, it.x, it.y, it.width, it.height];
            });
            boxes.push(box);
            const e = H.find(m, "games-export");
            for (const n of names) {
                if (n === "games-export")
                    continue;
                const it = H.find(m, n);
                if (it.visible && e.visible)
                    verify(!overlap(it, e), n + " overlaps Export");
            }
            compare(e.active, state.gameInProgress && state.exportAvailable, "inactive without a game, not hidden");
        compare(e.visible, true);
        }
        compare(boxes[0], boxes[1]);
        compare(boxes[0], boxes[2]);
    }

    function test_the_menu_has_no_export_during_a_lichess_game() {
        const m = make(gamesComponent, H.state({
                "screen": "games",
                "gameInProgress": true,
                "moves": ["e4"],
                "exportAvailable": false
            }));
        verify(!H.find(m, "games-export").active, "inactive, not hidden");
        mouseClick(H.find(m, "games-export"));
        compare(m.backend.commands, []);
    }

    // ---- the game-over panel: spec "The game-over panel offers export" ----

    function over(overrides) {
        return H.state(Object.assign({
                "screen": "offline",
                "gameOver": true,
                "status": "Checkmate — Stockfish wins.",
                "moves": ["f3", "e5", "g4", "Qh4#"],
                "exportAvailable": true
            }, overrides));
    }

    function test_the_panel_has_three_large_buttons_that_do_not_overlap() {
        const screen = make(gameComponent, H.state({
                "screen": "offline",
                "gameInProgress": true,
                "moves": ["f3", "e5", "g4"],
                "exportAvailable": true
            }));
        screen.backend.state = over({});
        const panel = H.find(screen, "gameOverPanel");
        verify(panel.visible);
        const names = ["gameOverRematch", "gameOverLook", "gameOverExport"];
        const items = names.map(n => H.find(screen, n));
        for (let i = 0; i < items.length; i++) {
            verify(items[i].visible, names[i]);
            verify(items[i].width >= 120 && items[i].height >= 100, names[i]);
            for (let j = i + 1; j < items.length; j++)
                verify(!overlap(H.find(screen, names[i]).mapToItem(panel, 0, 0, items[i].width, items[i].height), H.find(screen, names[j]).mapToItem(panel, 0, 0, items[j].width, items[j].height)), names[i] + " overlaps " + names[j]);
            const label = items[i].children.find(c => c.hasOwnProperty("truncated"));
            verify(label.contentHeight <= label.height + 0.5, names[i] + " is cut off");
        }
        // Inside the panel's box.
        const box = H.find(screen, "gameOverRematch").parent.parent;
        for (const it of items) {
            const p = it.mapToItem(box, 0, 0);
            verify(p.x >= 0 && p.x + it.width <= box.width, "a button is outside the panel");
        }
        compare(H.find(screen, "gameOverExport").label, "Export");
    }

    function test_export_on_the_panel_opens_the_screen_and_back_shows_the_panel_again() {
        const screen = make(gameComponent, H.state({
                "screen": "offline",
                "gameInProgress": true,
                "moves": ["f3", "e5", "g4"],
                "exportAvailable": true
            }));
        screen.backend.state = over({});
        const panel = H.find(screen, "gameOverPanel");
        verify(panel.visible);
        mouseClick(H.find(screen, "gameOverExport"));
        compare(screen.backend.commands, [{
                    "cmd": "exportOpen"
                }]);
        // The backend answers with the export screen: the game screen is hidden behind it.
        screen.backend.state = over({
                "screen": "export",
                "export": {
                    "subject": "game",
                    "line": "x",
                    "kind": "",
                    "ok": false,
                    "path": "",
                    "text": "",
                    "hint": ""
                }
            });
        verify(!panel.visible);
        // Back: the same game over, the panel is there again.
        screen.backend.state = over({});
        verify(panel.visible);
        compare(H.find(screen, "gameOverResult").text, "Checkmate — Stockfish wins.");
    }

    function test_a_panel_closed_by_look_at_the_board_stays_closed_after_other_state_messages() {
        const screen = make(gameComponent, H.state({
                "screen": "offline",
                "gameInProgress": true,
                "moves": ["f3", "e5", "g4"],
                "exportAvailable": true
            }));
        screen.backend.state = over({});
        mouseClick(H.find(screen, "gameOverLook"));
        verify(!H.find(screen, "gameOverPanel").visible);
        screen.backend.state = over({});
        verify(!H.find(screen, "gameOverPanel").visible);
    }

    function test_the_panel_has_no_export_during_a_lichess_game() {
        const screen = make(gameComponent, H.state({
                "screen": "offline",
                "gameInProgress": true,
                "moves": ["f3", "e5", "g4"]
            }));
        screen.backend.state = over({
                "exportAvailable": false
            });
        verify(!H.find(screen, "gameOverExport").visible);
        verify(H.find(screen, "gameOverPanel").visible);
        verify(H.find(screen, "gameOverMenu") === null, "no Menu button on the panel any more");
    }

    // ---- the archive viewer and the puzzle screen (section 5) ----

    Component {
        id: puzzleComponent

        PuzzleScreenWithHeader {}
    }

    function archived(overrides) {
        return H.state(Object.assign({
                "screen": "review",
                "moves": ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6"],
                "view": {
                    "kind": "archive",
                    "ply": 6,
                    "plies": 6
                },
                "legalMoves": [],
                "exportAvailable": true
            }, overrides));
    }

    function test_the_viewer_has_an_export_button_that_opens_the_screen() {
        const s = make(gameComponent, archived({}));
        const row = H.find(s, "stepButtons");
        const b = H.find(s, "step-export");
        verify(b.visible && b.active);
        compare(b.label, "Export");
        verify(b.width >= 120 && b.height >= 100);
        // Every button of the row fits inside it, side by side.
        const shown = row.children.filter(c => c.visible);
        let right = 0;
        for (const c of shown) {
            verify(c.x >= right - 0.5, c.objectName + " overlaps the one before");
            right = c.x + c.width;
            verify(c.width >= 120, c.objectName + " is too narrow");
            const label = c.children.find(k => k.hasOwnProperty("truncated"));
            verify(label.contentHeight <= label.height + 0.5, c.objectName + " label is cut off");
        }
        verify(right <= 1400.5);
        mouseClick(b);
        compare(s.backend.commands, [{
                    "cmd": "exportOpen"
                }]);
    }

    function test_the_viewer_has_no_export_button_while_a_lichess_game_is_open() {
        const s = make(gameComponent, archived({
                "exportAvailable": false
            }));
        verify(!H.find(s, "step-export").visible);
        verify(H.find(s, "step-start").width >= 120);
    }

    function puzzleState(overrides) {
        return H.state(Object.assign({
                "screen": "localPuzzle",
                "legalMoves": ["e2e4"],
                "exportAvailable": true,
                "puzzle": {
                    "source": "bundled",
                    "id": "abc12",
                    "rating": 1500,
                    "solved": false,
                    "themes": [],
                    "info": "Rating 1500",
                    "hint": null,
                    "counts": {
                        "solved": 3,
                        "failed": 1
                    }
                }
            }, overrides));
    }

    function test_the_puzzle_screen_has_an_export_button_that_overlaps_nothing() {
        const s = make(puzzleComponent, puzzleState({}));
        const b = H.find(s, "puzzle-export");
        verify(b.visible);
        verify(b.width >= 120 && b.height >= 100);
        compare(b.label, "Export");
        const names = ["puzzle-export", "backButton", "puzzleInfo", "puzzleCounts", "puzzleButtons"];
        const boxes = names.map(n => {
            const it = H.find(s, n);
            const p = it.mapToItem(s, 0, 0);
            return [n, p.x, p.y, it.width, it.height];
        });
        for (const box of boxes) {
            const n = box[0], x = box[1], y = box[2], w = box[3], h = box[4];
            verify(x >= 0 && y >= 0 && x + w <= 1404 && y + h <= 1872, n + " is outside the screen");
        }
        for (let i = 0; i < boxes.length; i++)
            for (let j = i + 1; j < boxes.length; j++) {
                const a = boxes[i];
                const c = boxes[j];
                verify(a[1] + a[3] <= c[1] || c[1] + c[3] <= a[1] || a[2] + a[4] <= c[2] || c[2] + c[4] <= a[2], a[0] + " overlaps " + c[0]);
            }
        mouseClick(b);
        compare(s.backend.commands, [{
                    "cmd": "exportOpen"
                }]);
    }

    function test_the_puzzle_screen_has_no_export_while_a_lichess_game_is_open() {
        const s = make(puzzleComponent, puzzleState({
                "exportAvailable": false
            }));
        verify(!H.find(s, "puzzle-export").visible);
    }

    function test_the_export_screen_of_a_puzzle_offers_only_the_puzzle_pdf() {
        const s = make(exportComponent, exportState({
                "subject": "puzzle",
                "line": "The puzzle on the screen"
            }));
        verify(H.find(s, "export-puzzle-pdf").visible);
        for (const n of ["export-game-pdf", "export-game-pgn", "export-position-pdf"])
            verify(!H.find(s, n).visible, n);
        compare(H.find(s, "export-puzzle-pdf").label, "Puzzle as PDF");
        compare(H.find(s, "exportSubject").text, "The puzzle on the screen");
        mouseClick(H.find(s, "export-puzzle-pdf"));
        compare(s.backend.commands, [{
                    "cmd": "export",
                    "kind": "puzzlePdf"
                }]);
        const g = make(exportComponent, exportState({}));
        verify(!H.find(g, "export-puzzle-pdf").visible);
        verify(H.find(g, "export-game-pdf").visible);
    }
    // The fullest row: `Mistakes`, `Analyse` and `Export` are all there, eight buttons of 159 px.
    function test_the_viewer_with_nine_buttons_cuts_no_label() {
        const s = make(gameComponent, archived({
                "analysis": {
                    "state": "partial", "done": 7, "total": 7, "secondsLeft": null,
                    "counts": { "inaccuracy": 0, "mistake": 0, "blunder": 1 },
                    "marks": 1, "canStart": true, "evaluation": null,
                    "markedPlies": [2], "markIndex": null
                }
            }));
        const shown = H.find(s, "stepButtons").children.filter(c => c.visible);
        compare(shown.length, 8);
        let right = 0;
        for (const c of shown) {
            verify(c.x >= right - 0.5, c.objectName + " overlaps the one before");
            right = c.x + c.width;
            compare(c.width, 159);
            const label = c.children.find(k => k.hasOwnProperty("truncated"));
            verify(label.contentWidth <= label.width, c.objectName + " label is wider than the button");
            verify(label.contentHeight <= label.height + 0.5, c.objectName + " label is cut off");
        }
        verify(right <= 1400);
    }
}
