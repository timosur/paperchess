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
        id: menuComponent

        MenuScreen {}
    }

    Component {
        id: lichessMenuComponent

        LichessMenu {}
    }

    Component {
        id: signInComponent

        SignInScreen {}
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

    function lichessMenu(info, screen) {
        return createTemporaryObject(lichessMenuComponent, testCase, {
                "backend": fake(H.state({
                        "screen": screen || "lichessMenu",
                        "lichess": info
                    }))
            });
    }

    function signIn(info) {
        return createTemporaryObject(signInComponent, testCase, {
                "backend": fake(H.state({
                        "screen": "signIn",
                        "lichess": info
                    }))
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

    // start-menu: The Lichess button
    function test_the_lichess_button_is_where_the_design_puts_it_and_opens_the_menu() {
        for (const state of [H.state({}), H.state({
                    "gameInProgress": true,
                    "moves": ["e4", "e5"],
                    "opponent": "Stockfish · Normal · You play White"
                })]) {
            const f = fake(state);
            const menu = createTemporaryObject(menuComponent, testCase, {
                    "backend": f
                });
            const b = H.find(menu, "menu-lichess");
            verify(b.visible);
            compare([b.x, b.y, b.width, b.height], [72, 1736, 1260, 120]);
            compare(b.label, "Play on Lichess");
            mouseClick(b);
            // No question, even with a game in progress; the one command is `lichess`.
            verify(!H.find(menu, "confirmNewGame").visible);
            compare(f.commands, [
                    {
                        "cmd": "lichess"
                    }
                ]);
        }
    }

    // start-menu: No connection from the button (the frontend only sends the command; the backend's
    // part is tested with the controller)
    function test_before_the_first_state_the_lichess_button_does_nothing() {
        const f = fake(null);
        const menu = createTemporaryObject(menuComponent, testCase, {
                "backend": f
            });
        const b = H.find(menu, "menu-lichess");
        verify(!b.active);
        mouseClick(b);
        compare(f.commands.length, 0);
    }

    // lichess-game: a refusal is shown in the Lichess menu
    function test_the_notice_is_shown_in_the_lichess_menu() {
        const menu = lichessMenu(H.menuInfo({}));
        compare(H.find(menu, "lichessNotice").text, "");
        menu.backend.state = H.state({
                "screen": "lichessMenu",
                "lichess": H.menuInfo({}),
                "notice": "The game could not be started."
            });
        compare(H.find(menu, "lichessNotice").text, "The game could not be started.");
    }

    // game-screen: Back to the start menu
    function test_back_to_menu_leads_to_the_start_menu() {
        const menu = lichessMenu(H.menuInfo({}));
        const back = H.find(menu, "lichess-back");
        compare(back.label, "Back to menu");
        mouseClick(back);
        compare(menu.backend.commands, [
                {
                    "cmd": "lichessBack"
                }
            ]);
        // The backend then names the start menu.
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        backend.state = H.state({
                "screen": "lichessMenu",
                "lichess": H.menuInfo({})
            });
        verify(H.find(main, "lichess-back").visible);
        verify(!H.find(main, "menu-start").visible);
        backend.state = H.state({
                "screen": "menu",
                "gameInProgress": true,
                "moves": ["e4"]
            });
        verify(!H.find(main, "lichess-back").visible);
        verify(H.find(main, "menu-continue").visible);
    }

    // game-screen: A screen is chosen by the backend
    function test_the_backend_names_the_screen() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const visible = () => ["menu-start", "lichess-back", "signin-cancel", "statusLine"].filter(n => H.find(main, n).visible);
        compare(visible(), ["menu-start"], "before the first state");
        backend.state = H.state({
                "screen": "lichessMenu",
                "lichess": H.menuInfo({})
            });
        compare(visible(), ["lichess-back"]);
        backend.state = H.state({
                "screen": "signIn",
                "lichess": H.signInInfo({})
            });
        compare(visible(), ["signin-cancel"]);
        backend.state = H.state({
                "screen": "offline"
            });
        compare(visible(), ["statusLine"]);
        backend.state = H.state({
                "screen": "menu"
            });
        compare(visible(), ["menu-start"]);
        // Anything else is the start menu, also when it comes unsanitised.
        for (const unknown of ["puzzle", "", 3, null, "lichess"]) {
            backend.state = H.state({
                    "screen": unknown
                });
            compare(visible(), ["menu-start"], String(unknown));
        }
        // A Lichess screen without its object has nothing to show: the start menu stays.
        backend.state = H.state({
                "screen": "signIn",
                "lichess": null
            });
        verify(!H.find(main, "signin-cancel").visible);
    }

    function test_the_lichess_menu_signed_out() {
        const menu = lichessMenu(H.menuInfo({}));
        compare(H.find(menu, "lichessTitle").text, "Lichess");
        compare(H.find(menu, "lichessText").text, "Sign in to play on Lichess. Offline play does not need an account.");
        const signin = H.find(menu, "lichess-signin");
        compare([signin.x, signin.y, signin.width, signin.height], [24, 330, 1356, 160]);
        compare(signin.label, "Sign in to Lichess");
        const back = H.find(menu, "lichess-back");
        compare([back.x, back.y, back.width, back.height], [24, 530, 1356, 160]);
        verify(!H.find(menu, "lichess-signout").visible);
        verify(!H.find(menu, "lichess-play").visible);
        checkLayout(menu, ["lichessStatus", "lichessTitle", "lichessText", "lichess-signin", "lichess-play", "lichess-puzzles", "lichess-signout", "lichess-back"]);
        mouseClick(signin);
        compare(menu.backend.commands, [
                {
                    "cmd": "signIn"
                }
            ]);
    }

    function test_the_lichess_menu_signed_in() {
        const menu = lichessMenu(H.menuInfo({
                "account": "in",
                "name": "Alice",
                "text": "Signed in as Alice"
            }));
        compare(H.find(menu, "lichessText").text, "Signed in as Alice");
        verify(!H.find(menu, "lichess-signin").visible);
        const ys = {};
        for (const [name, label, y] of [["lichess-play", "Play a game", 330], ["lichess-puzzles", "Puzzles", 530], ["lichess-signout", "Sign out", 730], ["lichess-back", "Back to menu", 930]]) {
            const b = H.find(menu, name);
            verify(b.visible, name);
            compare(b.label, label);
            compare([b.x, b.y, b.width, b.height], [24, y, 1356, 160], name);
            ys[name] = b;
        }
        checkLayout(menu, ["lichessStatus", "lichessTitle", "lichessText", "lichess-signin", "lichess-play", "lichess-puzzles", "lichess-signout", "lichess-back"]);
        mouseClick(ys["lichess-signout"]);
        mouseClick(ys["lichess-play"]);
        compare(menu.backend.commands, [
                {
                    "cmd": "signOut"
                },
                {
                    "cmd": "play"
                }
            ], "`Play a game` sends play");
    }

    function test_the_lichess_menu_with_an_expired_token_and_the_status() {
        const menu = lichessMenu(H.menuInfo({
                "account": "expired",
                "text": "Your Lichess sign-in is no longer valid.",
                "status": "Signed out."
            }));
        compare(H.find(menu, "lichessText").text, "Your Lichess sign-in is no longer valid.");
        compare(H.find(menu, "lichess-signin").label, "Sign in again");
        verify(!H.find(menu, "lichess-signout").visible);
        compare(H.find(menu, "lichessStatus").text, "Signed out.");
        const wide = lichessMenu(H.menuInfo({
                "status": "Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token."
            }));
        const status = H.find(wide, "lichessStatus");
        verify(status.contentHeight <= status.height, "the long status fits its 130 px");
    }

    // lichess-auth: The sign-in screen (the frontend's part), at 1404×1872
    function test_the_sign_in_screen_layout() {
        const screen = signIn(H.signInInfo({}));
        compare(screen.width, 1404);
        compare(screen.height, 1872);
        compare(H.find(screen, "signInStatus").text, "Waiting for you…");
        compare(H.find(screen, "signInTitle").text, "Sign in to Lichess");
        compare(H.find(screen, "signInStep1").text, "1. On your phone or computer, scan the code or open the address.");
        compare(H.find(screen, "signInStep2").text, "2. Log in to Lichess and tap Authorize.");
        compare(H.find(screen, "signInStep3").text, "3. Come back to this screen.");
        compare(H.find(screen, "signInNote").text, "Lichess may say the connection is not secure. That is the link back to this tablet on your own network.");
        compare(H.find(screen, "signInWifi").text, "http://192.168.1.23:41234/s/AbCdEfGhIjKlMnOpQrStUv");
        compare(H.find(screen, "signInWifiLabel").text, "Wi-Fi:");
        const qr = H.find(screen, "signInQr");
        compare([qr.x, qr.y, qr.width, qr.height], [415, 520, 574, 574]);
        const cancel = H.find(screen, "signin-cancel");
        compare([cancel.x, cancel.y, cancel.width, cancel.height], [24, 1722, 600, 150]);
        verify(!H.find(screen, "signin-retry").visible);
        compare(H.find(screen, "signInHint").text, "");
        checkLayout(screen, ["signInStatus", "signInTitle", "signInStep1", "signInStep2", "signInStep3", "signInNote", "signInQr", "signInWifiLabel", "signInWifi", "signInHint", "signin-cancel", "signin-retry"]);
        mouseClick(cancel);
        compare(screen.backend.commands, [
                {
                    "cmd": "signInCancel"
                }
            ]);
    }

    function test_the_sign_in_screen_with_the_hint_and_a_failure() {
        const hint = "Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet.";
        const screen = signIn(H.signInInfo({
                "hint": hint
            }));
        compare(H.find(screen, "signInHint").text, hint);
        const names = ["signInStatus", "signInTitle", "signInStep1", "signInStep2", "signInStep3", "signInNote", "signInQr", "signInWifiLabel", "signInWifi", "signInHint", "signin-cancel", "signin-retry"];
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
        mouseClick(H.find(failed, "signin-cancel"));
        compare(failed.backend.commands, [
                {
                    "cmd": "signIn"
                },
                {
                    "cmd": "signInCancel"
                }
            ]);
        // While the code is exchanged Cancel waits.
        const busy = signIn(H.signInInfo({
                "phase": "signingIn",
                "status": "Signing in…"
            }));
        verify(!H.find(busy, "signin-cancel").active);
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
                    "lichess": H.signInInfo({
                            "status": status,
                            "qr": rows.slice()
                        })
                });
            compare(H.find(screen, "signInStatus").text, status);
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
                "screen": "lichessMenu",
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
                "screen": "lichessMenu",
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
        const menu = createTemporaryObject(lichessMenuComponent, testCase, {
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
                "screen": "lichessMenu",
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
                "screen": "lichessMenu"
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
            verify(menu.open === (s.screen === "lichessMenu" && s.lichess !== null));
            verify(H.find(screen, "signInQr").runs.length < 1100);
        }
        // An unknown phase leaves the way out: `Cancel` and `Try again`.
        loader.messageReceived(2, JSON.stringify(hostile[0]));
        verify(H.find(screen, "signin-retry").visible);
        verify(H.find(screen, "signin-cancel").active);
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
