pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Backend"
    when: windowShown
    visible: true

    Component {
        id: backendComponent

        Backend {}
    }

    SignalSpy {
        id: changes

        signalName: "stateChanged"
    }

    function makeBackend() {
        const backend = createTemporaryObject(backendComponent, testCase);
        verify(backend !== null, "Backend.qml did not load");
        return backend;
    }

    // Backend.qml has one AppLoad child, the stub of the tests.
    function loaderOf(backend) {
        return backend.children[0];
    }

    function test_asks_for_the_state_at_start_and_sends_commands_as_type_1_json() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        compare(loader.applicationID, "paperchess");
        compare(loader.sent.length, 1);
        compare(loader.sent[0].type, 1);
        compare(JSON.parse(loader.sent[0].contents), {
                "cmd": "state"
            });
        backend.sendCommand({
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            });
        compare(loader.sent.length, 2);
        compare(loader.sent[1].type, 1);
        compare(JSON.parse(loader.sent[1].contents), {
                "cmd": "move",
                "from": "e2",
                "to": "e4"
            });
    }

    function test_state_messages_replace_the_state_and_signal_it() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        compare(backend.state, null);
        changes.target = backend;
        changes.clear();
        loader.messageReceived(2, JSON.stringify(H.state({
                    "status": "hello"
                })));
        compare(changes.count, 1);
        compare(backend.state.status, "hello");
        compare(backend.state.fen, H.START_FEN);
    }

    function test_other_message_types_and_garbage_are_ignored() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        loader.messageReceived(2, JSON.stringify(H.state({
                    "status": "kept"
                })));
        for (const bad of ["not json", "[1,2]", "null", "42", "\"text\"", "", "{", "{\"a\":"])
            loader.messageReceived(2, bad);
        loader.messageReceived(3, JSON.stringify({
                "event": "engineMoved"
            }));
        loader.messageReceived(1, JSON.stringify({
                "status": "wrong type"
            }));
        loader.messageReceived(-2, "1");
        compare(backend.state.status, "kept");
    }

    Component {
        id: screenComponent

        GameScreen {}
    }

    // Review G2: the state is cleaned in one place. Whatever arrives, the screen keeps working:
    // a tap on a square raises no error and sends no command.
    // Any whole number from 1320 to 3190 and 20 are kept (also those the menu has no button for);
    // anything else becomes exactly 1800
    function test_a_valid_strength_is_kept_and_any_other_becomes_1800() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        for (const known of [1320, 1400, 1500, 1800, 2100, 2500, 3190, 20]) {
            loader.messageReceived(2, JSON.stringify({
                    "strength": known
                }));
            compare(backend.state.strength, known);
        }
        for (const odd of [11, 6, 16, 2, 0, 1319, 3191, 65535, -1, 1800.5, "1800", null, {}, [1800]]) {
            loader.messageReceived(2, JSON.stringify({
                    "strength": odd
                }));
            compare(backend.state.strength, 1800, JSON.stringify(odd));
        }
    }

    function test_odd_states_are_cleaned_and_a_tap_sends_nothing() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": backend
            });
        const sentBefore = loader.sent.length;
        const odd = [
            {
                "fen": 42,
                "legalMoves": [1, null, {}, "e2e4", "zz", ["e2e4"]],
                "moves": [1, null, "e4", {}, "x".repeat(100)],
                "orientation": "sideways",
                "status": 7,
                "engine": {},
                "board": "bluetooth",
                "boardWait": null,
                "mismatchSquares": "e4",
                "gameInProgress": "yes",
                "keepFailed": "yes",
                "promotionCorrection": {
                    "square": 5,
                    "piece": "k"
                },
                "lastMove": [1, 2],
                "check": "z9"
            },
            {
                "legalMoves": null,
                "moves": {},
                "fen": {},
                "status": null,
                "promotionCorrection": 3,
                "notice": 7,
                "opponent": {},
                "strength": "11",
                "gameOver": "yes",
                "check": 7
            },
            {
                "legalMoves": Array.from({
                    "length": 100000
                }, () => "e2e4"),
                "moves": Array.from({
                    "length": 100000
                }, () => "e4"),
                "status": "s".repeat(100000)
            },
            {
                "strength": 12,
                "gameOver": 1,
                "opponent": "o".repeat(100000)
            },
            {},
            {
                "fen": "not a fen at all",
                "promotionCorrection": {
                    "square": "e8",
                    "piece": ["q"]
                }
            }
        ];
        for (const message of odd) {
            loader.messageReceived(2, JSON.stringify(message));
            const s = backend.state;
            compare(typeof s.fen, "string");
            verify(Array.isArray(s.legalMoves) && s.legalMoves.length <= 400);
            verify(Array.isArray(s.moves) && s.moves.length <= 1100);
            verify(Array.isArray(s.mismatchSquares));
            compare(typeof s.status, "string");
            verify(s.status.length <= 300);
            compare(typeof s.gameInProgress, "boolean");
            compare(s.gameInProgress, false);
            compare(s.keepFailed, false);
            compare(typeof s.opponent, "string");
            verify(s.opponent.length <= 300);
            compare(typeof s.notice, "string");
            verify([1320, 1500, 1800, 2100, 2500, 20].indexOf(s.strength) >= 0);
            compare(typeof s.gameOver, "boolean");
            compare(s.check, null);
            compare(s.lastMove, null);
            verify(["white", "black"].indexOf(s.orientation) >= 0);
            verify(["idle", "thinking", "stopped"].indexOf(s.engine) >= 0);
            verify(["disconnected", "connecting", "connected"].indexOf(s.board) >= 0);
            compare(s.promotionCorrection, null);
            for (const sq of ["square-a1", "square-h8", "square-e5"]) {
                const item = H.find(screen, sq);
                verify(item !== null);
                mouseClick(item);
            }
            compare(loader.sent.length, sentBefore, "no command from a tap");
        }
        // Only well-formed entries stay.
        loader.messageReceived(2, JSON.stringify(odd[0]));
        compare(backend.state.legalMoves, ["e2e4"]);
        compare(backend.state.moves, ["?", "?", "e4", "?", "?"]);
        // Invalid JSON after a good state changes nothing.
        loader.messageReceived(2, JSON.stringify(H.state({
                    "status": "good"
                })));
        loader.messageReceived(2, "{\"status\": ");
        compare(backend.state.status, "good");
    }

    // Spec scenario "A state without the field"
    function test_board_available_is_true_only_when_it_is_exactly_true() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        for (const [value, want] of [[true, true], [false, false], ["true", false], [1, false], [null, false], [undefined, false]]) {
            loader.messageReceived(2, JSON.stringify(H.state({
                        "boardAvailable": value
                    })));
            compare(backend.state.boardAvailable, want, String(value));
        }
    }

    // Spec scenario "Unknown screen"
    function test_an_unknown_screen_becomes_the_menu() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        for (const [value, want] of [["menu", "menu"], ["offline", "offline"], ["play", "play"], ["setup", "setup"], ["practice", "practice"], ["games", "games"], ["signIn", "signIn"], ["seek", "seek"], ["lichess", "menu"], ["game", "game"], ["gamee", "menu"], ["", "menu"], [3, "menu"], [null, "menu"], [["offline"], "menu"]]) {
            loader.messageReceived(2, JSON.stringify(H.state({
                        "screen": value
                    })));
            compare(backend.state.screen, want, JSON.stringify(value));
        }
        const bare = H.state({});
        delete bare.screen;
        loader.messageReceived(2, JSON.stringify(bare));
        compare(backend.state.screen, "menu");
    }

    function test_a_good_state_passes_through_unchanged() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        const good = H.state({
            "status": "Stockfish is thinking…",
            "engine": "thinking",
            "moves": ["e4", "O-O", "exd8=Q+", "Nxe5#"],
            "lastMove": {
                "from": "e2",
                "to": "e4"
            },
            "promotionCorrection": {
                "square": "e8",
                "piece": "q"
            },
            "mismatchSquares": ["e4", "d5"],
            "gameInProgress": true,
            "check": "e8"
        });
        loader.messageReceived(2, JSON.stringify(good));
        for (const key in good)
            compare(backend.state[key], good[key], key);
    }

    // game-archive 6.1: the new fields are cleaned like the others.
    function test_the_archive_fields_have_safe_fallbacks() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        const send = message => loader.messageReceived(2, JSON.stringify(message));
        send({});
        compare(backend.state.recentCount, 0);
        compare(backend.state.recentUnreadable, false);
        compare(backend.state.recent, null);
        compare(backend.state.view, null);
        for (const bad of [-1, 1.5, "3", null, {}, [], true, 1e12]) {
            send({
                    "recentCount": bad
                });
            compare(backend.state.recentCount, 0, JSON.stringify(bad));
        }
        send({
                "recentCount": 12,
                "recentUnreadable": true
            });
        compare(backend.state.recentCount, 12);
        compare(backend.state.recentUnreadable, true);
        send({
                "recentUnreadable": "yes"
            });
        compare(backend.state.recentUnreadable, false);
    }

    function test_the_list_is_cleaned() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        const send = message => loader.messageReceived(2, JSON.stringify(message));
        const good = {
            "id": "0123456789abcdef",
            "title": "You won — checkmate",
            "detail": "Stockfish · 1800 · You played White · 4 moves"
        };
        send({
                "screen": "recent",
                "recent": {
                    "count": 3,
                    "page": 9,
                    "pages": 2,
                    "unreadable": 1,
                    "rows": [good, {
                            "id": "../save",
                            "title": "x",
                            "detail": "y"
                        }, {
                            "id": "0123456789ABCDEF"
                        }, null, 5, {
                            "id": 7
                        }, {
                            "id": "fedcba9876543210",
                            "title": 5,
                            "detail": "d".repeat(1000)
                        }]
                }
            });
        const r = backend.state.recent;
        compare(backend.state.screen, "recent");
        compare(r.page, 2, "a page beyond the last is the last");
        compare(r.pages, 2);
        compare(r.count, 3);
        compare(r.unreadable, false);
        compare(r.rows.length, 2, "rows without a good id are dropped");
        compare(r.rows[0], good);
        compare(r.rows[1].title, "");
        compare(r.rows[1].detail.length, 300);
        send({
                "screen": "recent",
                "recent": {
                    "rows": Array.from({
                        "length": 50
                    }, () => good)
                }
            });
        compare(backend.state.recent.rows.length, 8, "at most eight rows");
        compare(backend.state.recent.pages, 1);
        compare(backend.state.recent.page, 1);
        // Not a list at all: the screen falls back to the menu.
        for (const bad of [null, 5, "x", [], {}, {
                "rows": "no"
            }]) {
            send({
                    "screen": "recent",
                    "recent": bad
                });
            compare(backend.state.recent, null, JSON.stringify(bad));
            compare(backend.state.screen, "menu", JSON.stringify(bad));
        }
    }

    function test_the_view_is_cleaned_and_a_viewer_without_one_shows_the_menu() {
        const backend = makeBackend();
        const loader = loaderOf(backend);
        const send = message => loader.messageReceived(2, JSON.stringify(message));
        send({
                "screen": "review",
                "view": {
                    "kind": "archive",
                    "ply": 7,
                    "plies": 7
                }
            });
        compare(backend.state.screen, "review");
        compare(backend.state.view, {
                "kind": "archive",
                "ply": 7,
                "plies": 7,
                "mode": "viewer"
            });
        send({
                "view": {
                    "kind": "live",
                    "ply": 0,
                    "plies": 3
                }
            });
        compare(backend.state.view.kind, "live");
        for (const bad of [{
                    "kind": "archive",
                    "ply": 8,
                    "plies": 7
                }, {
                    "kind": "archive",
                    "ply": -1,
                    "plies": 7
                }, {
                    "kind": "archive",
                    "ply": 1.5,
                    "plies": 7
                }, {
                    "kind": "archive",
                    "ply": "1",
                    "plies": 7
                }, {
                    "kind": "archive",
                    "ply": 1,
                    "plies": 100000
                }, {
                    "kind": "sideways",
                    "ply": 1,
                    "plies": 7
                }, {
                    "ply": 1,
                    "plies": 7
                }, null, 5, "view", []]) {
            send({
                    "screen": "review",
                    "view": bad
                });
            compare(backend.state.view, null, JSON.stringify(bad));
            compare(backend.state.screen, "menu", JSON.stringify(bad));
        }
        // A viewer needs an archive view: a live one is not enough.
        send({
                "screen": "review",
                "view": {
                    "kind": "live",
                    "ply": 1,
                    "plies": 7
                }
            });
        compare(backend.state.screen, "menu");
        for (const screen of ["lichess", 7, null, "RECENT", ""]) {
            send({
                    "screen": screen
                });
            compare(backend.state.screen, "menu", JSON.stringify(screen));
        }
    }
}
