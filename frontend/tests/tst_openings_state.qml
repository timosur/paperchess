pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// opening-library 3.1: the catalogue fields of the state message are cleaned like the others.
TestCase {
    id: testCase

    name: "OpeningsState"
    when: windowShown
    visible: true

    Component {
        id: backendComponent

        Backend {}
    }

    readonly property string afterE4: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"

    function good() {
        return {
            "id": "italian-game",
            "name": "Italian Game",
            "eco": "C50",
            "side": "white",
            "san": ["e4", "e5", "Nf3"],
            "ply": 1,
            "fen": afterE4,
            "mark": {
                "from": "e2",
                "to": "e4"
            },
            "idea": "A text."
        };
    }

    // The state after one message, through Backend.qml's own cleaning.
    function after(overrides) {
        const backend = createTemporaryObject(backendComponent, testCase);
        backend.children[0].messageReceived(2, JSON.stringify(H.state(overrides)));
        return backend.state;
    }

    function test_the_fields_have_safe_fallbacks() {
        const bare = H.state({});
        delete bare.openings;
        delete bare.openingsSide;
        delete bare.opening;
        const backend = createTemporaryObject(backendComponent, testCase);
        backend.children[0].messageReceived(2, JSON.stringify(bare));
        compare(backend.state.openings, []);
        compare(backend.state.openingsSide, "white");
        compare(backend.state.opening, null);
    }

    function test_a_good_opening_passes_through() {
        const s = after({
                "screen": "opening",
                "openingsSide": "black",
                "opening": good()
            });
        compare(s.screen, "opening");
        compare(s.openingsSide, "black");
        compare(s.opening, good());
    }

    function test_a_bad_side_becomes_white() {
        for (const bad of ["green", 3, null, ["black"]])
            compare(after({
                        "openingsSide": bad
                    }).openingsSide, "white", JSON.stringify(bad));
    }

    function test_the_list_drops_bad_rows_and_is_empty_when_it_is_not_a_list() {
        const row = {
            "id": "french-defense",
            "name": "French Defense",
            "eco": "C00",
            "side": "black"
        };
        const rows = [row, {
                "id": "Bad Id",
                "name": "x",
                "eco": "C00"
            }, {
                "id": "a",
                "name": "x",
                "eco": "Z99"
            }, {
                "id": "b",
                "name": "",
                "eco": "C00"
            }, 5, null, "s"];
        compare(after({
                "screen": "openings",
                "openings": rows
            }).openings, [row]);
        for (const bad of [null, "rows", 4, {}, true])
            compare(after({
                        "openings": bad
                    }).openings, [], JSON.stringify(bad));
        const many = [];
        for (let i = 0; i < 40; i++)
            many.push(row);
        compare(after({
                "openings": many
            }).openings.length, 14);
        compare(after({
                "screen": "openings",
                "openings": []
            }).screen, "openings", "an empty list still shows the list screen");
    }

    function test_a_bad_opening_is_null_and_its_screen_falls_back_to_the_menu() {
        const cases = [];
        const mutate = (key, value) => {
            const o = good();
            o[key] = value;
            cases.push(o);
        };
        mutate("id", "No Good");
        mutate("eco", "Z99");
        mutate("san", []);
        mutate("san", "e4");
        mutate("ply", 4);
        mutate("ply", -1);
        mutate("ply", 1.5);
        mutate("ply", "1");
        mutate("fen", "nonsense");
        cases.push(null, 7, "x", []);
        const tooLong = [];
        for (let i = 0; i < 25; i++)
            tooLong.push("e4");
        mutate("san", tooLong);
        for (const bad of cases) {
            const s = after({
                    "screen": "opening",
                    "opening": bad
                });
            compare(s.opening, null, JSON.stringify(bad));
            compare(s.screen, "menu", JSON.stringify(bad));
        }
    }

    function test_a_bad_mark_is_dropped_and_bad_moves_become_question_marks() {
        const o = good();
        o.mark = {
            "from": "z9",
            "to": "e4"
        };
        o.san = ["e4", "<b>", "Nf3"];
        const s = after({
                "screen": "opening",
                "opening": o
            });
        compare(s.opening.mark, null);
        compare(s.opening.san, ["e4", "?", "Nf3"]);
    }

    function test_an_unknown_screen_stays_the_menu() {
        compare(after({
                "screen": "puzzle"
            }).screen, "menu");
        compare(after({
                "screen": "openings"
            }).screen, "openings");
    }
}
