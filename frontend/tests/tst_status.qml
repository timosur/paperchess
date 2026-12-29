pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Status"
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

    function statusOf(screen) {
        return H.find(screen, "statusLine").text;
    }

    // Spec scenario "Waiting for the engine"
    function test_waiting_for_the_engine() {
        const screen = makeScreen(H.state({
                "engine": "thinking",
                "status": "Stockfish is thinking…",
                "legalMoves": [],
                "gameInProgress": true,
                "moves": ["e4"]
            }));
        compare(statusOf(screen), "Stockfish is thinking…");
        verify(!H.find(screen, "button-restartEngine").visible);
    }

    // Spec scenario "Touch during thinking" (the UI half; the backend half is in the engine tests)
    function test_touch_during_thinking() {
        const moves = [];
        for (let i = 0; i < 100; i++)
            moves.push("Nf3");
        const screen = makeScreen(H.state({
                "engine": "thinking",
                "status": "Stockfish is thinking…",
                "legalMoves": [],
                "gameInProgress": true,
                "moves": moves
            }));
        // Flipping sends its command at once, and the status line still says it is thinking.
        mouseClick(H.find(screen, "button-flip"));
        compare(screen.backend.commands, [
                {
                    "cmd": "flip"
                }
            ]);
        compare(statusOf(screen), "Stockfish is thinking…");
        // The move list scrolls.
        const list = H.find(screen, "moveList");
        list.contentY = 0;
        compare(list.contentY, 0);
        list.contentY = 100;
        compare(list.contentY, 100);
        compare(statusOf(screen), "Stockfish is thinking…");
        // Take back and new game stay available.
        mouseClick(H.find(screen, "button-takeBack"));
        compare(screen.backend.commands[1], {
                "cmd": "takeBack"
            });
        mouseClick(H.find(screen, "button-newGame"));
        verify(H.find(screen, "confirmNewGame").visible);
    }

    // Spec scenario "Engine crashed"
    function test_engine_crashed_shows_the_text_and_the_restart_button() {
        const screen = makeScreen(H.state({
                "engine": "stopped",
                "status": "Stockfish stopped.",
                "gameInProgress": true,
                "moves": ["e4"]
            }));
        compare(statusOf(screen), "Stockfish stopped.");
        const restart = H.find(screen, "button-restartEngine");
        verify(restart.visible);
        compare(restart.label, "Restart engine");
        mouseClick(restart);
        compare(screen.backend.commands, [
                {
                    "cmd": "restartEngine"
                }
            ]);
        // Once the engine runs again, the button is gone.
        screen.backend.state = H.state({
                "engine": "thinking",
                "status": "Stockfish is thinking…"
            });
        verify(!restart.visible);
        compare(statusOf(screen), "Stockfish is thinking…");
    }

    // Spec scenario "Board disconnected"
    function test_board_disconnected() {
        const screen = makeScreen(H.state({
                "board": "disconnected",
                "status": "Board is not connected. Touch play works."
            }));
        compare(statusOf(screen), "Board is not connected. Touch play works.");
        const button = H.find(screen, "button-board");
        compare(button.label, "Connect board");
        mouseClick(button);
        compare(screen.backend.commands, [
                {
                    "cmd": "connectBoard"
                }
            ]);
    }

    // Spec scenario "Board connecting"
    function test_board_connecting() {
        const screen = makeScreen(H.state({
                "board": "connecting",
                "status": "Connecting to the board…"
            }));
        compare(statusOf(screen), "Connecting to the board…");
        compare(H.find(screen, "button-board").label, "Disconnect board");
    }

    function test_connected_board_offers_to_disconnect() {
        const screen = makeScreen(H.state({
                "board": "connected"
            }));
        const button = H.find(screen, "button-board");
        compare(button.label, "Disconnect board");
        mouseClick(button);
        compare(screen.backend.commands, [
                {
                    "cmd": "disconnectBoard"
                }
            ]);
    }

    // Spec scenario "Waiting for the user's board move"
    function test_waiting_for_the_users_board_move() {
        const screen = makeScreen(H.state({
                "board": "connected",
                "boardWait": "makeMove",
                "status": "Make Stockfish's move on the board"
            }));
        compare(statusOf(screen), "Make Stockfish's move on the board");
    }

    // Spec scenario "Board differs"
    function test_board_differs() {
        const text = "Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.";
        const screen = makeScreen(H.state({
                "board": "connected",
                "boardWait": "mismatch",
                "mismatchSquares": ["e4", "d5"],
                "status": text
            }));
        compare(statusOf(screen), text);
        // The longest status text fits the status area (two lines of 34 px in the status area).
        const line = H.find(screen, "statusLine");
        verify(line.contentHeight <= line.height, line.contentHeight + " > " + line.height);
        verify(line.contentWidth <= line.width);
    }

    // Spec scenario "Game over texts"
    function test_game_over_texts() {
        const texts = ["Checkmate — you win.", "Checkmate — Stockfish wins.", "Stalemate — draw.", "Draw — threefold repetition.", "Draw — 50-move rule.", "Draw — insufficient material.", "You resigned — Stockfish wins."];
        const screen = makeScreen(H.state({}));
        for (const text of texts) {
            screen.backend.state = H.state({
                    "status": text,
                    "legalMoves": [],
                    "gameInProgress": false,
                    "moves": ["e4", "e5"]
                });
            compare(statusOf(screen), text);
        }
        // The game is over: nothing can be moved or resigned.
        mouseClick(H.find(screen, "square-e2"));
        compare(H.find(screen, "board").selected, "");
        mouseClick(H.find(screen, "button-resign"));
        verify(!H.find(screen, "confirmResign").visible);
    }

    // Spec scenario "Damaged save texts"
    function test_damaged_save_texts() {
        for (const text of ["The saved game could not be read. Started the previous save.", "The saved game could not be read. Started a new game."]) {
            const screen = makeScreen(H.state({
                    "status": text
                }));
            compare(statusOf(screen), text);
        }
    }

    // Spec scenario "New game choices"
    function test_new_game_choices() {
        const screen = makeScreen(H.state({}));
        const dialog = H.find(screen, "newGameDialog");
        verify(!dialog.visible);
        mouseClick(H.find(screen, "button-newGame"));
        verify(dialog.visible);
        // The choices are there, as touch targets, with the exact labels.
        const labels = {
            "choice-white": "Play as White",
            "choice-black": "Play as Black",
            "level-Gentle": "Gentle",
            "level-Easy": "Easy",
            "level-Normal": "Normal",
            "level-Strong": "Strong",
            "level-Max": "Max"
        };
        for (const name in labels) {
            const b = H.find(dialog, name);
            verify(b !== null, name);
            verify(b.visible, name);
            compare(b.label, labels[name]);
            verify(b.width >= 120 && b.height >= 100, name);
        }
        // Nothing changes until one of each is chosen and confirmed.
        const start = H.find(dialog, "newGameStart");
        verify(!start.active);
        mouseClick(start);
        mouseClick(H.find(dialog, "choice-black"));
        verify(!start.active, "a colour alone is not enough");
        mouseClick(start);
        compare(screen.backend.commands.length, 0);
        verify(dialog.visible);
        mouseClick(H.find(dialog, "level-Gentle"));
        verify(start.active);
        compare(screen.backend.commands.length, 0);
        // The choice can be changed before confirming.
        mouseClick(H.find(dialog, "choice-white"));
        mouseClick(H.find(dialog, "level-Strong"));
        mouseClick(start);
        compare(screen.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "white",
                    "strength": 16
                }
            ]);
        verify(!dialog.visible);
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
            const screen = makeScreen(H.state({}));
            mouseClick(H.find(screen, "button-newGame"));
            const dialog = H.find(screen, "newGameDialog");
            mouseClick(H.find(dialog, "choice-black"));
            mouseClick(H.find(dialog, "level-" + label));
            mouseClick(H.find(dialog, "newGameStart"));
            compare(screen.backend.commands[0], {
                    "cmd": "newGame",
                    "colour": "black",
                    "strength": expected[label]
                });
        }
    }

    function test_cancelling_the_new_game_choices_sends_nothing_and_starts_clean_next_time() {
        const screen = makeScreen(H.state({}));
        const dialog = H.find(screen, "newGameDialog");
        mouseClick(H.find(screen, "button-newGame"));
        mouseClick(H.find(dialog, "choice-black"));
        mouseClick(H.find(dialog, "level-Max"));
        mouseClick(H.find(dialog, "newGameCancel"));
        verify(!dialog.visible);
        compare(screen.backend.commands.length, 0);
        mouseClick(H.find(screen, "button-newGame"));
        compare(dialog.colour, "");
        compare(dialog.strength, 0);
    }

    function test_the_move_list_shows_the_moves_numbered() {
        const screen = makeScreen(H.state({
                "moves": ["e4", "e5", "Nf3"]
            }));
        compare(H.find(screen, "move-1").text, "1. e4 e5");
        compare(H.find(screen, "move-2").text, "2. Nf3 ");
        screen.backend.state = H.state({
                "moves": ["e4"]
            });
        compare(H.find(screen, "move-1").text, "1. e4 ");
        compare(H.find(screen, "move-2"), null);
    }

    // The notice (a failed save) is shown with any status, such as the game-over text.
    function test_a_notice_is_shown_beside_the_status() {
        const screen = makeScreen(H.state({
                "status": "Checkmate — you win.",
                "notice": "The game could not be saved. Play continues.",
                "gameInProgress": false
            }));
        const status = H.find(screen, "statusLine");
        const notice = H.find(screen, "noticeLine");
        compare(status.text, "Checkmate — you win.");
        verify(notice.visible);
        compare(notice.text, "The game could not be saved. Play continues.");
        // The notice has its own strip under the status.
        compare(notice.y, status.y + status.height);
        compare(notice.height, 44);
        verify(notice.contentWidth <= notice.width);
        // Without a notice it goes away.
        screen.backend.state = H.state({
                "status": "Checkmate — you win."
            });
        verify(!notice.visible);
    }

    // Both notices at once: `<save>  ·  <usb>`. It fits the strip on one line, whole.
    function test_the_two_notices_joined_fit_the_strip() {
        const joined = "The game could not be saved. Play continues.  ·  The USB port could not be switched.";
        const screen = makeScreen(H.state({
                "status": "Board is not connected. Touch play works.",
                "notice": joined
            }));
        const notice = H.find(screen, "noticeLine");
        verify(notice.visible);
        compare(notice.text, joined);
        verify(!notice.truncated, "both parts are fully visible");
        verify(notice.contentWidth <= notice.width);
        compare(notice.height, 44);
    }

    function test_the_longest_status_and_a_notice_both_fit() {
        // The longest status the backend can send (eight squares), with a notice: the instruction at
        // the end of the status is still there, whole.
        const text = "Board and game do not match: a1, b1, c1, d1, e1, f1, g1, h1. Move the pieces to match, or play on the screen.";
        const screen = makeScreen(H.state({
                "status": text,
                "notice": "The game could not be saved. Play continues."
            }));
        const status = H.find(screen, "statusLine");
        compare(status.text, text);
        verify(!status.truncated, "the status must not be elided: Move the pieces to match…");
        verify(status.contentHeight <= status.height, status.contentHeight + " > " + status.height);
        const notice = H.find(screen, "noticeLine");
        verify(notice.visible);
        verify(notice.y >= status.y + status.contentHeight, "the notice starts under the status text");
    }

    // Spec scenario "Opponent line": the first line, whatever the status and the notice are.
    function test_opponent_line() {
        const screen = makeScreen(H.state({
                "opponent": "Stockfish · Strong · You play Black",
                "userColour": "black",
                "status": "Stockfish is thinking…",
                "notice": "Board is not connected. Touch play works."
            }));
        const line = H.find(screen, "opponentLine");
        compare(line.text, "Stockfish · Strong · You play Black");
        verify(line.visible);
        verify(!line.truncated);
        compare(line.y, 0);
        screen.backend.state = H.state({
                "opponent": "Stockfish · Gentle · You play White",
                "status": "Checkmate — you win.",
                "gameOver": true
            });
        compare(line.text, "Stockfish · Gentle · You play White");
    }

    // Spec scenario "The user's turn by touch": the largest text of the header.
    function test_the_status_is_the_largest_text() {
        const screen = makeScreen(H.state({
                "opponent": "Stockfish · Normal · You play White",
                "status": "Your move",
                "notice": "Board is not connected. Touch play works."
            }));
        const status = H.find(screen, "statusLine");
        compare(status.text, "Your move");
        compare(status.font.pixelSize, 48);
        verify(status.font.pixelSize > H.find(screen, "opponentLine").font.pixelSize);
        verify(status.font.pixelSize > H.find(screen, "noticeLine").font.pixelSize);
    }

    // Spec scenario "The longest texts fit": all three lines whole, no overlap.
    function test_the_longest_texts_fit_all_three_lines() {
        const text = "Board and game do not match: a1, b1, c1, d1, e1, f1, g1, h1. Move the pieces to match, or play on the screen.";
        const screen = makeScreen(H.state({
                "opponent": "Stockfish · Strong · You play Black",
                "status": text,
                "notice": "The game could not be saved. Play continues.  ·  The USB port could not be switched."
            }));
        const opponent = H.find(screen, "opponentLine");
        const status = H.find(screen, "statusLine");
        const notice = H.find(screen, "noticeLine");
        verify(!opponent.truncated);
        verify(!status.truncated, "status elided");
        verify(!notice.truncated, "notice elided");
        verify(status.font.pixelSize >= 34);
        verify(status.contentHeight <= status.height, status.contentHeight + " > " + status.height);
        verify(notice.contentWidth <= notice.width);
        verify(opponent.y + opponent.height <= status.y);
        verify(status.y + status.height <= notice.y);
        verify(notice.y + notice.height <= H.find(screen, "board").y);
    }
}
