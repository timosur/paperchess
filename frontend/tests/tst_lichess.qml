pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Lichess"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: backendComponent

        Backend {}
    }

    Component {
        id: newGameComponent

        NewGameScreen {}
    }

    Component {
        id: signInComponent

        SignInScreenWithHeader {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function fake(state) {
        const f = createTemporaryObject(fakeComponent, testCase);
        f.state = state;
        return f;
    }

    // The Lichess panel of `New game`, with Lichess chosen (`setupLichess`).
    function newGame(info) {
        return createTemporaryObject(newGameComponent, testCase, {
                "backend": fake(H.state({
                        "screen": "setup",
                        "setupLichess": true,
                        "lichess": info
                    }))
            });
    }

    function signIn(info) {
        const st = {
            "screen": "signIn",
            "lichess": info
        };
        // The sign-in status line sits in the header now: it comes from the state's `status`.
        if (info && typeof info.status === "string")
            st.status = info.status;
        return createTemporaryObject(signInComponent, testCase, {
                "backend": fake(H.state(st))
            });
    }

    function overlap(a, b) {
        return !(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y);
    }

    // The boxes of everything visible in `item` that has one of `names`, and the checks that
    // none is off the screen, overlaps another or has its text cut off.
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
            if (name.indexOf("-") > 0)
                verify(part.width >= 120 && part.height >= 100, name + " is too small");
        }
        return shown;
    }

    // new-game: Choosing Lichess sends only `lichess`, also with a game in progress
    function test_choosing_lichess_sends_only_lichess() {
        for (const state of [H.state({
                    "screen": "setup",
                    "setupLichess": true
                }), H.state({
                    "screen": "setup",
                    "setupLichess": true,
                    "gameInProgress": true,
                    "moves": ["e4", "e5"]
                })]) {
            const f = fake(state);
            const setup = createTemporaryObject(newGameComponent, testCase, {
                    "backend": f
                });
            const b = H.find(setup, "choice-lichess");
            verify(b.visible);
            mouseClick(b);
            // No question, even with a game in progress; the one command is `lichess`.
            verify(!H.find(setup, "confirmNewGame").visible);
            compare(f.commands, [
                    {
                        "cmd": "lichess"
                    }
                ]);
        }
    }

    // new-game: No connection from the button before the first state (the frontend only sends the
    // command; the backend's part is tested with the controller)
    function test_before_the_first_state_the_lichess_choice_does_nothing() {
        const f = fake(null);
        const setup = createTemporaryObject(newGameComponent, testCase, {
                "backend": f
            });
        const b = H.find(setup, "choice-lichess");
        verify(!b.active);
        mouseClick(b);
        compare(f.commands.length, 0);
    }

    // lichess-game: a refusal is shown on the New game screen
    function test_the_notice_is_shown_on_the_new_game_screen() {
        const setup = newGame(H.menuInfo({}));
        compare(H.find(setup, "setupNotice").text, "");
        setup.backend.state = H.state({
                "screen": "setup",
                "setupLichess": true,
                "lichess": H.menuInfo({}),
                "notice": "The game could not be started."
            });
        compare(H.find(setup, "setupNotice").text, "The game could not be started.");
    }

    // menu-navigation: Back on New game sends the one `back` command; on Home it is inactive
    function test_back_from_new_game_sends_back() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const loader = backend.children[0];
        loader.messageReceived(2, JSON.stringify(H.state({
                "screen": "setup",
                "lichess": H.menuInfo({})
            })));
        const back = H.find(main, "backButton");
        verify(back.visible);
        verify(back.active);
        verify(!H.find(main, "home-play").visible);
        // On Home the one Back button is inactive.
        loader.messageReceived(2, JSON.stringify(H.state({
                "screen": "menu",
                "gameInProgress": true,
                "moves": ["e4"]
            })));
        verify(H.find(main, "home-play").visible);
        verify(!H.find(main, "backButton").active);
    }

    // game-screen: A screen is chosen by the backend
    function test_the_backend_names_the_screen() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const loader = backend.children[0];
        const send = st => loader.messageReceived(2, JSON.stringify(st));
        const visible = () => ["home-play", "choice-stockfish", "signInQr"].filter(n => H.find(main, n).visible);
        compare(visible(), ["home-play"], "before the first state");
        send(H.state({
                "screen": "setup",
                "lichess": H.menuInfo({})
            }));
        compare(visible(), ["choice-stockfish"]);
        send(H.state({
                "screen": "signIn",
                "lichess": H.signInInfo({})
            }));
        compare(visible(), ["signInQr"]);
        send(H.state({
                "screen": "menu"
            }));
        compare(visible(), ["home-play"]);
        // Anything else is Home, also when it comes unsanitised.
        for (const unknown of ["puzzle", "", 3, null, "lichess"]) {
            send(H.state({
                    "screen": unknown
                }));
            compare(visible(), ["home-play"], String(unknown));
        }
        // A sign-in screen without its object has nothing to show: Home stays.
        send(H.state({
                "screen": "signIn",
                "lichess": null
            }));
        verify(!H.find(main, "signInQr").visible);
    }

    // lichess-auth: The sign-in screen (the frontend's part), at 1404×1872
    function test_the_sign_in_screen_layout() {
        const screen = signIn(H.signInInfo({}));
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        compare(H.find(screen, "statusLine").text, "Waiting for you…");
        compare(H.find(screen, "signInTitle").text, "Sign in to Lichess");
        compare(H.find(screen, "signInStep1").text, "1. On your phone or computer, scan the code or open the address.");
        compare(H.find(screen, "signInStep2").text, "2. Log in to Lichess and tap Authorize.");
        compare(H.find(screen, "signInStep3").text, "3. Come back to this screen.");
        compare(H.find(screen, "signInNote").text, "Lichess may say the connection is not secure. That is the link back to this tablet on your own network.");
        compare(H.find(screen, "signInWifi").text, "http://192.168.1.23:41234/s/AbCdEfGhIjKlMnOpQrStUv");
        compare(H.find(screen, "signInWifiLabel").text, "Wi-Fi:");
        const qr = H.find(screen, "signInQr");
        compare([qr.x, qr.y, qr.width, qr.height], [415, 538, 574, 574]);
        verify(!H.find(screen, "signin-retry").visible);
        compare(H.find(screen, "signInHint").text, "");
        checkLayout(screen, ["statusLine", "signInTitle", "signInStep1", "signInStep2", "signInStep3", "signInNote", "signInQr", "signInWifiLabel", "signInWifi", "signInHint", "signin-retry"]);
    }

    function test_the_sign_in_screen_with_the_hint_and_a_failure() {
        const hint = "Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet.";
        const screen = signIn(H.signInInfo({
                "hint": hint
            }));
        compare(H.find(screen, "signInHint").text, hint);
        const names = ["statusLine", "signInTitle", "signInStep1", "signInStep2", "signInStep3", "signInNote", "signInQr", "signInWifiLabel", "signInWifi", "signInHint", "signin-retry"];
        checkLayout(screen, names);
        const failed = signIn(H.signInInfo({
                "phase": "failed",
                "retry": true,
                "status": "Lichess refused the sign-in. Start again.",
                "qr": [],
                "wifi": null
            }));
        const retry = H.find(failed, "signin-retry");
        verify(retry.visible);
        compare(retry.label, "Try again");
        verify(!H.find(failed, "signInQr").visible);
        checkLayout(failed, names);
        mouseClick(retry);
        compare(failed.backend.commands, [
                {
                    "cmd": "signIn"
                }
            ]);
        // While the code is exchanged there is no way out on the screen itself; the header's Back
        // is inactive (tested with the backend's `back` state).
        const busy = signIn(H.signInInfo({
                "phase": "signingIn",
                "status": "Signing in…"
            }));
        verify(!H.find(busy, "signin-retry").visible);
    }

    // game-screen: The QR code
    function test_the_qr_code_is_drawn_as_dark_rectangles_once() {
        const rows = H.qrRows();
        const screen = signIn(H.signInInfo({
                "qr": rows
            }));
        const code = H.find(screen, "signInQr");
        const made = code.made;
        verify(made > 20 && made < 600, "runs of dark modules, not one item per module: " + made);
        // Every rectangle is black, 14 px tall, inside the code, on the 14 px grid with the margin.
        const dark = new Set();
        let count = 0;
        function walk(item) {
            for (const child of item.children) {
                if (child.color !== undefined && child.height === 14 && child.width % 14 === 0 && String(child.color) === "#000000") {
                    count++;
                    compare((child.x % 14) + (child.y % 14), 0);
                    for (let i = 0; i < child.width / 14; i++)
                        dark.add((child.x / 14 - 4 + i) + "," + (child.y / 14 - 4));
                }
                walk(child);
            }
        }
        walk(code);
        compare(count, made);
        for (let y = 0; y < 33; y++) {
            for (let x = 0; x < 33; x++)
                compare(dark.has(x + "," + y), rows[y][x] === "1", x + "," + y);
        }
        compare(dark.size, rows.join("").split("1").length - 1);
        compare(code.width, (33 + 8) * 14);
        compare(code.color, "#ffffff");
        // The status changes: the code is not drawn again, not even from a new array.
        for (const status of ["Log in on Lichess, then tap Authorize.", "Waiting for you…", "Signing in…"]) {
            screen.backend.state = H.state({
                    "screen": "signIn",
                    "status": status,
                    "lichess": H.signInInfo({
                            "status": status,
                            "qr": rows.slice()
                        })
                });
            compare(H.find(screen, "statusLine").text, status);
            compare(code.made, made, "drawn once");
        }
        // Another code is drawn.
        const other = rows.slice();
        other[16] = "1".repeat(33);
        screen.backend.state = H.state({
                "screen": "signIn",
                "lichess": H.signInInfo({
                        "qr": other
                    })
            });
        verify(code.made > made);
    }

    // game-screen: the resign, abort and draw fields of a hostile state are cleaned
    function test_the_game_buttons_fields_of_a_hostile_state_are_cleaned() {
        const backend = createTemporaryObject(backendComponent, testCase);
        const loader = backend.children[0];
        loader.messageReceived(2, JSON.stringify({
                "screen": "setup",
                "lichess": {
                    "info": "i".repeat(5000),
                    "canAbort": "yes",
                    "canResign": 1,
                    "canOfferDraw": null,
                    "drawOffered": {},
                    "opponentOffersDraw": "true",
                    "opponentGone": [],
                    "canDone": 0
                }
            }));
        const l = backend.state.lichess;
        verify(l.info.length <= 300);
        for (const key of ["canAbort", "canResign", "canOfferDraw", "drawOffered", "opponentOffersDraw", "opponentGone", "canDone"])
            compare(l[key], false, key);
        loader.messageReceived(2, JSON.stringify({
                "screen": "setup",
                "lichess": {
                    "info": "Bob offers a draw.",
                    "opponentOffersDraw": true,
                    "canAbort": true
                }
            }));
        compare(backend.state.lichess.info, "Bob offers a draw.");
        compare(backend.state.lichess.opponentOffersDraw, true);
        compare(backend.state.lichess.canAbort, true);
    }

    // game-screen: Hostile state (State.js, through Backend.qml; the screens must not fail on it)
    function test_a_hostile_lichess_object_is_cleaned() {
        const backend = createTemporaryObject(backendComponent, testCase);
        const loader = backend.children[0];
        const screen = createTemporaryObject(signInComponent, testCase, {
                "backend": backend
            });
        const setup = createTemporaryObject(newGameComponent, testCase, {
                "backend": backend
            });
        const hostile = [
            {
                "screen": "signIn",
                "lichess": {
                    "phase": "exploding",
                    "status": 7,
                    "qr": Array.from({
                        "length": 10000
                    }, () => "1".repeat(33)),
                    "wifi": {},
                    "hint": "h".repeat(100000),
                    "retry": "yes"
                }
            },
            {
                "screen": "setup",
                "lichess": {
                    "account": "root",
                    "name": "n".repeat(5000),
                    "text": "t".repeat(5000),
                    "status": "s".repeat(5000),
                    "qr": [1, null, {}]
                }
            },
            {
                "screen": "signIn",
                "lichess": {
                    "qr": ["1".repeat(33), "1".repeat(34)].concat(Array.from({
                            "length": 31
                        }, () => "0".repeat(33))),
                    "wifi": "w".repeat(5000)
                }
            },
            {
                "screen": "signIn",
                "lichess": [1, 2]
            },
            {
                "screen": "signIn",
                "lichess": "text"
            },
            {
                "screen": "setup"
            }
        ];
        for (const message of hostile) {
            loader.messageReceived(2, JSON.stringify(message));
            const s = backend.state;
            verify(s.lichess === null || typeof s.lichess === "object");
            if (s.lichess !== null) {
                verify(s.lichess.qr.length === 0 || s.lichess.qr.length === 33);
                for (const row of s.lichess.qr)
                    compare(row.length, 33);
                for (const key of ["status", "text", "hint"])
                    verify(s.lichess[key].length <= 300, key);
                for (const key of ["name", "wifi"])
                    verify(s.lichess[key] === null || s.lichess[key].length <= 300, key);
                verify(["waiting", "reached", "signingIn", "failed"].indexOf(s.lichess.phase) >= 0);
                verify(["out", "in", "expired"].indexOf(s.lichess.account) >= 0);
                compare(typeof s.lichess.retry, "boolean");
            }
            verify(screen.open === (s.screen === "signIn" && s.lichess !== null));
            verify(setup.open === (s.screen === "setup"));
            verify(H.find(screen, "signInQr").runs.length < 1100);
        }
        // An unknown phase leaves the way out: `Try again`.
        loader.messageReceived(2, JSON.stringify(hostile[0]));
        verify(H.find(screen, "signin-retry").visible);
        // 33 rows of 33 are kept; one row of 34 spoils the whole code (nothing half-drawn).
        loader.messageReceived(2, JSON.stringify({
                "screen": "signIn",
                "lichess": H.signInInfo({})
            }));
        compare(backend.state.lichess.qr.length, 33);
        verify(H.find(screen, "signInQr").visible);
        loader.messageReceived(2, JSON.stringify(hostile[2]));
        compare(backend.state.lichess.qr.length, 0);
        verify(!H.find(screen, "signInQr").visible);
    }
}
