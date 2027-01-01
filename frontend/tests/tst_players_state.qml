pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "PlayersState"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: backendComponent

        Backend {}
    }

    Component {
        id: screenComponent

        GameScreenWithHeader {}
    }

    readonly property var goodSide: ({
            "name": "Stockfish",
            "kind": "engine",
            "rating": "1800",
            "captured": "qpp",
            "lead": 3,
            "clock": "9:58",
            "clockRunning": true
        })

    function receive(players, extra) {
        const backend = createTemporaryObject(backendComponent, testCase);
        const screen = createTemporaryObject(screenComponent, testCase, {
                "backend": backend
            });
        const loader = backend.children[0];
        const message = H.state(Object.assign({
                "screen": "offline"
            }, extra || {}));
        if (players !== undefined)
            message.players = players;
        else
            delete message.players;
        loader.messageReceived(2, JSON.stringify(message));
        verify(screen !== null);
        return backend.state.players;
    }

    function test_a_good_players_object_is_kept_as_it_is() {
        const p = receive({
                "white": goodSide,
                "black": {
                    "name": "You",
                    "kind": "person",
                    "rating": "",
                    "captured": "",
                    "lead": 0,
                    "clock": "",
                    "clockRunning": false
                }
            });
        compare(p.white, goodSide);
        compare(p.black.name, "You");
    }

    function test_a_missing_or_wrong_players_gives_the_defaults() {
        const asWhite = {
            "name": "You",
            "kind": "person",
            "rating": "",
            "captured": "",
            "lead": 0,
            "clock": "",
            "clockRunning": false
        };
        const other = Object.assign({}, asWhite, {
                "name": "Opponent"
            });
        for (const odd of [undefined, null, "text", 7, [], [1, 2], {}, {
                "white": 5,
                "black": "x"
            }]) {
            const p = receive(odd);
            compare(p.white, asWhite, JSON.stringify(odd));
            compare(p.black, other, JSON.stringify(odd));
        }
        // The user as Black: the defaults name the other side `Opponent`.
        const p = receive(undefined, {
                "userColour": "black"
            });
        compare(p.white.name, "Opponent");
        compare(p.black.name, "You");
    }

    function test_hostile_values_are_cut_to_the_bounds() {
        const lots = "x".repeat(5000);
        const p = receive({
                "white": {
                    "name": lots,
                    "kind": 7,
                    "rating": lots,
                    "captured": "zzz",
                    "lead": -4,
                    "clock": "<script>",
                    "clockRunning": "yes"
                },
                "black": {
                    "name": 5,
                    "kind": "robot",
                    "captured": "QRBNPqrbnpQRBNPq",
                    "lead": 1e9,
                    "clock": "0123456789:",
                    "clockRunning": 1
                }
            });
        compare(p.white.name.length, 40);
        compare(p.white.kind, "person");
        compare(p.white.rating.length, 20);
        compare(p.white.captured, "");
        compare(p.white.lead, 0);
        compare(p.white.clock, "");
        compare(p.white.clockRunning, false);
        compare(p.black.name, "Opponent");
        compare(p.black.kind, "person");
        compare(p.black.captured, "");
        compare(p.black.lead, 0);
        compare(p.black.clock, "");
        compare(p.black.clockRunning, false);
    }

    function test_the_limits_themselves_are_accepted() {
        const p = receive({
                "white": {
                    "name": "n".repeat(40),
                    "captured": "QRRBBNNPPPPPPPP",
                    "lead": 39,
                    "clock": "0123456789"
                },
                "black": {
                    "lead": 1.5,
                    "clockRunning": true
                }
            });
        compare(p.white.name.length, 40);
        compare(p.white.captured.length, 15);
        compare(p.white.lead, 39);
        compare(p.white.clock, "0123456789");
        compare(p.black.lead, 0);
        compare(p.black.clockRunning, true);
    }
}
