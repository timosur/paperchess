pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Seek"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: seekComponent

        SeekScreenWithHeader {}
    }

    Component {
        id: newGameComponent

        NewGameScreen {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function seek(info, extra) {
        const f = createTemporaryObject(fakeComponent, testCase);
        const st = Object.assign({
            "screen": "seek",
            "lichess": info
        }, extra || {});
        // The seek's status line sits in the header now: it comes from the state's `status`.
        if (info && typeof info.status === "string" && !("status" in st))
            st.status = info.status;
        f.state = H.state(st);
        return createTemporaryObject(seekComponent, testCase, {
                "backend": f
            });
    }

    function box(item) {
        return [item.x, item.y, item.width, item.height];
    }

    function overlap(a, b) {
        return !(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y);
    }

    // The visible named parts must stay on the screen and must not overlap.
    function checkLayout(item, names) {
        const shown = [];
        for (const name of names) {
            const part = H.find(item, name);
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

    readonly property var everything: ["statusLine", "seekTitle", "seekLine", "seek-casual", "seek-rated", "seek-control-0", "seek-control-1", "seek-control-2", "seek-control-3", "seek-control-4", "seekLooking", "seekChosen", "seek-cancel", "seek-signin"]

    // game-screen: The seek choices
    function test_the_seek_choices_are_where_the_design_puts_them() {
        const s = seek(H.seekInfo({}));
        const shown = checkLayout(s, everything);
        compare(shown, ["seekTitle", "seekLine", "seek-casual", "seek-rated", "seek-control-0", "seek-control-1", "seek-control-2", "seek-control-3", "seek-control-4"]);
        compare(H.find(s, "seekTitle").text, "Find a game");
        compare(H.find(s, "seekLine").text, "Random opponent · casual");
        compare(box(H.find(s, "seekTitle")).slice(1, 2).concat(H.find(s, "seekTitle").y + H.find(s, "seekTitle").height), [148, 248]);
        compare(box(H.find(s, "seek-casual")), [24, 308, 672, 120]);
        compare(box(H.find(s, "seek-rated")), [708, 308, 672, 120]);
        verify(H.find(s, "seek-casual").chosen);
        verify(!H.find(s, "seek-rated").chosen);
        const labels = ["Rapid 10 + 0", "Rapid 10 + 5", "Rapid 15 + 10", "Classical 30 + 0", "Classical 30 + 20"];
        for (let i = 0; i < 5; i++) {
            const b = H.find(s, "seek-control-" + i);
            compare(box(b), [24, 468 + 170 * i, 1356, 150]);
            compare(b.label, labels[i]);
        }
    }

    // lichess-seek: Choosing rated
    function test_choosing_rated_changes_the_line_and_the_command() {
        const s = seek(H.seekInfo({}));
        mouseClick(H.find(s, "seek-rated"));
        compare(H.find(s, "seekLine").text, "Random opponent · rated");
        verify(H.find(s, "seek-rated").chosen);
        verify(!H.find(s, "seek-casual").chosen);
        mouseClick(H.find(s, "seek-control-1"));
        compare(s.backend.commands, [
                {
                    "cmd": "seek",
                    "control": "10+5",
                    "rated": true
                }
            ]);
    }

    // lichess-seek: Casual is the default
    function test_casual_is_chosen_again_on_the_next_visit() {
        const s = seek(H.seekInfo({}));
        mouseClick(H.find(s, "seek-rated"));
        verify(s.rated);
        s.backend.state = H.state({
                "screen": "setup",
                "lichess": H.menuInfo({
                    "account": "in"
                })
            });
        s.backend.state = H.state({
                "screen": "seek",
                "lichess": H.seekInfo({})
            });
        verify(!s.rated);
        verify(H.find(s, "seek-casual").chosen);
        mouseClick(H.find(s, "seek-control-0"));
        compare(s.backend.commands[0].rated, false);
    }

    // game-screen: The seek choices (while waiting only `Cancel seek` is visible)
    function test_while_waiting_only_cancel_seek_is_offered() {
        const s = seek(H.seekInfo({
                "phase": "waiting",
                "label": "Rapid 10 + 5",
                "rated": false,
                "back": false
            }));
        const shown = checkLayout(s, everything);
        compare(shown, ["seekTitle", "seekLine", "seekLooking", "seekChosen", "seek-cancel"]);
        compare(H.find(s, "seekLooking").text, "Looking for an opponent…");
        compare(H.find(s, "seekChosen").text, "Rapid 10 + 5 · casual");
        compare(box(H.find(s, "seek-cancel")), [24, 618, 1356, 150]);
        compare(H.find(s, "seek-cancel").label, "Cancel seek");
        mouseClick(H.find(s, "seek-cancel"));
        compare(s.backend.commands, [
                {
                    "cmd": "seekCancel"
                }
            ]);
        s.backend.state = H.state({
                "screen": "seek",
                "lichess": H.seekInfo({
                    "phase": "waiting",
                    "label": "Classical 30 + 20",
                    "rated": true,
                    "back": false
                })
            });
        compare(H.find(s, "seekChosen").text, "Classical 30 + 20 · rated");
        compare(H.find(s, "seekLine").text, "Random opponent · rated");
    }

    function test_the_status_shows_why_a_seek_ended() {
        const s = seek(H.seekInfo({
                "status": "Seek cancelled."
            }));
        compare(H.find(s, "statusLine").text, "Seek cancelled.");
        verify(H.find(s, "seek-control-0").visible);
    }

    // lichess-seek: The token is bad
    function test_a_bad_token_offers_to_sign_in_again() {
        const s = seek(H.seekInfo({
                "status": "Your Lichess sign-in is no longer valid.",
                "signInAgain": true
            }));
        const shown = checkLayout(s, everything);
        compare(shown, ["statusLine", "seekTitle", "seekLine", "seek-signin"]);
        compare(H.find(s, "seek-signin").label, "Sign in again");
        mouseClick(H.find(s, "seek-signin"));
        compare(s.backend.commands, [
                {
                    "cmd": "signIn"
                }
            ]);
    }

    // The seek screen has no Back of its own (menu-navigation): the one header Back is inactive
    // while a seek is open, so the screen offers only its choices.
    function test_the_seek_screen_has_no_back_button_of_its_own() {
        const s = seek(H.seekInfo({
                "back": false,
                "status": "The seek was cancelled."
            }));
        verify(H.find(s, "seek-back") === null);
        verify(H.find(s, "seek-control-0").visible);
        mouseClick(H.find(s, "seek-control-0"));
        compare(s.backend.commands.length, 1);
    }

    // While a seek is open the one header Back is inactive (the backend says `inactive`).
    function test_back_is_inactive_while_a_seek_is_open() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        backend.state = H.state({
                "screen": "seek",
                "back": "inactive",
                "lichess": H.seekInfo({
                    "phase": "waiting",
                    "label": "Rapid 10 + 5"
                })
            });
        const back = H.find(main, "backButton");
        verify(back.visible);
        verify(!back.active);
        mouseClick(back);
    }

    function test_a_locked_seek_shows_only_its_status() {
        const s = seek(H.seekInfo({
                "phase": "locked",
                "back": false,
                "status": "Resuming your Lichess game…"
            }));
        const shown = checkLayout(s, everything);
        compare(shown, ["statusLine", "seekTitle", "seekLine"]);
    }

    // A seek left unresolved by a 401 offers `Sign in again` and nothing else: no choice, no `Back`.
    function test_a_locked_seek_with_a_dead_token_shows_sign_in_again_without_choices_or_back() {
        const s = seek(H.seekInfo({
                "phase": "locked",
                "back": false,
                "signInAgain": true,
                "status": "Your Lichess sign-in is no longer valid."
            }));
        const shown = checkLayout(s, everything);
        compare(shown, ["statusLine", "seekTitle", "seekLine", "seek-signin"]);
        compare(H.find(s, "seek-signin").label, "Sign in again");
        verify(H.find(s, "seek-back") === null);
        verify(!H.find(s, "seek-control-0").visible);
    }

    // A seek that was lost and is not resolved yet (`The seek was cancelled.`) offers no choice: a
    // new seek would replace its marker.
    function test_a_lost_seek_that_is_not_resolved_offers_no_choice() {
        const s = seek(H.seekInfo({
                "phase": "locked",
                "back": false,
                "status": "The seek was cancelled."
            }));
        const shown = checkLayout(s, everything);
        compare(shown, ["statusLine", "seekTitle", "seekLine"]);
        compare(H.find(s, "statusLine").text, "The seek was cancelled.");
    }

    // game-screen: Hostile state (the seek fields)
    function test_hostile_seek_fields_are_cleaned() {
        const backend = createTemporaryObject(mainComponent, testCase).children[0];
        backend.handleMessage(2, JSON.stringify(Object.assign(H.state({}), {
                "screen": "seek",
                "lichess": {
                    "phase": "bogus",
                    "controls": [1, {
                            "key": "x",
                            "label": "bad key"
                        }, {
                            "key": "10+0",
                            "label": "A".repeat(500)
                        }, null, {
                            "key": "15+10",
                            "label": "Rapid 15 + 10"
                        }, {}, {}, {}, {}, {}, {}],
                    "label": 7,
                    "back": "yes",
                    "rated": "true"
                }
            })));
        const l = backend.state.lichess;
        compare(backend.state.screen, "seek");
        compare(l.phase, "failed");
        compare(l.controls.length, 2);
        compare(l.controls[0].label.length, 40);
        compare(l.label, null);
        compare(l.back, false);
        compare(l.rated, false);
        compare(l.signInAgain, false);
    }

    // game-screen: Leaving is not offered while a game runs
    function test_leaving_is_not_offered_while_a_game_runs() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const names = ["choice-stockfish", "seek-cancel", "home-play", "backButton"];
        const visible = () => names.filter(n => H.find(main, n).visible);
        // A seek that is open: only `Cancel seek` leaves it, the header Back is inactive.
        backend.state = H.state({
                "screen": "seek",
                "back": "inactive",
                "lichess": H.seekInfo({
                    "phase": "waiting",
                    "label": "Rapid 10 + 5",
                    "back": false
                })
            });
        compare(visible(), ["seek-cancel", "backButton"]);
        verify(!H.find(main, "backButton").active);
        verify(H.find(main, "seek-cancel").visible);
        // A game that is open: the New game screen is not shown, and Back is inactive while the
        // game runs.
        const setup = createTemporaryObject(newGameComponent, testCase, {
                "backend": backend
            });
        backend.state = H.state({
                "screen": "game",
                "back": "inactive",
                "lichess": H.menuInfo({
                    "account": "in"
                })
            });
        verify(!setup.open);
        verify(!H.find(main, "choice-stockfish").visible);
        verify(!H.find(main, "home-play").visible);
        verify(H.find(main, "backButton").visible);
        verify(!H.find(main, "backButton").active);
    }

    // lichess-play: `Find a game` on New game sends `play` when signed in.
    function test_find_a_game_is_active_and_sends_play() {
        const f = createTemporaryObject(fakeComponent, testCase);
        f.state = H.state({
                "screen": "setup",
                "setupLichess": true,
                "lichess": H.menuInfo({
                    "account": "in"
                })
            });
        const setup = createTemporaryObject(newGameComponent, testCase, {
                "backend": f
            });
        const action = H.find(setup, "lichess-action");
        verify(action.active);
        mouseClick(action);
        compare(f.commands, [{
                "cmd": "play"
            }]);
    }
}
