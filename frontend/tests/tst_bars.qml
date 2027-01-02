pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// The player bars of the game screen (game-screen-players section 4): who is where, what a bar
// shows, and that a bar takes no touch.
TestCase {
    id: testCase

    name: "Bars"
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
        id: screenComponent

        GameScreenWithHeader {}
    }

    function makeScreen(state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": fake
            });
        verify(screen !== null, "GameScreen did not load");
        return screen;
    }

    // A screen fed through the real Backend, so that State.js cleans the message.
    function makeCleaned(message) {
        const backend = createTemporaryObject(backendComponent, testCase);
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": backend
            });
        backend.children[0].messageReceived(2, JSON.stringify(message));
        return screen;
    }

    function bar(screen, which) {
        return H.find(screen, which === "top" ? "barTop" : "barBottom");
    }

    function part(screen, which, name) {
        return H.find(bar(screen, which), name);
    }

    function pieces(screen, which) {
        return part(screen, which, "barCaptured").children.filter(c => c.source !== undefined).map(c => String(c.source).split("/").pop());
    }

    // Spec scenario "Against Stockfish at the start"
    function test_against_stockfish_at_the_start() {
        const screen = makeScreen(H.state({}));
        compare(part(screen, "top", "barName").text, "Stockfish");
        compare(part(screen, "top", "barRating").text, "1800");
        compare(String(part(screen, "top", "barAvatar").source).split("/").pop(), "avatar-engine.png");
        compare(part(screen, "bottom", "barName").text, "You");
        verify(!part(screen, "bottom", "barRating").visible);
        compare(String(part(screen, "bottom", "barAvatar").source).split("/").pop(), "avatar-person.png");
        for (const which of ["top", "bottom"]) {
            compare(pieces(screen, which).length, 0);
            verify(!part(screen, which, "barLead").visible);
            verify(!part(screen, which, "barClock").visible);
        }
    }

    // Spec scenario "The user plays Black"
    function test_the_user_plays_black() {
        const screen = makeScreen(H.state({
                "userColour": "black",
                "orientation": "black",
                "players": H.players({
                    "white": {
                        "name": "Stockfish",
                        "kind": "engine",
                        "rating": "1800"
                    },
                    "black": {
                        "name": "You",
                        "kind": "person",
                        "rating": ""
                    }
                })
            }));
        compare(part(screen, "top", "barName").text, "Stockfish");
        compare(part(screen, "bottom", "barName").text, "You");
    }

    // Spec scenario "The board is flipped": the bars swap with their pieces, leads and clocks.
    function test_the_board_is_flipped() {
        const players = H.players({
            "white": {
                "captured": "pp",
                "lead": 2,
                "clock": "9:58",
                "clockRunning": true
            },
            "black": {
                "captured": "N",
                "clock": "0:09.8"
            }
        });
        const screen = makeScreen(H.state({
                "players": players
            }));
        compare(part(screen, "bottom", "barName").text, "You");
        compare(pieces(screen, "bottom"), ["small-bP.png", "small-bP.png"]);
        compare(part(screen, "bottom", "barLead").text, "+2");
        compare(part(screen, "bottom", "barClockText").text, "9:58");
        compare(part(screen, "top", "barClockText").text, "0:09.8");
        screen.backend.state = H.state({
                "orientation": "black",
                "players": players
            });
        compare(part(screen, "top", "barName").text, "You");
        compare(pieces(screen, "top"), ["small-bP.png", "small-bP.png"]);
        compare(part(screen, "top", "barLead").text, "+2");
        compare(part(screen, "top", "barClockText").text, "9:58");
        compare(part(screen, "bottom", "barName").text, "Stockfish");
        compare(pieces(screen, "bottom"), ["small-wN.png"]);
        compare(part(screen, "bottom", "barClockText").text, "0:09.8");
    }

    // Spec scenario "The rating is text from the backend"
    function test_the_rating_is_text_from_the_backend() {
        const screen = makeScreen(H.state({
                "players": H.players({
                    "black": {
                        "rating": "≈1800"
                    }
                })
            }));
        compare(part(screen, "top", "barRating").text, "≈1800");
        verify(part(screen, "top", "barRating").visible);
        compare(part(screen, "top", "barName").text, "Stockfish");
    }

    // Spec scenario "A capture": one pawn and `+1` in the bar of the side that took it.
    function test_a_capture_shows_the_piece_and_the_lead() {
        const screen = makeScreen(H.state({
                "players": H.players({
                    "white": {
                        "captured": "p",
                        "lead": 1
                    }
                })
            }));
        compare(pieces(screen, "bottom"), ["small-bP.png"]);
        compare(part(screen, "bottom", "barLead").text, "+1");
        verify(part(screen, "bottom", "barLead").visible);
        compare(pieces(screen, "top").length, 0);
        verify(!part(screen, "top", "barLead").visible);
    }

    // Spec scenario "Equal trades": both bars show a knight and no lead.
    function test_equal_trades_show_no_lead() {
        const screen = makeScreen(H.state({
                "players": H.players({
                    "white": {
                        "captured": "n"
                    },
                    "black": {
                        "captured": "N"
                    }
                })
            }));
        compare(pieces(screen, "bottom"), ["small-bN.png"]);
        compare(pieces(screen, "top"), ["small-wN.png"]);
        verify(!part(screen, "bottom", "barLead").visible);
        verify(!part(screen, "top", "barLead").visible);
    }

    // Spec scenario "Long and hostile texts"
    function test_long_and_hostile_texts() {
        const lots = "x".repeat(5000);
        const hostile = [
            {
                "white": {
                    "name": lots,
                    "kind": 7,
                    "captured": "zzz",
                    "lead": -4,
                    "clock": "<script>"
                },
                "black": {
                    "name": lots,
                    "lead": 1e9,
                    "rating": lots,
                    "clock": "9:58"
                }
            },
            "text",
            [1, 2],
            null
        ];
        for (const players of hostile) {
            const screen = makeCleaned(H.state({
                    "screen": "offline",
                    "players": players
                }));
            for (const which of ["top", "bottom"]) {
                const name = part(screen, which, "barName");
                verify(name.text.length <= 40, name.text.length);
                verify(name.x + name.width <= (part(screen, which, "barClock").visible ? 1000 : 1380), "the name is elided before the clock box or the bar's end");
                compare(pieces(screen, which).length, 0);
                verify(!part(screen, which, "barLead").visible);
            }
            compare(String(part(screen, "bottom", "barAvatar").source).split("/").pop(), "avatar-person.png");
        }
        // No players at all: the defaults, never an error.
        const bare = H.state({
            "screen": "offline"
        });
        delete bare.players;
        const screen = makeCleaned(bare);
        compare(part(screen, "bottom", "barName").text, "You");
        compare(part(screen, "top", "barName").text, "Opponent");
    }

    // Spec scenario "Touching a bar"
    function test_touching_a_bar_sends_nothing() {
        const screen = makeScreen(H.state({}));
        const loader = screen.backend;
        compare(loader.commands.length, 0);
        for (const which of ["top", "bottom"]) {
            const b = bar(screen, which);
            for (const x of [60, 400, 1200]) {
                const p = b.mapToItem(testCase, x, 48);
                mouseClick(testCase, p.x, p.y);
            }
        }
        compare(H.find(screen, "board").selected, "");
        compare(loader.commands.length, 0);
    }

    // Spec scenario "Engine and person"
    function test_engine_and_person_have_different_drawn_avatars() {
        const screen = makeScreen(H.state({}));
        const engine = String(part(screen, "top", "barAvatar").source);
        const person = String(part(screen, "bottom", "barAvatar").source);
        verify(engine !== person);
        // Spec scenario "No network": the pictures are the app's own files.
        for (const source of [engine, person]) {
            verify(!source.startsWith("http"), source);
            verify(source.endsWith(".png"), source);
        }
        tryCompare(part(screen, "top", "barAvatar"), "status", Image.Ready);
        tryCompare(part(screen, "bottom", "barAvatar"), "status", Image.Ready);
    }

    // Spec scenario "No clock offline"
    function test_no_clock_offline() {
        const screen = makeScreen(H.state({}));
        for (const which of ["top", "bottom"])
            verify(!part(screen, which, "barClock").visible);
    }

    // Spec scenario "A running clock"
    function test_a_running_clock_is_white_on_black_at_the_fixed_place() {
        const screen = makeScreen(H.state({
                "players": H.players({
                    "black": {
                        "clock": "9:58",
                        "clockRunning": true
                    },
                    "white": {
                        "clock": "10:00"
                    }
                })
            }));
        const running = part(screen, "top", "barClock");
        verify(running.visible);
        compare(running.x, 1020);
        compare(running.width, 360);
        compare(running.height, 96);
        compare(part(screen, "top", "barClockText").text, "9:58");
        compare(String(running.color), "#000000");
        compare(String(part(screen, "top", "barClockText").color), "#ffffff");
        const plain = part(screen, "bottom", "barClock");
        verify(plain.visible);
        compare(String(plain.color), "#ffffff");
        compare(String(part(screen, "bottom", "barClockText").color), "#000000");
    }

    // Spec scenario "Hostile clock text": no clock box for a clock that is not digits, `:` and `.`.
    function test_a_hostile_clock_text_draws_no_box() {
        for (const clock of ["0123456789:.x", "<script>", "12:34:56.789"]) {
            const screen = makeCleaned(H.state({
                    "screen": "offline",
                    "players": H.players({
                        "black": {
                            "clock": clock
                        }
                    })
                }));
            verify(!part(screen, "top", "barClock").visible, clock);
        }
    }

    // A long name is elided and the rating keeps its place after it (design decision 1).
    function test_a_long_name_is_elided_before_the_rating_and_the_clock() {
        const name = "n".repeat(40);
        const screen = makeScreen(H.state({
                "players": H.players({
                    "black": {
                        "name": name,
                        "rating": "1832",
                        "clock": "9:58"
                    }
                })
            }));
        const nameItem = part(screen, "top", "barName");
        const rating = part(screen, "top", "barRating");
        verify(nameItem.truncated);
        verify(rating.x >= nameItem.x + nameItem.width + 16);
        verify(rating.x + rating.width <= 1000);
        verify(!rating.truncated);
    }

    // Spec scenario "The longest texts fit" of the layout requirement.
    function test_the_longest_texts_fit() {
        const text = "Board and game do not match: a1, b1, c1, d1, e1, f1, g1, h1. Move the pieces to match, or play on the screen.";
        const side = {
            "name": "N".repeat(40),
            "rating": "1832",
            "captured": "QRRBBNNPPPPPPPP",
            "lead": 39
        };
        const screen = makeScreen(H.state({
                "status": text,
                "notice": "The game could not be saved. Play continues.  ·  The USB port could not be switched.",
                "players": H.players({
                    "white": side,
                    "black": side
                })
            }));
        compare(H.find(screen, "statusLine").height, 86);
        verify(!H.find(screen, "statusLine").truncated);
        verify(!H.find(screen, "noticeLine").truncated);
        for (const which of ["top", "bottom"]) {
            const b = bar(screen, which);
            const captured = part(screen, which, "barCaptured");
            const lead = part(screen, which, "barLead");
            compare(pieces(screen, which).length, 15);
            verify(lead.visible);
            verify(lead.x + lead.implicitWidth <= 1000, "captured pieces and lead fit left of x 1000: " + (lead.x + lead.implicitWidth));
            verify(captured.x + captured.width <= lead.x);
            compare(b.height, 96);
            verify(part(screen, which, "barName").x + part(screen, which, "barName").width <= 1380);
        }
        compare(H.find(screen, "statusLine").y + H.find(screen, "statusLine").height <= H.find(screen, "noticeLine").y, true);
        verify(H.find(screen, "noticeLine").y + 44 <= bar(screen, "top").y);
    }
}
