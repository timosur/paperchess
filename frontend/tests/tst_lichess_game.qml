pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// Task 6.4: the Lichess game screen (design decision 14) at 1404×1872. How the e-ink refresh
// really behaves is a manual check; here the dirty set is the model of what is redrawn.
TestCase {
    id: testCase

    name: "LichessGame"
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

        LichessGameScreenWithHeader {}
    }

    Component {
        id: backendComponent

        Backend {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function make(info, overrides) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = H.gameState(info || {}, overrides);
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
        verify(screen !== null, "LichessGameScreen did not load");
        return screen;
    }

    function box(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null, name);
        return [item.x, item.y, item.width, item.height];
    }

    function overlap(a, b) {
        return !(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y);
    }

    readonly property var everything: ["statusLine", "noticeLine", "barTop", "gameBoard", "barBottom", "infoStrip", "game-draw-accept", "game-draw-decline", "game-signin", "game-resign", "game-abort", "game-draw", "game-flip", "game-board", "game-yes", "game-no", "backButton"]

    // The visible named parts stay on the screen, do not overlap, and do not cut their text.
    function checkLayout(screen) {
        const shown = [];
        for (const name of testCase.everything) {
            const part = H.find(screen, name);
            verify(part !== null, name);
            if (!part.visible)
                continue;
            verify(part.x >= 0 && part.y >= 0 && part.x + part.width <= 1404 && part.y + part.height <= 1872, name + " is off the screen");
            shown.push([name, part]);
        }
        for (let i = 0; i < shown.length; i++) {
            for (let j = i + 1; j < shown.length; j++)
                verify(!overlap(shown[i][1], shown[j][1]), shown[i][0] + " overlaps " + shown[j][0]);
        }
        for (const [name, part] of shown) {
            if (part.hasOwnProperty("contentHeight"))
                verify(part.contentHeight <= part.height + 0.5, name + " is cut off");
            const text = part.children.find(c => c.hasOwnProperty("truncated"));
            if (text !== undefined)
                verify(text.contentHeight <= text.height + 0.5, name + " label is cut off");
        }
        return shown.map(s => s[0]);
    }

    // game-screen: Layout
    function test_layout_follows_the_design_at_1404x1872() {
        const screen = make();
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        compare(box(screen, "barTop"), [0, 148, 1404, 96]);
        compare(H.find(H.find(screen, "barTop"), "barClock").x, 1020);
        compare(H.find(H.find(screen, "barTop"), "barClock").width, 360);
        compare(box(screen, "gameBoard"), [62, 244, 1280, 1280]);
        compare(box(screen, "barBottom"), [0, 1524, 1404, 96]);
        compare(H.find(H.find(screen, "barBottom"), "barClock").x, 1020);
        compare(box(screen, "infoStrip"), [24, 1620, 1356, 100]);
        // Four buttons of 330 px with gaps of 12 px.
        compare(box(screen, "game-resign"), [24, 1720, 330, 152]);
        compare(box(screen, "game-draw"), [366, 1720, 330, 152]);
        compare(box(screen, "game-flip"), [708, 1720, 330, 152]);
        compare(box(screen, "game-board"), [1050, 1720, 330, 152]);
        // The board has 162 px squares and no move list is drawn.
        const board = H.find(screen, "gameBoard");
        compare(board.size, 1280);
        compare(board.squareSize, 160);
        compare(H.find(screen, "square-e2").width, 160);
        compare(H.find(screen, "square-e2").height, 160);
        verify(H.find(screen, "moveList") === null, "no MoveList");
        const shown = checkLayout(screen);
        compare(shown, ["statusLine", "barTop", "gameBoard", "barBottom", "infoStrip", "game-resign", "game-draw", "game-flip", "game-board", "backButton"]);
        compare(H.find(screen, "game-resign").label, "Resign");
        compare(H.find(screen, "game-draw").label, "Offer draw");
        compare(H.find(screen, "game-flip").label, "Flip board");
        compare(H.find(screen, "game-board").label, "Connect board");
        compare(H.find(H.find(screen, "barTop"), "barName").text, "Bob");
        compare(H.find(H.find(screen, "barTop"), "barRating").text, "1832");
        compare(H.find(H.find(screen, "barBottom"), "barName").text, "You");
        compare(H.find(H.find(screen, "barBottom"), "barRating").text, "1710");
        compare(H.find(screen, "infoStrip").text, "Rapid 10 + 5 · casual · 2. Nf3");
        compare(H.find(screen, "statusLine").text, "Your move.");
    }

    // game-screen-players 6.1: the buttons of the Lichess game carry their icons.
    function test_the_buttons_of_the_lichess_game_carry_icons() {
        const icons = {
            "game-resign": "resign.png",
            "game-draw": "draw.png",
            "game-flip": "flip.png",
            "game-board": "board.png"
        };
        const screen = make({}, {
            "boardAvailable": true
        });
        for (const name in icons) {
            const b = H.find(screen, name);
            verify(b.visible, name);
            compare(String(H.find(b, "buttonIcon").source).split("/").pop(), icons[name], name);
        }
        const early = make({
                "canAbort": true,
                "canResign": false
            });
        compare(String(H.find(H.find(early, "game-abort"), "buttonIcon").source).split("/").pop(), "abort.png");
        const over = make({
                "canDone": true
            });
        verify(H.find(over, "backButton").visible, "Back is drawn after the end");
        compare(H.find(over, "backButton").active, true);
    }

    // game-screen-players: the bars follow the board, with their clocks, after `Flip board`.
    function test_the_bars_swap_with_their_clocks_when_the_board_is_flipped() {
        const screen = make({
                "running": "own"
            });
        compare(H.find(H.find(screen, "barTop"), "barName").text, "Bob");
        compare(H.find(H.find(screen, "barBottom"), "barClockText").text, "10 min");
        screen.backend.state = H.gameState({
                "running": "own"
            }, {
                "orientation": "black"
            });
        compare(H.find(H.find(screen, "barTop"), "barName").text, "You");
        compare(H.find(H.find(screen, "barTop"), "barClockText").text, "10 min");
        compare(H.find(H.find(screen, "barTop"), "barClock").color.toString(), "#000000");
        compare(H.find(H.find(screen, "barBottom"), "barName").text, "Bob");
        compare(H.find(H.find(screen, "barBottom"), "barClockText").text, "9 min");
    }

    function test_abort_takes_the_place_of_resign_before_two_plies() {
        const screen = make({
                "canAbort": true,
                "canResign": false
            });
        verify(H.find(screen, "game-abort").visible);
        verify(!H.find(screen, "game-resign").visible);
        compare(box(screen, "game-abort"), [24, 1720, 330, 152]);
        compare(H.find(screen, "game-abort").label, "Abort");
    }

    function test_the_board_button_says_disconnect_when_connected_and_is_absent_without_a_board() {
        const screen = make({}, {
                "board": "connected"
            });
        compare(H.find(screen, "game-board").label, "Disconnect board");
        screen.backend.state = H.gameState({}, {
                "boardAvailable": false
            });
        verify(!H.find(screen, "game-board").visible);
    }

    function test_the_screen_shows_only_for_the_game_screen() {
        const screen = make({}, {
                "screen": "menu"
            });
        verify(!screen.visible);
        screen.backend.state = H.gameState({});
        verify(screen.visible);
    }

    // game-screen: all buttons are at least 120×100
    function test_all_buttons_are_at_least_120_by_100() {
        for (const info of [{}, {
                    "canAbort": true,
                    "canResign": false
                }, {
                    "opponentOffersDraw": true
                }, {
                    "signInAgain": true,
                    "canResign": false,
                    "canOfferDraw": false
                }, {
                    "canDone": true,
                    "canResign": false
                }]) {
            const screen = make(info);
            let seen = 0;
            for (const name of testCase.everything) {
                const part = H.find(screen, name);
                if (!name.startsWith("game-") || !part.visible)
                    continue;
                seen++;
                verify(part.width >= 120 && part.height >= 100, name + " is " + part.width + "×" + part.height + " in " + JSON.stringify(info));
            }
            verify(seen > 0 || info.canDone === true, "seen=" + seen);
            const asking = make(info.canAbort ? info : {});
            if (info.canAbort || info.canResign === undefined) {
                mouseClick(H.find(asking, info.canAbort ? "game-abort" : "game-resign"));
                for (const name of ["game-yes", "game-no"]) {
                    verify(H.find(asking, name).visible);
                    verify(H.find(asking, name).width >= 120 && H.find(asking, name).height >= 100, name);
                }
            }
        }
    }

    // game-screen: The running clock is inverted
    function test_the_running_clock_is_inverted() {
        const screen = make({
                "running": "own"
            });
        compare(H.find(H.find(screen, "barBottom"), "barClock").color.toString(), "#000000");
        compare(H.find(H.find(screen, "barBottom"), "barClockText").color.toString(), "#ffffff");
        compare(H.find(H.find(screen, "barTop"), "barClock").color.toString(), "#ffffff");
        compare(H.find(H.find(screen, "barTop"), "barClockText").color.toString(), "#000000");
        compare(H.find(H.find(screen, "barBottom"), "barClockText").text, "10 min");
        compare(H.find(H.find(screen, "barTop"), "barClockText").text, "9 min");
        screen.backend.state = H.gameState({
                "running": "opponent"
            });
        compare(H.find(H.find(screen, "barBottom"), "barClock").color.toString(), "#ffffff");
        compare(H.find(H.find(screen, "barTop"), "barClock").color.toString(), "#000000");
        compare(H.find(H.find(screen, "barTop"), "barClockText").color.toString(), "#ffffff");
        // Nobody runs (before two plies, or after the end): both plain.
        screen.backend.state = H.gameState({
                "running": null
            });
        compare(H.find(H.find(screen, "barBottom"), "barClock").color.toString(), "#ffffff");
        compare(H.find(H.find(screen, "barTop"), "barClock").color.toString(), "#ffffff");
    }

    // game-screen: Only changed areas refresh
    function test_only_the_changed_areas_refresh() {
        const screen = make();
        const quiet = {
            "squares": [],
            "status": false,
            "notice": false,
            "bars": {
                "top": false,
                "bottom": false
            },
            "clocks": {
                "top": false,
                "bottom": false
            },
            "infoStrip": false,
            "buttons": false,
            "back": false
        };
        // The first state: everything, Back's rectangle included.
        compare(screen.dirty.squares.length, 64);
        compare(screen.dirty.back, true);
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": true
            });
        // The same message again: nothing.
        screen.backend.state = H.gameState({});
        compare(screen.dirty, quiet);
        // A new status line only.
        screen.backend.state = H.gameState({}, {
                "status": "Waiting for Bob…"
            });
        compare(screen.dirty, Object.assign({}, quiet, {
                "status": true
            }));
        // A move: two squares, the status, the info strip and the clock inversion of both boxes.
        screen.backend.state = H.gameState({
                "running": "opponent",
                "info": "Rapid 10 + 5 · casual · 3. Nf3"
            }, {
                "fen": "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                },
                "status": "Waiting for Bob…"
            });
        compare(screen.dirty.squares.slice().sort(), ["e2", "e4"]);
        compare(screen.dirty.infoStrip, true);
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": true
            });
        compare(screen.dirty.buttons, false);
        compare(screen.dirty.bars.top, false);
        compare(screen.dirty.bars.bottom, false);
        // A flipped board redraws every square.
        screen.backend.state = H.gameState({
                "running": "opponent",
                "info": "Rapid 10 + 5 · casual · 3. Nf3"
            }, {
                "orientation": "black",
                "fen": "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
                "lastMove": {
                    "from": "e2",
                    "to": "e4"
                },
                "status": "Waiting for Bob…"
            });
        compare(screen.dirty.squares.length, 64);
    }

    // menu-navigation 6.1 / review N12: when the game ends, Back's own rectangle is marked and
    // no full-board redraw comes from it.
    function test_backs_rectangle_is_marked_when_the_game_ends() {
        const screen = make({}, { "back": "inactive" });
        screen.backend.state = H.gameState({}, { "back": "inactive" });
        compare(screen.dirty.back, false, "nothing while the game runs");
        screen.backend.state = H.gameState({ "canDone": true }, {
                "back": "active",
                "status": "Checkmate — Bob wins."
            });
        verify(screen.dirty.back, "Back's rectangle is marked");
        verify(screen.dirty.squares.length < 64, "no full redraw from Back");
    }

    // lichess-game: Only the changed box refreshes
    function test_only_the_clock_box_whose_text_changed_refreshes() {
        const screen = make();
        screen.backend.state = H.gameState({
                "clocks": {
                    "opponent": "9 min",
                    "own": "9 min"
                }
            });
        compare(screen.dirty.clocks, {
                "top": false,
                "bottom": true
            });
        compare(screen.dirty.squares, []);
        compare(screen.dirty.status, false);
        compare(screen.dirty.infoStrip, false);
        compare(screen.dirty.buttons, false);
        // The other box changes only when its own text does.
        screen.backend.state = H.gameState({
                "clocks": {
                    "opponent": "8 min",
                    "own": "9 min"
                }
            });
        compare(screen.dirty.clocks, {
                "top": true,
                "bottom": false
            });
        // A tick of the running side alone: the same text again changes nothing.
        screen.backend.state = H.gameState({
                "clocks": {
                    "opponent": "8 min",
                    "own": "9 min"
                }
            });
        compare(screen.dirty.clocks, {
                "top": false,
                "bottom": false
            });
    }

    // game-screen: Resign confirm view
    function test_resign_asks_in_place_and_yes_sends_resign() {
        const screen = make();
        const fen = H.find(screen, "gameBoard").fen;
        mouseClick(H.find(screen, "game-resign"));
        verify(H.find(screen, "game-yes").visible);
        verify(H.find(screen, "game-no").visible);
        compare(H.find(screen, "game-yes").label, "Yes, resign");
        compare(H.find(screen, "game-no").label, "No");
        compare(box(screen, "game-yes"), [24, 1720, 672, 152]);
        compare(box(screen, "game-no"), [708, 1720, 672, 152]);
        compare(H.find(screen, "infoStrip").text, "Resign this game?");
        compare(H.find(screen, "infoStrip").font.pixelSize, 44);
        // The row of four is gone; the board and the clocks stay.
        for (const name of ["game-resign", "game-abort", "game-draw", "game-flip", "game-board"])
            verify(!H.find(screen, name).visible, name);
        verify(H.find(screen, "gameBoard").visible);
        verify(H.find(H.find(screen, "barBottom"), "barClock").visible && H.find(H.find(screen, "barTop"), "barClock").visible);
        compare(H.find(screen, "gameBoard").fen, fen);
        // The refresh area: the info strip and the row of buttons only.
        compare(screen.dirty.infoStrip, true);
        compare(screen.dirty.buttons, true);
        compare(screen.dirty.squares, []);
        compare(screen.dirty.clocks, {
                "top": false,
                "bottom": false
            });
        compare(screen.backend.commands, []);
        checkLayout(screen);
        mouseClick(H.find(screen, "game-yes"));
        compare(screen.backend.commands, [{
                "cmd": "resign"
            }]);
        verify(!H.find(screen, "game-yes").visible);
    }

    function test_no_closes_the_question_and_sends_nothing() {
        const screen = make();
        mouseClick(H.find(screen, "game-resign"));
        mouseClick(H.find(screen, "game-no"));
        verify(!H.find(screen, "game-yes").visible);
        verify(H.find(screen, "game-resign").visible);
        compare(H.find(screen, "infoStrip").text, "Rapid 10 + 5 · casual · 2. Nf3");
        compare(screen.backend.commands, []);
    }

    function test_abort_asks_in_place_and_yes_sends_abort() {
        const screen = make({
                "canAbort": true,
                "canResign": false
            });
        mouseClick(H.find(screen, "game-abort"));
        compare(H.find(screen, "game-yes").label, "Yes, abort");
        compare(H.find(screen, "infoStrip").text, "Abort this game?");
        mouseClick(H.find(screen, "game-yes"));
        compare(screen.backend.commands, [{
                "cmd": "abort"
            }]);
    }

    // game-screen: The game ends while asking
    function test_a_game_that_ends_while_asking_closes_the_question() {
        const screen = make();
        mouseClick(H.find(screen, "game-resign"));
        verify(H.find(screen, "game-yes").visible);
        screen.backend.state = H.gameState({
                "canResign": false,
                "canOfferDraw": false,
                "canDone": true,
                "running": null,
                "info": "Rapid 10 + 5 · casual · 2. Nf3"
            }, {
                "status": "Checkmate — Bob wins."
            });
        verify(!H.find(screen, "game-yes").visible);
        verify(!H.find(screen, "game-no").visible);
        compare(H.find(screen, "infoStrip").text, "Rapid 10 + 5 · casual · 2. Nf3");
        verify(H.find(screen, "backButton").visible);
        // The refresh of that message holds the strip and the buttons, though the question went.
        compare(screen.dirty.infoStrip, true);
        compare(screen.dirty.buttons, true);
        // And the question does not come back with the next game.
        screen.backend.state = H.gameState({});
        verify(!H.find(screen, "game-yes").visible);
        verify(H.find(screen, "game-resign").visible);
    }

    function test_a_confirm_stays_while_only_the_clocks_move() {
        const screen = make();
        mouseClick(H.find(screen, "game-resign"));
        screen.backend.state = H.gameState({
                "clocks": {
                    "opponent": "9 min",
                    "own": "9 min"
                }
            });
        verify(H.find(screen, "game-yes").visible);
        compare(H.find(H.find(screen, "barBottom"), "barClockText").text, "9 min");
        compare(screen.dirty.clocks, {
                "top": false,
                "bottom": true
            });
        compare(screen.dirty.infoStrip, false);
        compare(screen.dirty.buttons, false);
    }

    // game-screen: the draw-offer buttons
    function test_the_opponents_draw_offer_has_two_buttons_of_672_by_100() {
        const screen = make({
                "opponentOffersDraw": true,
                "canOfferDraw": false,
                "info": "Bob offers a draw."
            }, {
                "notice": "Bob offers a draw."
            });
        compare(box(screen, "game-draw-accept"), [24, 1620, 672, 100]);
        compare(box(screen, "game-draw-decline"), [708, 1620, 672, 100]);
        compare(H.find(screen, "game-draw-accept").label, "Accept draw");
        compare(H.find(screen, "game-draw-decline").label, "Decline");
        compare(H.find(screen, "noticeLine").text, "Bob offers a draw.", "the offer is in the header notice");
        verify(!H.find(screen, "infoStrip").visible);
        checkLayout(screen);
        mouseClick(H.find(screen, "game-draw-accept"));
        mouseClick(H.find(screen, "game-draw-decline"));
        compare(screen.backend.commands, [{
                "cmd": "drawAccept"
            }, {
                "cmd": "drawDecline"
            }]);
        // Gone with the offer.
        screen.backend.state = H.gameState({});
        verify(!H.find(screen, "game-draw-accept").visible);
        verify(H.find(screen, "infoStrip").visible);
        compare(H.find(screen, "noticeLine").text, "");
    }

    function test_offer_draw_and_flip_send_their_commands_and_an_own_offer_greys_the_button() {
        const screen = make();
        mouseClick(H.find(screen, "game-draw"));
        mouseClick(H.find(screen, "game-flip"));
        compare(screen.backend.commands, [{
                "cmd": "drawOffer"
            }, {
                "cmd": "flip"
            }]);
        screen.backend.state = H.gameState({
                "canOfferDraw": false,
                "drawOffered": true,
                "info": "Draw offered."
            });
        verify(!H.find(screen, "game-draw").active);
        compare(H.find(screen, "infoStrip").text, "Draw offered.");
    }

    // After the end the row is replaced and the header's Back leaves for New game.
    function test_after_the_end_the_result_is_in_the_status_and_back_replaces_done() {
        const screen = make({
                "canResign": false,
                "canOfferDraw": false,
                "canDone": true,
                "running": null
            }, {
                "status": "Checkmate — you win.",
                "gameOver": true
            });
        compare(H.find(screen, "statusLine").text, "Checkmate — you win.");
        compare(box(screen, "backButton"), [24, 12, 200, 121]);
        compare(H.find(screen, "backButton").label, "Back");
        for (const name of ["game-resign", "game-abort", "game-draw", "game-flip", "game-board"])
            verify(!H.find(screen, name).visible, name);
        checkLayout(screen);
        mouseClick(H.find(screen, "backButton"));
        compare(screen.backend.commands, [{
                "cmd": "back"
            }]);
    }

    // A game the app cannot play: no players, only the text; Back leaves.
    function test_a_game_that_cannot_be_played_has_done_and_no_game() {
        const screen = make({
                "opponent": "",
                "own": "",
                "clocks": {
                    "opponent": "",
                    "own": ""
                },
                "running": null,
                "info": "This Lichess game cannot be played here. Open it on lichess.org.",
                "canAbort": false,
                "canResign": false,
                "canOfferDraw": false,
                "canDone": true
            }, {
                "status": "This Lichess game cannot be played here. Open it on lichess.org."
            });
        verify(H.find(screen, "backButton").visible);
        verify(!H.find(screen, "game-resign").visible);
        compare(H.find(H.find(screen, "barTop"), "barName").text, "Opponent");
        compare(H.find(H.find(screen, "barBottom"), "barClockText").text, "");
        mouseClick(H.find(screen, "backButton"));
        compare(screen.backend.commands, [{
                "cmd": "back"
            }]);
        checkLayout(screen);
    }

    function test_a_game_without_a_lichess_object_shows_an_empty_board_and_no_buttons_that_act() {
        const screen = make(null, {
                "lichess": null,
                "status": "Resuming your Lichess game…"
            });
        compare(H.find(screen, "statusLine").text, "Resuming your Lichess game…");
        verify(!H.find(screen, "game-resign").active);
        verify(!H.find(screen, "game-draw").active);
        verify(H.find(screen, "backButton").active, "Back is active on a game screen without a game");
    }

    function test_sign_in_again_is_in_the_info_strip_and_sends_sign_in() {
        const screen = make({
                "signInAgain": true,
                "canResign": false,
                "canOfferDraw": false
            }, {
                "status": "Your Lichess sign-in is no longer valid."
            });
        compare(box(screen, "game-signin"), [708, 1620, 672, 100]);
        compare(H.find(screen, "game-signin").label, "Sign in again");
        checkLayout(screen);
        mouseClick(H.find(screen, "game-signin"));
        compare(screen.backend.commands, [{
                "cmd": "signIn"
            }]);
    }

    function test_a_tap_on_the_board_sends_a_move() {
        const screen = make();
        mouseClick(H.find(screen, "square-e2"));
        mouseClick(H.find(screen, "square-e4"));
        compare(screen.backend.commands, [{
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            }]);
    }

    // ---- State.js: untrusted values ----

    function test_hostile_game_values_are_cut_to_known_shapes() {
        const backend = createTemporaryObject(backendComponent, testCase);
        const loader = backend.children[0];
        const lots = "x".repeat(5000);
        loader.messageReceived(2, JSON.stringify(H.state({
                    "screen": "game",
                    "lichess": {
                        "opponent": lots,
                        "own": 7,
                        "clocks": {
                            "opponent": lots,
                            "own": {
                                "a": 1
                            }
                        },
                        "running": "both",
                        "info": lots,
                        "canAbort": "yes",
                        "canResign": 1,
                        "canOfferDraw": null,
                        "canDone": "true",
                        "signInAgain": [true]
                    }
                })));
        const l = backend.state.lichess;
        verify(l.opponent.length <= 80);
        compare(l.own, "");
        verify(l.clocks.opponent.length <= 12);
        compare(l.clocks.own, "");
        compare(l.running, null);
        verify(l.info.length <= 300);
        for (const flag of ["canAbort", "canResign", "canOfferDraw", "canDone", "signInAgain"])
            compare(l[flag], false, flag);
        // A string where the object `clocks` should be.
        loader.messageReceived(2, JSON.stringify(H.state({
                    "screen": "game",
                    "lichess": {
                        "clocks": "10 min",
                        "running": "own"
                    }
                })));
        compare(backend.state.lichess.clocks, {
                "opponent": "",
                "own": ""
            });
        compare(backend.state.lichess.running, "own");
    }

    function test_a_pawn_resting_on_the_last_rank_of_the_board_shows_the_picker_that_sends_the_move() {
        const screen = make({
                "promotion": {
                    "from": "e7",
                    "to": "e8"
                }
            }, {
                "status": "Promotion: put the new piece on the board, or pick it on the screen."
            });
        const picker = H.find(screen, "gamePromotionPicker");
        verify(picker.visible);
        compare(H.find(screen, "statusLine").text, "Promotion: put the new piece on the board, or pick it on the screen.");
        picker.chosen("r");
        compare(screen.backend.commands, [{
                "cmd": "move",
                "from": "e7",
                "to": "e8",
                "promotion": "r"
            }]);
        // The piece was put down on the board: the state has no promotion any more, the picker goes.
        screen.backend.state = H.gameState(H.gameInfo({}), {});
        verify(!picker.visible);
    }

    function test_a_hostile_promotion_value_is_dropped() {
        const backend = createTemporaryObject(backendComponent, testCase);
        const loader = backend.children[0];
        for (const bad of ["e7e8", {
                "from": "e9",
                "to": "e8"
            }, {
                "from": 7,
                "to": "e8"
            }, [1]]) {
            loader.messageReceived(2, JSON.stringify(H.state({
                        "screen": "game",
                        "lichess": {
                            "clocks": {},
                            "promotion": bad
                        }
                    })));
            compare(backend.state.lichess.promotion, null);
        }
    }

    // The real Backend makes new arrays with every message, so a clock tick looks like a change of
    // `legalMoves` to a binding that compares identity (the FakeBackend keeps the same array).
    function realScreen(info, overrides) {
        const backend = createTemporaryObject(backendComponent, testCase);
        const loader = backend.children[0];
        loader.messageReceived(2, JSON.stringify(H.gameState(info || {}, overrides)));
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": backend
            });
        verify(screen !== null);
        return [screen, loader];
    }

    function tick(loader, info, overrides) {
        loader.messageReceived(2, JSON.stringify(H.gameState(info, overrides)));
    }

    function test_a_clock_tick_keeps_the_selected_piece() {
        const [screen, loader] = realScreen();
        const board = H.find(screen, "gameBoard");
        mouseClick(H.find(screen, "square-e2"));
        compare(board.selected, "e2");
        tick(loader, {
                "clocks": {
                    "opponent": "9 min",
                    "own": "9 min 59 s"
                }
            });
        compare(board.selected, "e2");
        // A change of what may be played does clear it.
        tick(loader, {}, {
                "legalMoves": ["g1f3"]
            });
        compare(board.selected, "");
    }

    function test_a_clock_tick_keeps_the_picker_that_was_opened_by_touch() {
        const [screen, loader] = realScreen();
        const picker = H.find(screen, "gamePromotionPicker");
        H.find(screen, "gameBoard").promotionNeeded("e7", "e8");
        verify(picker.visible);
        tick(loader, {
                "clocks": {
                    "opponent": "9 min",
                    "own": "9 min 58 s"
                }
            });
        verify(picker.visible);
    }

    function test_the_picker_for_a_pawn_on_the_last_rank_opens_and_stays_through_a_clock_tick() {
        const [screen, loader] = realScreen();
        const picker = H.find(screen, "gamePromotionPicker");
        verify(!picker.visible);
        tick(loader, {
                "promotion": {
                    "from": "e7",
                    "to": "e8"
                }
            });
        verify(picker.visible, "opened by the state");
        compare(picker.from, "e7");
        tick(loader, {
                "promotion": {
                    "from": "e7",
                    "to": "e8"
                },
                "clocks": {
                    "opponent": "9 min",
                    "own": "9 min 57 s"
                }
            });
        verify(picker.visible, "kept by a clock tick");
        tick(loader, {});
        verify(!picker.visible, "closed when the pawn is gone");
    }

    function test_main_shows_the_game_screen_for_the_game_screen_only() {
        const main = createTemporaryObject(mainComponent, testCase);
        const game = H.find(main, "gameBoard");
        verify(game !== null);
        verify(!game.visible);
        const backend = main.children.find(c => c.hasOwnProperty("typeState"));
        verify(backend !== undefined);
        backend.children[0].messageReceived(2, JSON.stringify(H.gameState({})));
        verify(H.find(main, "gameBoard").visible);
        verify(!H.find(main, "board").visible);
    }
}
