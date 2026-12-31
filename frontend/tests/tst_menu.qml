pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Menu"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: menuComponent

        MenuScreen {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function makeMenu(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(menuComponent, testCase, {
                "backend": fake
            });
    }

    function tap(menu, name) {
        const item = H.find(menu, name);
        verify(item !== null, name);
        verify(item.visible, name + " is not visible");
        mouseClick(item);
    }

    readonly property var playing: ({
            "gameInProgress": true,
            "moves": ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7", "Re1", "b5", "Bb3"],
            "opponent": "Stockfish · 1800 · You play White"
        })

    // Spec scenario "Before the first state"
    function test_before_the_first_state_the_menu_shows_and_its_buttons_do_nothing() {
        const menu = makeMenu(null);
        verify(menu.visible);
        for (const name of ["menu-screen", "menu-start", "choice-black", "level-Max"]) {
            const b = H.find(menu, name);
            verify(!b.active, name);
            mouseClick(b);
        }
        compare(menu.backend.commands.length, 0);
        // The same in the whole app.
        const main = createTemporaryObject(mainComponent, testCase);
        verify(H.find(main, "menu-start").visible);
        verify(!H.find(main, "statusLine").visible);
    }

    // Spec scenarios "Unknown screen" and "Start with a game in progress" (the frontend's part)
    function test_the_backend_names_the_screen() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const menu = H.find(main, "menu-start");
        backend.state = H.state({
            "screen": "offline"
        });
        verify(!menu.visible);
        verify(H.find(main, "statusLine").visible);
        backend.state = H.state({
            "screen": "menu"
        });
        verify(menu.visible);
        verify(!H.find(main, "statusLine").visible);
    }

    // The list is its own screen, and the viewer shows on the game screen.
    function test_the_list_and_the_viewer_have_their_screens() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const menu = H.find(main, "menu-start");
        const list = H.find(main, "recent-menu");
        const game = H.find(main, "statusLine");
        backend.state = H.state({
            "screen": "recent",
            "recent": {
                "count": 0,
                "page": 1,
                "pages": 1,
                "unreadable": false,
                "rows": []
            }
        });
        verify(list.visible);
        verify(!menu.visible);
        verify(!game.visible);
        backend.state = H.state({
            "screen": "review",
            "view": {
                "kind": "archive",
                "ply": 0,
                "plies": 0
            }
        });
        verify(game.visible);
        verify(!list.visible);
        verify(!menu.visible);
        backend.state = H.state({
            "screen": "menu"
        });
        verify(menu.visible);
        verify(!game.visible);
        verify(!list.visible);
    }

    // Spec scenario "Continue"
    function test_continue_names_the_game_and_opens_it() {
        const menu = makeMenu(H.state(playing));
        const b = H.find(menu, "menu-continue");
        verify(b.visible);
        compare(b.label, "Continue\nStockfish · 1800 · You play White · Move 7");
        mouseClick(b);
        compare(menu.backend.commands, [
                {
                    "cmd": "continueGame"
                }
            ]);
        const moves = [];
        for (let i = 0; i < 26; i++)
            moves.push("Nf3");
        menu.backend.state = H.state({
            "gameInProgress": true,
            "moves": moves,
            "opponent": "Stockfish · 1800 · You play White"
        });
        compare(b.label, "Continue\nStockfish · 1800 · You play White · Move 14");
    }

    // Spec scenarios "A finished game" and "First start"
    function test_a_finished_game_reads_look_at_the_last_game_and_no_game_shows_no_button() {
        const menu = makeMenu(H.state({
                "gameOver": true,
                "status": "You resigned — Stockfish wins.",
                "moves": ["e4", "e5"]
            }));
        const b = H.find(menu, "menu-continue");
        verify(b.visible);
        compare(b.label, "Look at the last game\nYou resigned — Stockfish wins.");
        menu.backend.state = H.state({});
        verify(!b.visible);
        compare(H.find(menu, "menuNotice").text, "");
        // A black game whose engine move is pending counts as started.
        menu.backend.state = H.state({
            "gameInProgress": true,
            "moves": [],
            "opponent": "Stockfish · 1500 · You play Black"
        });
        compare(b.label, "Continue\nStockfish · 1500 · You play Black · Move 1");
    }

    // Spec scenario "Damaged save", "The board is not found", "The USB port cannot be switched"
    function test_the_notice_line_shows_the_backends_text() {
        for (const text of ["The saved game could not be read. Started the previous save.", "The saved game could not be read. Started a new game.", "Board not found. Check the cable. Touch play works.", "The USB port could not be switched."]) {
            const menu = makeMenu(H.state({
                    "notice": text
                }));
            compare(H.find(menu, "menuNotice").text, text);
        }
        // The board was not found: the screen is chosen again, and the buttons work.
        const menu = makeMenu(H.state({
                "notice": "Board not found. Check the cable. Touch play works.",
                "gameInProgress": true,
                "moves": ["e4"]
            }));
        verify(H.find(menu, "menu-screen").chosen);
        verify(!H.find(menu, "menu-board").chosen);
        verify(H.find(menu, "menu-continue").active);
        verify(H.find(menu, "menu-start").active);
    }

    // Spec scenarios "Start does not touch the USB port" (the frontend sends nothing) and "The board connects"
    function test_screen_is_chosen_and_the_board_connects_on_tap() {
        const menu = makeMenu(H.state({}));
        const screen = H.find(menu, "menu-screen");
        const board = H.find(menu, "menu-board");
        verify(screen.chosen);
        verify(!board.chosen);
        compare(board.label, "Chessnut Air");
        compare(menu.backend.commands.length, 0);
        mouseClick(screen);
        compare(menu.backend.commands.length, 0, "Screen is already chosen");
        mouseClick(board);
        compare(menu.backend.commands, [
                {
                    "cmd": "connectBoard"
                }
            ]);
        menu.backend.state = H.state({
            "board": "connecting"
        });
        verify(board.chosen);
        verify(!screen.chosen);
        compare(board.label, "Chessnut Air\nConnecting…");
        menu.backend.state = H.state({
            "board": "connected"
        });
        verify(board.chosen);
        compare(board.label, "Chessnut Air\nConnected");
        mouseClick(board);
        compare(menu.backend.commands.length, 1, "no second connect");
    }

    // Spec scenario "Back to the screen" (and cancelling while connecting)
    function test_screen_disconnects_the_board() {
        for (const board of ["connected", "connecting"]) {
            const menu = makeMenu(H.state({
                    "board": board
                }));
            mouseClick(H.find(menu, "menu-screen"));
            compare(menu.backend.commands, [
                    {
                        "cmd": "disconnectBoard"
                    }
                ]);
        }
    }

    // The decision for a tablet without the role file: no `Chessnut Air`, `Screen` stays chosen.
    function test_without_a_role_file_the_board_button_is_not_shown() {
        const menu = makeMenu(H.state({
                "boardAvailable": false
            }));
        verify(!H.find(menu, "menu-board").visible);
        const screen = H.find(menu, "menu-screen");
        verify(screen.visible);
        verify(screen.chosen);
        compare(screen.x, 72);
        compare(screen.y, 630);
        compare(H.find(menu, "menu-start").y, 1300);
    }

    // Spec scenario "Start a game"
    function test_start_sends_the_chosen_colour_and_strength() {
        const menu = makeMenu(H.state({}));
        tap(menu, "choice-black");
        tap(menu, "level-2100");
        tap(menu, "menu-start");
        compare(menu.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "black",
                    "strength": 2100
                }
            ]);
    }

    function test_each_level_sends_its_strength() {
        const expected = {
            "1320": 1320,
            "1500": 1500,
            "1800": 1800,
            "2100": 2100,
            "2500": 2500,
            "Max": 20
        };
        for (const label in expected) {
            const menu = makeMenu(H.state({}));
            tap(menu, "level-" + label);
            tap(menu, "menu-start");
            compare(menu.backend.commands[0].strength, expected[label]);
        }
    }

    // Spec scenario "Random colour"
    function test_random_sends_either_colour() {
        const menu = makeMenu(H.state({}));
        tap(menu, "choice-random");
        for (let i = 0; i < 64; i++)
            mouseClick(H.find(menu, "menu-start"));
        const seen = new Set(menu.backend.commands.map(c => c.colour));
        compare(menu.backend.commands.length, 64);
        verify(seen.has("white") && seen.has("black"), "both colours over 64 starts");
        verify(!seen.has("random"));
    }

    // Spec scenario "Start while a game is in progress"
    function test_start_with_a_game_in_progress_asks_first() {
        const menu = makeMenu(H.state(playing));
        const confirm = H.find(menu, "confirmNewGame");
        tap(menu, "menu-start");
        verify(confirm.visible);
        compare(H.find(confirm, "confirmQuestion").text, "Start a new game? The current game goes to Recent games.");
        compare(H.find(confirm, "confirmYes").label, "New game");
        compare(H.find(confirm, "confirmCancel").label, "Cancel");
        compare(menu.backend.commands.length, 0);
        mouseClick(H.find(confirm, "confirmCancel"));
        verify(!confirm.visible);
        compare(menu.backend.commands.length, 0);
        tap(menu, "menu-start");
        mouseClick(H.find(confirm, "confirmYes"));
        verify(!confirm.visible);
        compare(menu.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "white",
                    "strength": 1800
                }
            ]);
    }

    function test_start_after_a_finished_game_asks_nothing() {
        const menu = makeMenu(H.state({
                "gameOver": true,
                "status": "Checkmate — you win."
            }));
        tap(menu, "menu-start");
        verify(!H.find(menu, "confirmNewGame").visible);
        compare(menu.backend.commands.length, 1);
    }

    // Spec scenario "Preselected choices"
    function test_the_choices_of_the_current_game_are_preselected_when_the_menu_opens() {
        const first = makeMenu(H.state({}));
        verify(H.find(first, "choice-white").chosen);
        verify(H.find(first, "level-1800").chosen);
        const menu = makeMenu(H.state({
                "userColour": "black",
                "strength": 1500
            }));
        verify(H.find(menu, "choice-black").chosen);
        verify(H.find(menu, "level-1500").chosen);
        verify(!H.find(menu, "choice-white").chosen);
        verify(H.find(menu, "menu-start").active);
        // The same when the menu opens later, with the game of that moment.
        menu.backend.state = H.state({
            "screen": "offline",
            "userColour": "white",
            "strength": 20
        });
        menu.backend.state = H.state({
            "screen": "menu",
            "userColour": "white",
            "strength": 20
        });
        verify(H.find(menu, "choice-white").chosen);
        verify(H.find(menu, "level-Max").chosen);
    }

    // The first state seeds the choices, also when it arrives after the menu is shown.
    function test_the_first_state_seeds_the_choices() {
        const menu = makeMenu(null);
        menu.backend.state = H.state({
            "userColour": "black",
            "strength": 2100
        });
        verify(H.find(menu, "choice-black").chosen);
        verify(H.find(menu, "level-2100").chosen);
    }

    // Spec scenario "A state arrives while choosing"
    function test_a_state_while_choosing_keeps_the_choices() {
        const menu = makeMenu(H.state(playing));
        tap(menu, "choice-random");
        tap(menu, "level-Max");
        menu.backend.state = H.state({
            "gameInProgress": true,
            "moves": ["e4", "e5"],
            "userColour": "white",
            "strength": 1800
        });
        verify(H.find(menu, "choice-random").chosen);
        verify(H.find(menu, "level-Max").chosen);
    }



    // A tap on a strength button changes the look of only the old and the new chosen button
    // (the rest of the menu is not touched, so only those two are redrawn on the e-ink panel).
    function test_a_tap_on_a_strength_changes_only_the_old_and_the_new_chosen_button() {
        const menu = makeMenu(H.state({}));
        const names = ["choice-white", "choice-black", "choice-random", "level-1320", "level-1500", "level-1800", "level-2100", "level-2500", "level-Max"];
        const chosen = () => names.map(n => H.find(menu, n).chosen);
        const before = chosen();
        tap(menu, "level-2500");
        const after = chosen();
        const changed = names.filter((n, i) => before[i] !== after[i]);
        compare(changed, ["level-1800", "level-2500"]);
    }

    // A valid Elo that is not a step: no step button is chosen, and Start sends it unchanged.
    function test_an_elo_without_a_button_highlights_no_step_and_is_sent_by_start() {
        const menu = makeMenu(H.state({
                "strength": 1400
            }));
        for (const label of ["1320", "1500", "1800", "2100", "2500", "Max"])
            verify(!H.find(menu, "level-" + label).chosen, label);
        tap(menu, "menu-start");
        compare(menu.backend.commands[0].strength, 1400);
    }
    // Spec scenario "The note is shown"
    function test_the_note_is_shown_under_the_strength_buttons() {
        for (const state of [H.state(playing), H.state({})]) {
            const menu = makeMenu(state);
            const note = H.find(menu, "strengthNote");
            verify(note.visible);
            compare(note.text, "Stockfish's own Elo scale — not a Lichess rating.");
            const start = H.find(menu, "menu-start");
            verify(note.y >= H.find(menu, "level-Max").y + H.find(menu, "level-Max").height);
            verify(note.y + note.height <= start.y, "the note overlaps Start");
        }
    }

    // Spec scenario "Layout of the row": six buttons, 200 wide, from x 72 to 1332
    function test_the_six_strength_buttons_sit_in_one_row() {
        const menu = makeMenu(H.state({}));
        const labels = ["1320", "1500", "1800", "2100", "2500", "Max"];
        let right = 0;
        for (let i = 0; i < labels.length; i++) {
            const b = H.find(menu, "level-" + labels[i]);
            compare(b.label, labels[i]);
            compare(b.x, 72 + i * 212);
            compare(b.y, 1120);
            compare(b.width, 200);
            compare(b.height, 140);
            verify(b.x >= right, "overlap");
            right = b.x + b.width;
        }
        compare(right, 1332);
        for (const old of ["Gentle", "Easy", "Normal", "Strong", "Under 1320"])
            compare(H.find(menu, "level-" + old), null);
    }

    // Spec scenario "A game from a save of an older version of the app": the backend sends the
    // migrated number, and the menu shows it.
    function test_a_migrated_save_shows_its_new_strength() {
        const menu = makeMenu(H.state({
                "strength": 2100,
                "opponent": "Stockfish · 2100 · You play White",
                "gameInProgress": true,
                "moves": ["e4", "e5"]
            }));
        verify(H.find(menu, "level-2100").chosen);
        compare(H.find(menu, "menu-continue").label, "Continue\nStockfish · 2100 · You play White · Move 2");
    }
    // Spec scenario "Layout": every part is there at 1404×1872, nothing overlaps or is cut off,
    // and no part moves between a game in progress and none.
    function test_layout_with_and_without_a_game() {
        const names = ["menuTitle", "menu-continue", "menu-recent", "menuHeadingPlayOn", "menu-screen", "menu-board", "menuNotice", "menuHeadingNewGame", "choice-white", "choice-black", "choice-random", "level-1320", "level-1500", "level-1800", "level-2100", "level-2500", "level-Max", "strengthNote", "menu-start", "menu-lichess"];
        const boxes = {};
        for (const state of [H.state(playing), H.state({})]) {
            const menu = makeMenu(Object.assign({}, state, {
                    "notice": "The game could not be saved. Play continues.  ·  The USB port could not be switched."
                }));
            compare(menu.width, 1404);
            compare(menu.height, 1872);
            const shown = [];
            for (const name of names) {
                const item = H.find(menu, name);
                verify(item !== null, name);
                const box = [item.x, item.y, item.width, item.height];
                if (name in boxes)
                    compare(box, boxes[name], name + " moved");
                boxes[name] = box;
                if (!item.visible) {
                    verify(name === "menu-continue", name + " is hidden");
                    continue;
                }
                verify(item.x >= 0 && item.y >= 0 && item.x + item.width <= 1404 && item.y + item.height <= 1872, name + " is off the screen");
                if (name.startsWith("menu-") || name.startsWith("choice-") || name.startsWith("level-"))
                    verify(item.width >= 120 && item.height >= 100, name + " is too small");
                shown.push([name, item]);
            }
            for (let i = 0; i < shown.length; i++) {
                for (let j = i + 1; j < shown.length; j++) {
                    const [, a] = shown[i];
                    const [, b] = shown[j];
                    verify(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y, shown[i][0] + " overlaps " + shown[j][0]);
                }
            }
            // No text is cut off: every button's label fits inside it, the notice is whole.
            for (const [name, item] of shown) {
                const text = item.children.find(c => c.hasOwnProperty("truncated"));
                if (text !== undefined)
                    verify(!text.truncated && text.contentHeight <= text.height + 0.5, name + " is cut off");
            }
            const notice = H.find(menu, "menuNotice");
            verify(!notice.truncated);
            verify(notice.contentWidth <= notice.width);
            // The strength note is whole too (Text items are not the child of a button).
            const note = H.find(menu, "strengthNote");
            verify(!note.truncated);
            verify(note.contentWidth <= note.width);
            verify(note.contentHeight <= note.height + 0.5);
        }
    }

    // Spec scenario "New game and the old game cannot be kept"
    function test_the_question_when_the_old_game_cannot_be_kept() {
        const menu = makeMenu(H.state(playing));
        const ask = H.find(menu, "confirmKeepFailed");
        verify(!ask.visible, "not asked unless the backend says so");
        menu.backend.state = H.state(Object.assign({}, playing, {
                "keepFailed": true
            }));
        verify(ask.visible);
        compare(H.find(ask, "confirmQuestion").text, "Start without keeping the old game?");
        compare(H.find(ask, "confirmYes").label, "New game");
        compare(H.find(ask, "confirmCancel").label, "Cancel");
        mouseClick(H.find(ask, "confirmCancel"));
        compare(menu.backend.commands, [{
                    "cmd": "cancelNewGame"
                }]);
        mouseClick(H.find(ask, "confirmYes"));
        compare(menu.backend.commands[1], {
                "cmd": "confirmNewGame"
            });
        // The backend answers with a state without the question.
        menu.backend.state = H.state(playing);
        verify(!ask.visible);
    }

    // Spec scenario "Button with games"
    function test_the_recent_games_button_shows_the_count_and_opens_the_list() {
        for (const [count, line] of [[12, "12 games"], [1, "1 game"], [0, "No games yet"]]) {
            const menu = makeMenu(H.state({
                    "recentCount": count
                }));
            const b = H.find(menu, "menu-recent");
            verify(b.visible && b.active);
            compare(b.label, "Recent games\n" + line);
        }
        const menu = makeMenu(H.state({
                "recentCount": 3
            }));
        mouseClick(H.find(menu, "menu-recent"));
        compare(menu.backend.commands, [{
                    "cmd": "recent"
                }]);
    }

    // Spec scenario "Directory unreadable": the button then shows no count
    function test_the_recent_games_button_shows_no_count_when_the_folder_cannot_be_read() {
        const menu = makeMenu(H.state({
                "recentUnreadable": true
            }));
        compare(H.find(menu, "menu-recent").label, "Recent games");
    }

    // The button is there, with a game in progress and without; nothing else moves (see the layout
    // test above, which names it).
    function test_the_recent_games_button_sits_between_continue_and_play_on() {
        for (const state of [H.state(playing), H.state({})]) {
            const menu = makeMenu(state);
            const b = H.find(menu, "menu-recent");
            compare([b.x, b.y, b.width, b.height], [72, 410, 1260, 110]);
            const cont = H.find(menu, "menu-continue");
            verify(cont.y + cont.height <= b.y);
            verify(b.y + b.height <= H.find(menu, "menuHeadingPlayOn").y);
        }
    }

    // Only the menu screen shows the menu: the list and the viewer are other screens.
    function test_the_menu_hides_for_the_list_and_the_viewer() {
        for (const screen of ["recent", "review", "offline"]) {
            const menu = makeMenu(H.state({
                    "screen": screen
                }));
            verify(!menu.visible, screen);
        }
        verify(makeMenu(H.state({})).visible);
        verify(makeMenu(null).visible);
    }
}
