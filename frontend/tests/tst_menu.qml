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
            "opponent": "Stockfish · Normal · You play White"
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

    // Spec scenario "Continue"
    function test_continue_names_the_game_and_opens_it() {
        const menu = makeMenu(H.state(playing));
        const b = H.find(menu, "menu-continue");
        verify(b.visible);
        compare(b.label, "Continue\nStockfish · Normal · You play White · Move 7");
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
            "opponent": "Stockfish · Normal · You play White"
        });
        compare(b.label, "Continue\nStockfish · Normal · You play White · Move 14");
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
            "opponent": "Stockfish · Easy · You play Black"
        });
        compare(b.label, "Continue\nStockfish · Easy · You play Black · Move 1");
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
        compare(screen.y, 500);
        compare(H.find(menu, "menu-start").y, 1170);
    }

    // Spec scenario "Start a game"
    function test_start_sends_the_chosen_colour_and_strength() {
        const menu = makeMenu(H.state({}));
        tap(menu, "choice-black");
        tap(menu, "level-Strong");
        tap(menu, "menu-start");
        compare(menu.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "black",
                    "strength": 16
                }
            ]);
    }

    function test_each_level_sends_its_strength() {
        const expected = {
            "Gentle": 2,
            "Easy": 6,
            "Normal": 11,
            "Strong": 16,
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
        compare(H.find(confirm, "confirmQuestion").text, "Start a new game? The current game will be lost.");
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
                    "strength": 11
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
        verify(H.find(first, "level-Normal").chosen);
        const menu = makeMenu(H.state({
                "userColour": "black",
                "strength": 6
            }));
        verify(H.find(menu, "choice-black").chosen);
        verify(H.find(menu, "level-Easy").chosen);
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
            "strength": 16
        });
        verify(H.find(menu, "choice-black").chosen);
        verify(H.find(menu, "level-Strong").chosen);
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
            "strength": 11
        });
        verify(H.find(menu, "choice-random").chosen);
        verify(H.find(menu, "level-Max").chosen);
    }

    // Spec scenario "Layout": every part is there at 1404×1872, nothing overlaps or is cut off,
    // and no part moves between a game in progress and none.
    function test_layout_with_and_without_a_game() {
        const names = ["menuTitle", "menu-continue", "menuHeadingPlayOn", "menu-screen", "menu-board", "menuNotice", "menuHeadingNewGame", "choice-white", "choice-black", "choice-random", "level-Gentle", "level-Easy", "level-Normal", "level-Strong", "level-Max", "menu-start", "menu-lichess"];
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
        }
    }
}
