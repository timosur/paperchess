pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "../Texts.js" as Texts
import "Helpers.js" as H

// The opening catalogue screens and the menu button (opening-library, sections 3.2 to 3.4).
TestCase {
    id: testCase

    name: "Openings"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: listComponent

        OpeningsScreen {}
    }

    Component {
        id: detailComponent

        OpeningScreen {}
    }

    Component {
        id: menuComponent

        MenuScreen {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function make(component, state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(component, testCase, {
                "backend": fake
            });
    }

    function rows(n, side) {
        const out = [];
        for (let i = 0; i < n; i++)
            out.push({
                    "id": "opening-" + i,
                    "name": "Sicilian Defense: Najdorf Variation",
                    "eco": "B90",
                    "side": side || "white"
                });
        return out;
    }

    function listState(n, side) {
        return H.state({
                "screen": "openings",
                "openingsSide": side || "white",
                "openings": rows(n, side)
            });
    }

    readonly property string afterE4: "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
    readonly property string afterE5: "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    readonly property string afterNf3: "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
    readonly property var line: ["e4", "e5", "Nf3", "Nc6", "Bc4"]
    readonly property string idea: "The bishop lands on the active c4 square and eyes the f7 point, which only the king defends. Black usually answers with Bc5, and both sides castle early while the center is contested with d3 or c3."

    function detailState(ply, fen, mark, extra) {
        return H.state(Object.assign({
                "screen": "opening",
                "orientation": "white",
                "opening": {
                    "id": "italian-game",
                    "name": "Italian Game",
                    "eco": "C50",
                    "side": "white",
                    "san": line,
                    "ply": ply,
                    "fen": fen,
                    "mark": mark,
                    "idea": idea
                }
            }, extra || {}));
    }

    function overlap(a, b) {
        return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
    }

    function noOverlap(root, names) {
        const items = names.map(n => {
                const it = H.find(root, n);
                verify(it !== null, n);
                verify(it.visible, n + " is not visible");
                return it;
            });
        for (let i = 0; i < items.length; i++) {
            verify(items[i].x >= 0 && items[i].y >= 0 && items[i].x + items[i].width <= root.width && items[i].y + items[i].height <= root.height, names[i] + " is outside the screen");
            for (let j = i + 1; j < items.length; j++)
                verify(!overlap(items[i], items[j]), names[i] + " overlaps " + names[j]);
        }
    }

    // ---- the list ----

    // Spec scenarios "Open the list" and "Switch side"
    function test_the_list_shows_the_title_the_sides_and_the_rows() {
        const s = make(listComponent, listState(3));
        verify(s.visible);
        compare(H.find(s, "openingsTitle").text, "Openings");
        compare(H.find(s, "openings-white").label, "For White");
        compare(H.find(s, "openings-black").label, "For Black");
        verify(H.find(s, "openings-white").chosen);
        verify(!H.find(s, "openings-black").chosen);
        compare(H.find(s, "openings-row-name-0").text, "Sicilian Defense: Najdorf Variation");
        compare(H.find(s, "openings-row-eco-2").text, "B90");
        verify(!H.find(s, "openings-row-3").visible);
        verify(!H.find(s, "openingsEmpty").visible);
        compare(H.find(s, "openings-menu").label, "Back to menu");
    }

    function test_the_taps_send_the_commands() {
        const s = make(listComponent, listState(3));
        mouseClick(H.find(s, "openings-black"));
        mouseClick(H.find(s, "openings-white"));
        mouseClick(H.find(s, "openings-row-1"));
        mouseClick(H.find(s, "openings-row-9"));
        mouseClick(H.find(s, "openings-menu"));
        compare(s.backend.commands, [
                {
                    "cmd": "openingsSide",
                    "side": "black"
                },
                {
                    "cmd": "openingsSide",
                    "side": "white"
                },
                {
                    "cmd": "openOpening",
                    "id": "opening-1"
                },
                {
                    "cmd": "menu"
                }
            ]);
    }

    function test_the_chosen_side_is_white_on_black_and_a_side_change_marks_only_tabs_and_list() {
        const s = make(listComponent, listState(3));
        compare(s.dirty, {
                "tabs": true,
                "list": true
            });
        s.backend.state = listState(4, "black");
        verify(H.find(s, "openings-black").chosen);
        verify(!H.find(s, "openings-white").chosen);
        compare(s.dirty, {
                "tabs": true,
                "list": true
            });
        s.backend.state = listState(4, "black");
        compare(s.dirty, {
                "tabs": false,
                "list": false
            });
    }

    // Spec scenario "The data file is damaged"
    function test_an_empty_list_says_so() {
        const s = make(listComponent, listState(0));
        verify(H.find(s, "openingsEmpty").visible);
        compare(H.find(s, "openingsEmpty").text, "No openings could be loaded.");
        mouseClick(H.find(s, "openings-menu"));
        compare(s.backend.commands, [
                {
                    "cmd": "menu"
                }
            ]);
    }

    // Spec scenario "List layout"
    function test_the_list_fits_1404_by_1872_with_14_rows() {
        const s = make(listComponent, listState(14));
        const names = ["openingsTitle", "openings-white", "openings-black", "openings-menu"];
        for (let i = 0; i < 14; i++)
            names.push("openings-row-" + i);
        noOverlap(s, names);
        for (let i = 0; i < 14; i++) {
            const row = H.find(s, "openings-row-" + i);
            verify(row.height >= 100);
            const name = H.find(s, "openings-row-name-" + i);
            const eco = H.find(s, "openings-row-eco-" + i);
            verify(!name.truncated, "the longest name is cut off");
            verify(name.x + name.width <= eco.x, "name and ECO overlap");
        }
        for (const b of ["openings-white", "openings-black", "openings-menu"]) {
            verify(H.find(s, b).width >= 120 && H.find(s, b).height >= 100);
        }
        const last = H.find(s, "openings-row-13");
        verify(last.y + last.height <= H.find(s, "openings-menu").y);
    }

    function test_the_list_is_hidden_on_other_screens_and_sends_nothing_before_a_state() {
        compare(make(listComponent, H.state({})).visible, false);
        const s = make(listComponent, null);
        compare(s.visible, false);
        mouseClick(H.find(s, "openings-black"));
        compare(s.backend.commands, []);
    }

    // ---- the detail ----

    // Spec scenarios "Open an opening" and "An opening for Black"
    function test_the_detail_at_the_start_has_grey_back_and_start() {
        const s = make(detailComponent, detailState(0, H.START_FEN, null));
        verify(s.visible);
        compare(H.find(s, "openingName").text, "Italian Game");
        compare(H.find(s, "openingSubtitle").text, "C50 · For White");
        compare(H.find(s, "openingIdea").text, idea);
        compare(H.find(s, "openingBoard").orientation, "white");
        compare(H.find(s, "openingBoard").width, 1080);
        verify(!H.find(s, "opening-back").active);
        verify(!H.find(s, "opening-start").active);
        verify(H.find(s, "opening-forward").active);
        const texts = s.tokens.map(t => t.text);
        compare(texts[0], "Start position");
        mouseClick(H.find(s, "opening-back"));
        mouseClick(H.find(s, "opening-start"));
        compare(s.backend.commands, [], "grey buttons send nothing");
    }

    function test_an_opening_for_black_has_black_at_the_bottom() {
        const o = detailState(0, H.START_FEN, null);
        o.opening.side = "black";
        const s = make(detailComponent, o);
        compare(H.find(s, "openingBoard").orientation, "black");
        compare(H.find(s, "openingSubtitle").text, "C50 · For Black");
    }

    // Spec scenario "Step forward and back"
    function test_the_step_buttons_send_the_ply() {
        const s = make(detailComponent, detailState(2, afterE5, {
                "from": "e7",
                "to": "e5"
            }));
        mouseClick(H.find(s, "opening-forward"));
        mouseClick(H.find(s, "opening-back"));
        mouseClick(H.find(s, "opening-start"));
        mouseClick(H.find(s, "opening-list"));
        compare(s.backend.commands, [
                {
                    "cmd": "openingPly",
                    "ply": 3
                },
                {
                    "cmd": "openingPly",
                    "ply": 1
                },
                {
                    "cmd": "openingPly",
                    "ply": 0
                },
                {
                    "cmd": "openings"
                }
            ]);
        const current = s.tokens.filter(t => t.current).map(t => t.text);
        compare(current, ["e5"], "the second move is the marked one");
        verify(H.find(s, "square-e5").children.some(c => c.objectName === "mark-last" && c.visible));
    }

    // A tap on a square does nothing
    function test_a_square_tap_sends_nothing() {
        const s = make(detailComponent, detailState(0, H.START_FEN, null));
        mouseClick(H.find(s, "square-e2"));
        mouseClick(H.find(s, "square-e4"));
        compare(s.backend.commands, []);
        compare(H.find(s, "openingBoard").selected, "");
    }

    // Spec scenario "The end of the line"
    function test_the_end_of_the_line_is_said_and_forward_is_grey() {
        const s = make(detailComponent, detailState(5, afterNf3, {
                "from": "f1",
                "to": "c4"
            }));
        const texts = s.tokens.map(t => t.text);
        compare(texts[texts.length - 1], "· End of the line");
        verify(!H.find(s, "opening-forward").active);
        verify(H.find(s, "opening-back").active);
        mouseClick(H.find(s, "opening-forward"));
        compare(s.backend.commands, []);
    }

    // Spec scenario "Only what changed is redrawn"
    function test_a_quiet_step_marks_two_squares_the_old_marks_line_and_buttons() {
        const s = make(detailComponent, detailState(2, afterE5, {
                "from": "e7",
                "to": "e5"
            }));
        compare(s.dirty.squares.length, 64, "the first draw is everything");
        s.backend.state = detailState(3, afterNf3, {
                "from": "g1",
                "to": "f3"
            });
        compare(s.dirty.squares.slice().sort(), ["e5", "e7", "f3", "g1"]);
        compare(s.dirty.line, true);
        compare(s.dirty.buttons, true);
        s.backend.state = detailState(3, afterNf3, {
                "from": "g1",
                "to": "f3"
            });
        compare(s.dirty, {
                "squares": [],
                "line": false,
                "buttons": false
            });
    }

    // Spec scenario "Detail layout": the longest line and the longest idea text of the catalogue
    function test_the_detail_fits_with_the_longest_line_and_text() {
        const longLine = ["e4", "c5", "Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6", "Be3", "e5", "Nb3", "Be6", "f3", "Be7", "Qd2", "O-O", "O-O-O", "Nbd7", "g4", "b5", "g5", "b4"];
        const longIdea = "Black pins the c3 knight with the bishop, making development awkward and threatening to double the pawns after Bxc3. White often answers e3 and accepts the doubled pawns, or breaks the pin with Bd2; Black plays for a small, lasting edge. Black pins the c3 knight with the bishop, making development awkward and threatening to double the pawns after Bxc3.".substring(0, 300);
        const o = detailState(24, H.START_FEN, {
                "from": "g4",
                "to": "g5"
            });
        o.opening.san = longLine;
        o.opening.idea = longIdea;
        o.opening.name = "Sicilian Defense: Najdorf Variation";
        const s = make(detailComponent, o);
        noOverlap(s, ["openingName", "openingSubtitle", "openingBoard", "openingLine", "opening-back", "opening-forward", "opening-start", "openingIdea", "opening-list"]);
        const line = H.find(s, "openingLine");
        let bottom = 0;
        let count = 0;
        for (let i = 0; i < line.children.length; i++) {
            const kid = line.children[i];
            if (kid.objectName === "lineToken") {
                count++;
                bottom = Math.max(bottom, kid.y + kid.height);
            }
        }
        verify(count > 0);
        verify(bottom <= line.height, "the line needs more than two lines: " + bottom);
        const idea = H.find(s, "openingIdea");
        verify(idea.lineCount <= 5, "the idea needs " + idea.lineCount + " lines");
        verify(!idea.truncated, "the idea text is cut off");
        verify(idea.contentHeight <= idea.height);
        for (const b of ["opening-back", "opening-forward", "opening-start", "opening-list"])
            verify(H.find(s, b).width >= 120 && H.find(s, b).height >= 100);
        const name = H.find(s, "openingName");
        verify(name.contentWidth <= name.width);
    }

    function test_a_missing_opening_shows_nothing() {
        compare(make(detailComponent, H.state({
                    "screen": "opening"
                })).visible, false);
    }

    // ---- the menu and Main ----

    // Spec scenarios "The Openings button" and "A game in progress" (the button side)
    function test_the_menu_button_sends_openings_also_with_a_game_in_progress() {
        const m = make(menuComponent, H.state({
                "gameInProgress": true,
                "moves": ["e4", "e5"]
            }));
        const b = H.find(m, "menu-openings");
        compare(b.label, "Openings");
        compare(b.width, 1260);
        compare(b.height, 120);
        mouseClick(b);
        compare(m.backend.commands, [
                {
                    "cmd": "openings"
                }
            ]);
    }

    function test_the_menu_button_overlaps_nothing_and_moves_nothing() {
        const m = make(menuComponent, H.state({
                "gameInProgress": true,
                "moves": ["e4", "e5"]
            }));
        const b = H.find(m, "menu-openings");
        verify(H.find(m, "menu-lichess").visible && b.visible, "both buttons are shown");
        for (const n of ["menuTitle", "menu-continue", "menu-recent", "menuHeadingPlayOn", "menu-screen", "menu-board", "menuNotice", "menuHeadingNewGame", "choice-white", "choice-black", "choice-random", "level-1320", "level-Max", "strengthNote", "menu-start", "menu-lichess"]) {
            const it = H.find(m, n);
            verify(it !== null, n);
            verify(!overlap(it, b), n + " overlaps the Openings button");
        }
        verify(b.y + b.height <= m.height);
        compare(H.find(m, "menu-start").y, 1300, "the start button has not moved");
    }

    function test_the_menu_button_is_inactive_before_the_first_state() {
        const m = make(menuComponent, null);
        const b = H.find(m, "menu-openings");
        verify(!b.active);
        mouseClick(b);
        compare(m.backend.commands, []);
    }

    function test_main_shows_one_catalogue_screen_at_a_time() {
        const main = createTemporaryObject(mainComponent, testCase);
        verify(main !== null);
        const backend = main.children[0];
        const listScreen = H.find(main, "openingsTitle").parent;
        const detailScreen = H.find(main, "openingName").parent;
        const menu = H.find(main, "menuTitle").parent;
        backend.children[0].messageReceived(2, JSON.stringify(listState(3)));
        verify(listScreen.visible);
        verify(!detailScreen.visible);
        verify(!menu.visible);
        backend.children[0].messageReceived(2, JSON.stringify(detailState(0, H.START_FEN, null)));
        verify(!listScreen.visible);
        verify(detailScreen.visible);
        verify(!menu.visible);
    }

    function test_the_texts_match_the_spec() {
        compare(Texts.menuOpenings, "Openings");
        compare(Texts.openingsTitle, "Openings");
        compare(Texts.openingsWhite, "For White");
        compare(Texts.openingsBlack, "For Black");
        compare(Texts.openingStepBack, "Back");
        compare(Texts.openingStepForward, "Forward");
        compare(Texts.openingStepStart, "Start");
        compare(Texts.openingBackToList, "Back to list");
        compare(Texts.openingsBackToMenu, "Back to menu");
        compare(Texts.openingsEmpty, "No openings could be loaded.");
        compare(Texts.openingEndOfLine, "· End of the line");
        compare(Texts.openingStartPosition, "Start position");
    }
}
