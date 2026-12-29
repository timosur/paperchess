pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Touch"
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

    readonly property string promotionFen: "8/P6k/8/8/8/8/8/K7 w - - 0 1"
    readonly property var promotionMoves: ["a7a8q", "a7a8r", "a7a8b", "a7a8n", "a1a2", "a1b1", "a1b2"]

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    function tap(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null, name);
        verify(item.visible, name + " is not visible");
        mouseClick(item);
    }

    // Spec scenario "A move by touch"
    function test_a_legal_tap_move_is_played() {
        const screen = makeScreen(H.state({}));
        const board = H.find(screen, "board");
        // A square without a movable piece selects nothing.
        tap(screen, "square-e5");
        compare(board.selected, "");
        // The first tap selects the piece and shows where it can go.
        tap(screen, "square-e2");
        compare(board.selected, "e2");
        verify(H.find(screen, "square-e4").isTarget);
        verify(H.find(screen, "square-e3").isTarget);
        verify(!H.find(screen, "square-e5").isTarget);
        compare(screen.backend.commands.length, 0);
        // The second tap on a target sends the move.
        tap(screen, "square-e4");
        compare(screen.backend.commands.length, 1);
        compare(screen.backend.commands[0], {
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            });
        compare(board.selected, "");
    }

    function test_tapping_elsewhere_changes_or_drops_the_selection() {
        const screen = makeScreen(H.state({}));
        const board = H.find(screen, "board");
        tap(screen, "square-e2");
        tap(screen, "square-g1"); // another piece of the user: selected instead
        compare(board.selected, "g1");
        tap(screen, "square-g1"); // the same again: dropped
        compare(board.selected, "");
        tap(screen, "square-d2");
        tap(screen, "square-a5"); // not a target
        compare(board.selected, "");
        compare(screen.backend.commands.length, 0);
    }

    function test_a_flipped_board_plays_the_same_move() {
        const screen = makeScreen(H.state({
                "orientation": "black"
            }));
        tap(screen, "square-e2");
        tap(screen, "square-e4");
        compare(screen.backend.commands[0].from, "e2");
        compare(screen.backend.commands[0].to, "e4");
    }

    function test_nothing_can_be_moved_when_it_is_not_the_users_turn() {
        const screen = makeScreen(H.state({
                "legalMoves": [],
                "engine": "thinking"
            }));
        tap(screen, "square-e2");
        compare(H.find(screen, "board").selected, "");
        compare(screen.backend.commands.length, 0);
    }

    // Spec scenario "Promoting by touch"
    function test_promoting_by_touch_shows_four_choices_and_plays_the_chosen_one() {
        const screen = makeScreen(H.state({
                "fen": promotionFen,
                "legalMoves": promotionMoves
            }));
        const picker = H.find(screen, "promotionPicker");
        verify(!picker.visible);
        tap(screen, "square-a7");
        tap(screen, "square-a8");
        // The move is not played before the choice is made.
        compare(screen.backend.commands.length, 0);
        verify(picker.visible);
        for (const p of ["q", "r", "b", "n"]) {
            const choice = H.find(picker, "promotion-" + p);
            verify(choice !== null, p);
            verify(choice.width >= 120 && choice.height >= 120, p);
        }
        mouseClick(H.find(picker, "promotion-n"));
        compare(screen.backend.commands.length, 1);
        compare(screen.backend.commands[0], {
                "cmd": "move",
                "from": "a7",
                "to": "a8",
                "promotion": "n"
            });
        verify(!picker.visible);
    }

    function test_each_promotion_choice_sends_its_piece() {
        for (const p of ["q", "r", "b", "n"]) {
            const screen = makeScreen(H.state({
                    "fen": promotionFen,
                    "legalMoves": promotionMoves
                }));
            tap(screen, "square-a7");
            tap(screen, "square-a8");
            mouseClick(H.find(H.find(screen, "promotionPicker"), "promotion-" + p));
            compare(screen.backend.commands[0].promotion, p);
        }
    }

    function test_the_picker_shows_the_users_colour() {
        const screen = makeScreen(H.state({
                "userColour": "black"
            }));
        const picker = H.find(screen, "promotionPicker");
        compare(picker.colour, "black");
    }

    // Spec scenario "Cancelling promotion"
    function test_cancelling_promotion_leaves_the_pawn_home() {
        const screen = makeScreen(H.state({
                "fen": promotionFen,
                "legalMoves": promotionMoves
            }));
        tap(screen, "square-a7");
        tap(screen, "square-a8");
        const picker = H.find(screen, "promotionPicker");
        verify(picker.visible);
        // A tap outside the four choices (the top left corner of the screen).
        mouseClick(H.find(picker, "promotionOutside"), 40, 40);
        verify(!picker.visible);
        compare(screen.backend.commands.length, 0);
        const board = H.find(screen, "board");
        compare(board.placement["a7"], "P");
        compare(board.placement["a8"], undefined);
        compare(board.selected, "");
    }

    // Spec scenario "Correcting the promotion on screen" (chessnut-air, the screen half)
    function test_correcting_a_queen_promotion_sends_promote() {
        const screen = makeScreen(H.state({
                "status": "Promoted to a queen — change it on the screen",
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                }
            }));
        const picker = H.find(screen, "correctionPicker");
        verify(picker.visible);
        compare(H.find(screen, "statusLine").text, "Promoted to a queen — change it on the screen");
        mouseClick(H.find(picker, "promotion-n"));
        compare(screen.backend.commands.length, 1);
        compare(screen.backend.commands[0], {
                "cmd": "promote",
                "piece": "n"
            });
        verify(!picker.visible);
        // The backend replaces the last move and the correction is gone.
        screen.backend.state = H.state({});
        verify(!picker.visible);
    }

    function test_dismissing_the_correction_keeps_the_queen_and_sends_nothing() {
        const screen = makeScreen(H.state({
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                }
            }));
        const picker = H.find(screen, "correctionPicker");
        verify(picker.visible);
        mouseClick(H.find(picker, "promotionOutside"), 40, 40);
        verify(!picker.visible);
        compare(screen.backend.commands.length, 0);
        // The same correction does not come back with the next state message...
        screen.backend.state = H.state({
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                },
                "status": "x"
            });
        verify(!picker.visible);
        // ...but a new one does.
        screen.backend.state = H.state({
                "promotionCorrection": {
                    "square": "a1",
                    "piece": "q"
                }
            });
        verify(picker.visible);
    }

    // Spec scenario "Resign confirmation"
    function test_resign_asks_first_and_changes_only_on_resign() {
        const screen = makeScreen(H.state({
                "gameInProgress": true,
                "moves": ["e4"]
            }));
        const dialog = H.find(screen, "confirmResign");
        verify(!dialog.visible);
        tap(screen, "button-resign");
        verify(dialog.visible);
        compare(H.find(dialog, "confirmQuestion").text, "Resign this game?");
        compare(H.find(dialog, "confirmYes").label, "Resign");
        compare(H.find(dialog, "confirmCancel").label, "Cancel");
        compare(screen.backend.commands.length, 0);
        mouseClick(H.find(dialog, "confirmCancel"));
        verify(!dialog.visible);
        compare(screen.backend.commands.length, 0);
        tap(screen, "button-resign");
        mouseClick(H.find(dialog, "confirmYes"));
        verify(!dialog.visible);
        compare(screen.backend.commands, [
                {
                    "cmd": "resign"
                }
            ]);
    }

    function test_resign_does_nothing_when_no_game_is_in_progress() {
        const screen = makeScreen(H.state({
                "gameInProgress": false
            }));
        tap(screen, "button-resign");
        verify(!H.find(screen, "confirmResign").visible);
        compare(screen.backend.commands.length, 0);
    }

    // Spec scenario "New game confirmation"
    function test_new_game_in_progress_asks_first() {
        const screen = makeScreen(H.state({
                "gameInProgress": true,
                "moves": ["e4"]
            }));
        const confirm = H.find(screen, "confirmNewGame");
        const choices = H.find(screen, "newGameDialog");
        tap(screen, "button-newGame");
        verify(confirm.visible);
        verify(!choices.visible);
        compare(H.find(confirm, "confirmQuestion").text, "Start a new game? The current game will be lost.");
        compare(H.find(confirm, "confirmYes").label, "New game");
        compare(H.find(confirm, "confirmCancel").label, "Cancel");
        // Cancel: nothing changes.
        mouseClick(H.find(confirm, "confirmCancel"));
        verify(!confirm.visible);
        verify(!choices.visible);
        compare(screen.backend.commands.length, 0);
        // Confirm: the choices open; still nothing is sent.
        tap(screen, "button-newGame");
        mouseClick(H.find(confirm, "confirmYes"));
        verify(!confirm.visible);
        verify(choices.visible);
        compare(screen.backend.commands.length, 0);
    }

    function test_new_game_without_a_game_goes_straight_to_the_choices() {
        const screen = makeScreen(H.state({}));
        tap(screen, "button-newGame");
        verify(!H.find(screen, "confirmNewGame").visible);
        verify(H.find(screen, "newGameDialog").visible);
    }

    function test_take_back_and_flip_send_their_commands() {
        const screen = makeScreen(H.state({}));
        tap(screen, "button-takeBack");
        tap(screen, "button-flip");
        compare(screen.backend.commands, [
                {
                    "cmd": "takeBack"
                },
                {
                    "cmd": "flip"
                }
            ]);
    }

    // Review G1: a dismissed correction is offered again when it comes back after a state without one.
    function test_a_dismissed_correction_comes_back_after_a_state_without_it() {
        const correction = {
            "square": "e8",
            "piece": "q"
        };
        const screen = makeScreen(H.state({
                "promotionCorrection": correction
            }));
        const picker = H.find(screen, "correctionPicker");
        verify(picker.visible);
        mouseClick(H.find(picker, "promotionOutside"), 40, 40);
        verify(!picker.visible);
        screen.backend.state = H.state({});
        verify(!picker.visible);
        screen.backend.state = H.state({
                "promotionCorrection": {
                    "square": "e8",
                    "piece": "q"
                }
            });
        verify(picker.visible, "the identical correction must be offered again");
    }

    // Review G6: an open promotion picker closes when the position or the legal moves change.
    function test_the_promotion_picker_closes_when_the_position_changes() {
        const screen = makeScreen(H.state({
                "fen": promotionFen,
                "legalMoves": promotionMoves
            }));
        const picker = H.find(screen, "promotionPicker");
        tap(screen, "square-a7");
        tap(screen, "square-a8");
        verify(picker.visible);
        screen.backend.state = H.state({
                "fen": promotionFen,
                "legalMoves": []
            });
        verify(!picker.visible);
        compare(screen.backend.commands.length, 0);
        // And for a new position with the same moves.
        screen.backend.state = H.state({
                "fen": promotionFen,
                "legalMoves": promotionMoves
            });
        tap(screen, "square-a7");
        tap(screen, "square-a8");
        verify(picker.visible);
        screen.backend.state = H.state({
                "fen": "8/P6k/8/8/8/8/8/1K6 w - - 0 1",
                "legalMoves": promotionMoves
            });
        verify(!picker.visible);
    }
}
