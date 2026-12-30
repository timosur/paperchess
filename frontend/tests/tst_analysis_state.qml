pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

// game-analysis 7.1: the analysis fields of the state message are cleaned like the others, and
// a mark that is not usable leaves the plain viewer.
TestCase {
    id: testCase

    name: "AnalysisState"
    when: windowShown
    visible: true

    Component {
        id: backendComponent

        Backend {}
    }

    // The state after one message, through Backend.qml's own cleaning.
    function after(overrides) {
        const backend = createTemporaryObject(backendComponent, testCase);
        backend.children[0].messageReceived(2, JSON.stringify(H.state(overrides)));
        return backend.state;
    }

    function archive(overrides) {
        return Object.assign({
            "screen": "review",
            "moves": ["e4", "e5", "Nf3"],
            "view": {
                "kind": "archive",
                "ply": 2,
                "plies": 3
            }
        }, overrides);
    }

    function test_the_fields_have_safe_fallbacks() {
        const bare = H.state({});
        for (const key of ["analysis", "marks", "mark", "marksView"])
            delete bare[key];
        const backend = createTemporaryObject(backendComponent, testCase);
        backend.children[0].messageReceived(2, JSON.stringify(bare));
        compare(backend.state.analysis, null);
        compare(backend.state.marks, []);
        compare(backend.state.mark, null);
        compare(backend.state.marksView, null);
    }

    function test_a_good_analysis_passes_through() {
        const a = H.analysis({
            "state": "running",
            "done": 12,
            "total": 31,
            "secondsLeft": 40,
            "counts": { "inaccuracy": 1, "mistake": 2, "blunder": 3 },
            "marks": 6,
            "evaluation": { "text": "+0.4", "percent": 54.5 },
            "markIndex": 1,
            "markedPlies": [2, 7]
        });
        compare(after(archive({ "analysis": a })).analysis, a);
    }

    function test_an_unknown_analysis_state_is_none() {
        for (const bad of ["paused", 5, null, {}, ["done"]])
            compare(after(archive({ "analysis": H.analysis({ "state": bad }) })).analysis.state, "none");
    }

    function test_counts_and_times_that_are_not_whole_numbers_fall_back() {
        const a = after(archive({
            "analysis": H.analysis({
                "done": -3,
                "total": 1.5,
                "secondsLeft": -1,
                "counts": { "inaccuracy": -1, "mistake": "2", "blunder": 1e9 },
                "marks": null,
                "canStart": "yes",
                "evaluation": { "text": "+1.0", "percent": 140 },
                "markIndex": -1,
                "markedPlies": [1, -2, "x", 3.5, 4]
            })
        })).analysis;
        compare(a.done, 0);
        compare(a.total, 0);
        compare(a.secondsLeft, null);
        compare(a.counts, { "inaccuracy": 0, "mistake": 0, "blunder": 0 });
        compare(a.marks, 0);
        compare(a.canStart, false);
        compare(a.evaluation, null);
        compare(a.markIndex, null);
        compare(a.markedPlies, [1, 4]);
    }

    function test_an_analysis_that_is_not_an_object_is_none_at_all() {
        for (const bad of ["running", 3, [], true])
            compare(after(archive({ "analysis": bad })).analysis, null);
    }

    function test_a_good_mark_passes_through() {
        const m = H.mark();
        const s = after(archive({
            "marks": [m],
            "mark": m,
            "view": { "kind": "archive", "ply": 2, "plies": 3, "mode": "mistakes" }
        }));
        compare(s.mark, m);
        compare(s.marks, [m]);
        compare(s.view.mode, "mistakes");
    }

    function test_a_mark_with_a_move_that_is_not_two_squares_is_dropped() {
        const bad = [
            { "playedUci": "g1" },
            { "playedUci": "g1i3" },
            { "bestUci": 7 },
            { "bestUci": "b1c3c3" },
            { "fen": "nonsense" },
            { "class": "terrible" },
            { "symbol": "!!" },
            { "ply": -1 },
            { "number": 0 },
            { "san": "" },
            { "bestSan": {} }
        ];
        for (const change of bad) {
            const s = after(archive({
                "mark": H.mark(change),
                "marks": [H.mark(change), H.mark()]
            }));
            compare(s.mark, null, JSON.stringify(change));
            compare(s.marks, [H.mark()], "only the good mark stays");
        }
        compare(after(archive({ "mark": "e2e4" })).mark, null);
    }

    function test_the_view_mode_is_viewer_unless_it_says_mistakes() {
        for (const mode of [undefined, "x", 3, null])
            compare(after(archive({ "view": { "kind": "archive", "ply": 1, "plies": 3, "mode": mode } })).view.mode, "viewer");
        compare(after(archive({ "view": { "kind": "live", "ply": 1, "plies": 3, "mode": "mistakes" } })).view.mode, "viewer");
    }

    function list(overrides) {
        return Object.assign({
            "page": 1,
            "pages": 2,
            "count": 11,
            "rows": [
                { "index": 0, "title": "2. Nf3??  Blunder", "detail": "You had +0.4, now −5.2 · better Nc3" }
            ],
            "empty": ""
        }, overrides);
    }

    function test_a_good_list_page_passes_through() {
        const l = list();
        compare(after(archive({ "screen": "marks", "marksView": l })).marksView, l);
    }

    function test_a_list_page_is_cleaned() {
        const rows = [];
        for (let i = 0; i < 20; i++)
            rows.push({ "index": i, "title": "t", "detail": "d" });
        rows.push({ "index": -1, "title": "x", "detail": "y" });
        const v = after(archive({
            "screen": "marks",
            "marksView": list({ "rows": rows, "page": 9, "pages": 2, "count": -4, "empty": 5 })
        })).marksView;
        compare(v.rows.length, 8);
        compare(v.page, 2);
        compare(v.count, 0);
        compare(v.empty, "");
        const dropped = after(archive({
            "screen": "marks",
            "marksView": list({ "rows": [{ "index": "x", "title": "t", "detail": "d" }, 7, null] })
        })).marksView;
        compare(dropped.rows, []);
    }

    function test_the_list_screen_needs_a_list_and_an_archived_game() {
        compare(after(archive({ "screen": "marks", "marksView": list() })).screen, "marks");
        compare(after(archive({ "screen": "marks", "marksView": null })).screen, "menu");
        compare(after(archive({ "screen": "marks", "marksView": { "rows": 3 } })).screen, "menu");
        compare(after(archive({ "screen": "marks", "marksView": list(), "view": null })).screen, "menu");
    }

    function test_marked_moves_keep_their_symbols() {
        compare(after(archive({ "moves": ["e4", "e5", "Nf3??", "Nc6?!", "Bxf7+?"] })).moves, ["e4", "e5", "Nf3??", "Nc6?!", "Bxf7+?"]);
    }
}
