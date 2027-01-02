pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// The Lichess panel of `New game` (menu-navigation): the account line and the action in the four
// account states, that choosing Lichess sends only `lichess`, and that nothing moves between the
// two choices and the four account states.
TestCase {
    id: testCase

    name: "NewGame"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: setupComponent

        NewGameScreen {}
    }

    function makeSetup(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(setupComponent, testCase, {
                "backend": fake
            });
    }

    function tap(setup, name) {
        const item = H.find(setup, name);
        verify(item !== null, name);
        verify(item.visible, name + " is not visible");
        mouseClick(item);
    }

    function lichessState(account, name) {
        return H.state({
            "screen": "setup",
            "back": "active",
            "lichess": {
                "account": account,
                "name": name || null,
                "text": account === "in" ? "Signed in as " + (name || "") : (account === "expired" ? "Your sign-in has expired." : "Signed out."),
                "status": ""
            }
        });
    }

    // Spec scenario "New game chooses Stockfish or Lichess": choosing Lichess sends only `lichess`.
    function test_choosing_lichess_sends_only_lichess() {
        const setup = makeSetup(lichessState("out"));
        verify(!H.find(setup, "choice-lichess").chosen);
        tap(setup, "choice-lichess");
        compare(setup.backend.commands, [
                {
                    "cmd": "lichess"
                }
            ]);
        verify(H.find(setup, "choice-lichess").chosen);
        // Stockfish again sends nothing.
        tap(setup, "choice-stockfish");
        compare(setup.backend.commands.length, 1);
        verify(H.find(setup, "choice-stockfish").chosen);
    }

    // Review N1: an expired token still offers a tappable `Sign in again`.
    function test_sign_in_again_can_be_tapped_when_the_token_expired() {
        const setup = makeSetup(lichessState("expired"));
        tap(setup, "choice-lichess");
        compare(H.find(setup, "lichess-action").label, "Sign in again");
        verify(H.find(setup, "lichess-action").active, "Sign in again can be tapped");
        tap(setup, "lichess-action");
        compare(setup.backend.commands[setup.backend.commands.length - 1], {
            "cmd": "signIn"
        });
    }

    // Review N2: the whole lichess status text is shown, also the long revoke hint.
    function test_the_lichess_status_is_shown_in_full() {
        const text = "Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token.";
        const st = lichessState("out");
        st.lichess.status = text;
        const setup = makeSetup(st);
        tap(setup, "choice-lichess");
        const note = H.find(setup, "lichessNote");
        compare(note.text, text);
        verify(!note.truncated, "the revoke hint is not cut off");
        const st2 = lichessState("out");
        st2.lichess.status = "Signed out.";
        const s2 = makeSetup(st2);
        tap(s2, "choice-lichess");
        compare(H.find(s2, "lichessNote").text, "Signed out.");
    }

    // Spec scenario "The Lichess panel sends nothing until the user acts": the four account states.
    function test_the_lichess_panel_in_the_four_account_states() {
        // Signed out: `Needs Wi-Fi.` and `Sign in to Lichess`.
        let setup = makeSetup(lichessState("out"));
        tap(setup, "choice-lichess");
        compare(H.find(setup, "lichessAccount").text, "Not signed in. Needs Wi-Fi.");
        compare(H.find(setup, "lichess-action").label, "Sign in to Lichess");
        compare(H.find(setup, "lichessNote").text, "Nothing is sent until you sign in.");
        verify(!H.find(setup, "lichess-signout").active);
        tap(setup, "lichess-action");
        compare(setup.backend.commands[setup.backend.commands.length - 1], {
            "cmd": "signIn"
        });
        // Signed in: the name line and `Find a game`.
        setup = makeSetup(lichessState("in", "someone"));
        tap(setup, "choice-lichess");
        verify(H.find(setup, "lichessAccount").text.indexOf("someone") >= 0);
        compare(H.find(setup, "lichess-action").label, "Find a game");
        verify(H.find(setup, "lichess-signout").active);
        tap(setup, "lichess-action");
        compare(setup.backend.commands[setup.backend.commands.length - 1], {
            "cmd": "play"
        });
        // Expired: `Sign in again`.
        setup = makeSetup(lichessState("expired"));
        tap(setup, "choice-lichess");
        compare(H.find(setup, "lichess-action").label, "Sign in again");
        // Sign out sends `signOut`.
        setup = makeSetup(lichessState("in", "someone"));
        tap(setup, "choice-lichess");
        tap(setup, "lichess-signout");
        compare(setup.backend.commands[setup.backend.commands.length - 1], {
            "cmd": "signOut"
        });
    }

    // Spec scenario "Nothing moves": the opponent choice and the panel areas are the same in the two
    // choices and the four account states.
    function test_nothing_moves_between_the_choices_and_states() {
        const places = {};
        for (const account of ["out", "in", "expired"]) {
            const setup = makeSetup(lichessState(account, "someone"));
            const choice = H.find(setup, "choice-lichess");
            const action = H.find(setup, "lichess-action");
            tap(setup, "choice-lichess");
            const key = account;
            places[key] = [choice.x, choice.y, choice.width, choice.height, action.x, action.y, action.width, action.height];
        }
        const base = places["out"];
        for (const key of ["in", "expired"])
            compare(places[key], base, key);
        // Stockfish: the choice is at the same place.
        const setup = makeSetup(lichessState("out"));
        compare([H.find(setup, "choice-stockfish").x, H.find(setup, "choice-stockfish").y], [72, 236]);
    }

    // A hostile state (a name of 5,000 characters, `signedIn: 7`) does not break the panel.
    function test_a_hostile_lichess_state_does_not_break_the_panel() {
        const setup = makeSetup(H.state({
            "screen": "setup",
            "back": "active",
            "lichess": {
                "account": "in",
                "name": "x".repeat(5000),
                "text": "Signed in",
                "status": 7
            }
        }));
        tap(setup, "choice-lichess");
        verify(H.find(setup, "lichessAccount").text.length <= 300);
        verify(H.find(setup, "lichess-action").visible);
    }

    // After a Lichess game the backend says `setupLichess`: Lichess is chosen.
    function test_setup_lichess_chooses_lichess() {
        const setup = makeSetup(H.state({
            "screen": "setup",
            "back": "active",
            "setupLichess": true
        }));
        verify(H.find(setup, "choice-lichess").chosen);
    }

    // Spec scenario "Preselected choices": the saved colour and strength are preselected;
    // a fresh state gets the defaults White and 1800.
    function test_the_saved_colour_and_strength_are_preselected() {
        const saved = makeSetup(H.state({
            "screen": "setup",
            "back": "active",
            "userColour": "black",
            "strength": 2100
        }));
        verify(H.find(saved, "choice-black").chosen, "Black is preselected");
        verify(!H.find(saved, "choice-white").chosen);
        verify(H.find(saved, "level-2100").chosen, "2100 is preselected");
        verify(!H.find(saved, "level-1800").chosen);
        const fresh = makeSetup(lichessState("out"));
        verify(H.find(fresh, "choice-white").chosen, "White is the default");
        verify(H.find(fresh, "level-1800").chosen, "1800 is the default");
    }
}
