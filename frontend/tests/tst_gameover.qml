pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "GameOver"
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

    readonly property string mate: "Checkmate — Stockfish wins."

    function playing(overrides) {
        return H.state(Object.assign({
                "screen": "offline",
                "gameInProgress": true,
                "moves": ["f3", "e5", "g4", "Qh4#"]
            }, overrides));
    }

    function over(overrides) {
        return playing(Object.assign({
                "gameOver": true,
                "gameInProgress": false,
                "status": mate
            }, overrides));
    }

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
    }

    function panel(screen) {
        return H.find(screen, "gameOverPanel");
    }

    function tap(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null && item.visible, name);
        mouseClick(item);
    }

    // Spec scenario "Game over texts": the status line and the panel show the result
    function test_the_panel_opens_with_the_result_when_the_game_ends() {
        const screen = makeScreen(playing({}));
        verify(!panel(screen).visible);
        screen.backend.state = over({});
        verify(panel(screen).visible);
        compare(H.find(screen, "gameOverResult").text, mate);
        compare(H.find(screen, "statusLine").text, mate);
        compare(H.find(screen, "gameOverRematch").label, "Rematch");
        compare(H.find(screen, "gameOverLook").label, "Look at the board");
    }

    // The buttons are at least 120×100 px, and the panel lies on the board only
    function test_buttons_are_large_and_the_panel_covers_the_board_only() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        for (const name of ["gameOverRematch", "gameOverLook", "gameOverExport"]) {
            const b = H.find(screen, name);
            verify(b.width >= 120 && b.height >= 100, name);
        }
        const p = panel(screen);
        compare(p.y, 244);
        compare(p.x, 62);
        compare(p.width, 1280);
        compare(p.height, 1280);
        // The bars stay visible and uncovered.
        compare(H.find(screen, "barTop").y + 96, p.y);
        compare(H.find(screen, "barBottom").y, p.y + p.height);
    }


    // A strength that is valid but has no button (a hand-edited save) is kept by the rematch.
    function test_rematch_keeps_a_strength_without_a_button() {
        const screen = makeScreen(playing({
                "strength": 1400
            }));
        screen.backend.state = over({
                "userColour": "white",
                "strength": 1400
            });
        tap(screen, "gameOverRematch");
        compare(screen.backend.commands[0].strength, 1400);
    }

    // A state without a strength: the rematch asks for exactly 1800.
    function test_rematch_without_a_strength_sends_1800() {
        for (const none of [null, 0, undefined]) {
            const screen = makeScreen(playing({}));
            screen.backend.state = over({
                    "userColour": "white",
                    "strength": none
                });
            tap(screen, "gameOverRematch");
            compare(screen.backend.commands[0].strength, 1800);
        }
    }
    // Spec scenario "Rematch"
    function test_rematch_starts_a_game_with_the_same_colour_and_strength() {
        const screen = makeScreen(playing({
                "userColour": "black",
                "strength": 1500
            }));
        screen.backend.state = over({
                "userColour": "black",
                "strength": 1500
            });
        tap(screen, "gameOverRematch");
        verify(!panel(screen).visible);
        compare(screen.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "black",
                    "strength": 1500
                }
            ]);
    }

    // Spec scenario "Look at the board" and "Taking back a finished game"
    function test_look_at_the_board_closes_the_panel_until_the_game_ends_again() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        tap(screen, "gameOverLook");
        verify(!panel(screen).visible);
        compare(screen.backend.commands.length, 0);
        // Later states of the same game do not bring it back.
        screen.backend.state = over({
                "notice": "The game could not be saved. Play continues."
            });
        verify(!panel(screen).visible);
        // Taking back reopens the game; ending it again shows the panel again.
        screen.backend.state = playing({});
        screen.backend.state = over({});
        verify(panel(screen).visible);
    }

    // Spec scenario "Back from the panel": the panel has no Menu any more; the header's Back
    // button (tested in tst_navigation) leads to Play.
    function test_the_panel_has_no_menu_button() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        verify(panel(screen).visible);
        compare(H.find(screen, "gameOverMenu"), null);
        verify(H.find(screen, "gameOverRematch").visible);
        verify(H.find(screen, "gameOverLook").visible);
    }

    // Spec scenario "The game ends while the menu is open"
    function test_no_panel_when_the_game_ends_behind_the_menu_or_is_opened_finished() {
        const screen = makeScreen(playing({
                "screen": "menu"
            }));
        screen.backend.state = over({
                "screen": "menu"
            });
        verify(!panel(screen).visible);
        // Continue / Look at the last game: the final position opens without the panel.
        screen.backend.state = over({});
        verify(!panel(screen).visible);
        // A final position that is the first state shows no panel either.
        verify(!panel(makeScreen(over({}))).visible);
    }

    // The panel's own Menu is not the only way out: the button row's Menu leaves it open
    function test_the_panel_is_gone_when_the_menu_opens_and_the_finished_game_is_looked_at() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        verify(panel(screen).visible);
        screen.backend.state = over({
                "screen": "menu"
            });
        screen.backend.state = over({});
        verify(!panel(screen).visible);
    }

    // A rematch (a game in progress again) closes the panel too
    function test_a_new_game_closes_an_open_panel() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        screen.backend.state = playing({
                "moves": []
            });
        verify(!panel(screen).visible);
    }

    // Spec scenario "The last move could not be saved"
    function test_the_result_and_the_failed_save_notice_show_together() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({
                "notice": "The game could not be saved. Play continues."
            });
        verify(panel(screen).visible);
        compare(H.find(screen, "gameOverResult").text, mate);
        const notice = H.find(screen, "noticeLine");
        verify(notice.visible);
        compare(notice.text, "The game could not be saved. Play continues.");
        // The panel does not cover the notice line.
        verify(panel(screen).y >= notice.y + notice.height);
    }

    // Spec scenario "New game and the old game cannot be kept", from a rematch
    function test_the_question_when_the_finished_game_cannot_be_kept() {
        const screen = makeScreen(over({}));
        const ask = H.find(screen, "confirmKeepFailed");
        verify(!ask.visible);
        screen.backend.state = over({
                "keepFailed": true
            });
        verify(ask.visible);
        compare(H.find(ask, "confirmQuestion").text, "Start without keeping the old game?");
        mouseClick(H.find(ask, "confirmYes"));
        mouseClick(H.find(ask, "confirmCancel"));
        compare(screen.backend.commands, [{
                    "cmd": "confirmNewGame"
                }, {
                    "cmd": "cancelNewGame"
                }]);
    }

    function looking(overrides) {
        return playing(Object.assign({
                "view": {
                    "kind": "live",
                    "ply": 2,
                    "plies": 4
                },
                "legalMoves": []
            }, overrides));
    }

    // Review R2: a game that ended while the user looked shows its panel on `End`
    function test_a_game_that_ended_while_looking_opens_the_panel_when_the_look_ends() {
        const screen = makeScreen(playing({}));
        screen.backend.state = looking({});
        screen.backend.state = looking({});
        verify(!panel(screen).visible, "not while looking");
        // The backend reports gameOver false while looking; `End` brings the result.
        screen.backend.state = over({});
        verify(panel(screen).visible);
        compare(H.find(screen, "gameOverResult").text, mate);
    }

    // After `Look at the board` the panel stays closed over a look and its end
    function test_the_panel_stays_closed_after_look_at_the_board_and_a_look() {
        const screen = makeScreen(playing({}));
        screen.backend.state = over({});
        verify(panel(screen).visible);
        tap(screen, "gameOverLook");
        verify(!panel(screen).visible);
        screen.backend.state = looking({});
        screen.backend.state = over({});
        verify(!panel(screen).visible);
    }

    // A finished game opened from the menu does not open it either
    function test_the_panel_stays_closed_for_a_finished_game_opened_from_the_menu() {
        const screen = makeScreen(over({
                "screen": "menu"
            }));
        screen.backend.state = over({});
        verify(!panel(screen).visible);
        // And not on the way back from a look of that game.
        screen.backend.state = looking({});
        screen.backend.state = over({});
        verify(!panel(screen).visible);
    }
}
