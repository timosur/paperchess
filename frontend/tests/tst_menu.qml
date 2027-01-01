pragma ComponentBehavior: Bound
import QtQuick
import QtTest
import ".."
import "Helpers.js" as H

TestCase {
    id: testCase

    name: "Menu"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: fakeComponent

        FakeBackend {}
    }

    Component {
        id: homeComponent

        HomeScreen {}
    }

    Component {
        id: playComponent

        PlayScreen {}
    }

    Component {
        id: newGameComponent

        NewGameScreen {}
    }

    Component {
        id: practiceComponent

        PracticeScreen {}
    }

    Component {
        id: gamesComponent

        GamesScreen {}
    }

    Component {
        id: mainComponent

        Main {}
    }

    function make(fakeComp, comp, state) {
        const fake = createTemporaryObject(fakeComponent, testCase);
        fake.state = state;
        return createTemporaryObject(comp, testCase, {
                "backend": fake
            });
    }

    function makeHome(state) {
        return make(fakeComponent, homeComponent, state);
    }

    function makePlay(state) {
        return make(fakeComponent, playComponent, state);
    }

    function makeNewGame(state) {
        return make(fakeComponent, newGameComponent, state);
    }

    function tap(screen, name) {
        const item = H.find(screen, name);
        verify(item !== null, name);
        verify(item.visible, name + " is not visible");
        mouseClick(item);
    }

    readonly property var playing: ({
            "gameInProgress": true,
            "moves": ["e4", "e5", "Nf3", "Nc6", "Bb5", "a6", "Ba4", "Nf6", "O-O", "Be7", "Re1", "b5", "Bb3"],
            "opponent": "Stockfish · 1800 · You play White"
        })

    // Review N8: Home Play names the saved game, and shows `New game` without one.
    function test_home_play_names_the_saved_game() {
        const home = makeHome(H.state({
            "screen": "menu",
            "gameInProgress": true,
            "opponent": "Stockfish · 1800 · You play White",
            "moves": new Array(26).fill("e4")
        }));
        compare(H.find(home, "home-play").label, "Play\nStockfish · 1800 · You play White · Move 14");
        const empty = makeHome(H.state({
            "screen": "menu"
        }));
        compare(H.find(empty, "home-play").label, "Play\nNew game");
    }

    // Spec scenario "The home screen has three groups": Home shows Play, Practice, Games and
    // sends the group commands; before the first state the buttons do nothing.
    function test_the_home_screen_has_three_groups() {
        const home = makeHome(null);
        verify(home.visible);
        for (const name of ["home-play", "home-practice", "home-games"]) {
            const b = H.find(home, name);
            verify(b.visible, name);
            verify(!b.active, name + " inactive before the first state");
            mouseClick(b);
        }
        compare(home.backend.commands.length, 0);
        home.backend.state = H.state({
            "screen": "menu",
            "back": "none"
        });
        tap(home, "home-play");
        tap(home, "home-practice");
        tap(home, "home-games");
        compare(home.backend.commands, [
                {
                    "cmd": "openPlay"
                },
                {
                    "cmd": "openPractice"
                },
                {
                    "cmd": "openGames"
                }
            ]);
    }

    // Spec scenarios "Play holds the saved game, New game and the board": the slots do not move
    // with and without a game.
    function test_play_holds_the_game_new_game_and_the_board() {
        const play = makePlay(H.state({
                "screen": "play",
                "back": "active"
            }));
        verify(!H.find(play, "play-continue").visible, "no game: the slot stays empty");
        compare(H.find(play, "play-newgame").y, 460);
        play.backend.state = H.state(Object.assign({
            "screen": "play"
        }, playing));
        const b = H.find(play, "play-continue");
        verify(b.visible);
        compare(b.label, "Continue\nStockfish · 1800 · You play White · Move 7");
        compare(H.find(play, "play-newgame").y, 460, "nothing moved");
        tap(play, "play-continue");
        tap(play, "play-newgame");
        compare(play.backend.commands, [
                {
                    "cmd": "continueGame"
                },
                {
                    "cmd": "setup"
                }
            ]);
    }

    // Spec scenarios "A finished game" and "Look at the last game".
    function test_a_finished_game_reads_look_at_the_last_game() {
        const play = makePlay(H.state({
                "screen": "play",
                "gameOver": true,
                "status": "You resigned — Stockfish wins.",
                "moves": ["e4", "e5"]
            }));
        const b = H.find(play, "play-continue");
        verify(b.visible);
        compare(b.label, "Look at the last game\nYou resigned — Stockfish wins.");
    }

    // Spec scenario "The board connects": Screen / Chessnut Air on Play.
    function test_the_board_choice_is_on_play() {
        const play = makePlay(H.state({
                "screen": "play"
            }));
        const screen = H.find(play, "play-screen");
        const board = H.find(play, "play-board");
        verify(screen.chosen);
        verify(!board.chosen);
        mouseClick(board);
        compare(play.backend.commands, [
                {
                    "cmd": "connectBoard"
                }
            ]);
        play.backend.state = H.state({
            "screen": "play",
            "board": "connected"
        });
        verify(board.chosen);
        compare(board.label, "Chessnut Air\nConnected");
        mouseClick(screen);
        compare(play.backend.commands.length, 2);
        compare(play.backend.commands[1], {
            "cmd": "disconnectBoard"
        });
        // Without the role file the board button is not shown and Screen stays chosen.
        play.backend.state = H.state({
            "screen": "play",
            "boardAvailable": false
        });
        verify(!H.find(play, "play-board").visible);
        verify(H.find(play, "play-screen").chosen);
    }

    // Spec scenario "Start a game from New game" and "Preselected choices".
    function test_new_game_starts_with_the_chosen_colour_and_strength() {
        const setup = makeNewGame(H.state({
                "screen": "setup",
                "back": "active"
            }));
        verify(H.find(setup, "choice-stockfish").chosen);
        tap(setup, "choice-black");
        tap(setup, "level-2100");
        tap(setup, "setup-start");
        compare(setup.backend.commands, [
                {
                    "cmd": "newGame",
                    "colour": "black",
                    "strength": 2100
                }
            ]);
    }

    // Spec scenario "Random colour".
    function test_random_sends_either_colour() {
        const setup = makeNewGame(H.state({
                "screen": "setup"
            }));
        tap(setup, "choice-random");
        for (let i = 0; i < 64; i++)
            mouseClick(H.find(setup, "setup-start"));
        const seen = new Set(setup.backend.commands.map(c => c.colour));
        compare(setup.backend.commands.length, 64);
        verify(seen.has("white") && seen.has("black"), "both colours over 64 starts");
    }

    // Spec scenario "Start while a game is in progress" asks first.
    function test_start_with_a_game_in_progress_asks_first() {
        const setup = makeNewGame(H.state(Object.assign({
            "screen": "setup"
        }, playing)));
        const confirm = H.find(setup, "confirmNewGame");
        verify(!confirm.visible);
        mouseClick(H.find(setup, "setup-start"));
        verify(confirm.visible);
        compare(setup.backend.commands.length, 0, "nothing sent before the answer");
    }

    // Spec scenario "Practice": Puzzles and Openings.
    function test_practice_holds_puzzles_and_openings() {
        const practice = make(fakeComponent, practiceComponent, H.state({
                "screen": "practice",
                "back": "active"
            }));
        tap(practice, "practice-puzzles");
        tap(practice, "practice-openings");
        compare(practice.backend.commands, [
                {
                    "cmd": "puzzles"
                },
                {
                    "cmd": "openings"
                }
            ]);
        // During a Lichess game the Puzzles button is inactive and says why.
        practice.backend.state = H.state({
            "screen": "practice",
            "puzzleMenu": {
                "available": false,
                "notice": "Puzzles are not available while a Lichess game is open.",
                "progress": ""
            }
        });
        const p = H.find(practice, "practice-puzzles");
        verify(!p.active);
        compare(p.label, "Puzzles\nPuzzles are not available while a Lichess game is open.");
    }

    // Spec scenarios "Games" and "Export without a game": Recent games and Export, the slot of
    // Export stays and the button is drawn inactive without a game.
    function test_games_holds_recent_games_and_export() {
        const games = make(fakeComponent, gamesComponent, H.state({
                "screen": "games",
                "back": "active",
                "exportAvailable": true,
                "recentCount": 18
            }));
        compare(H.find(games, "games-recent").label, "Recent games\n18 games");
        const e = H.find(games, "games-export");
        verify(e.active);
        tap(games, "games-recent");
        tap(games, "games-export");
        compare(games.backend.commands, [
                {
                    "cmd": "recent"
                },
                {
                    "cmd": "exportOpen"
                }
            ]);
        games.backend.state = H.state({
            "screen": "games",
            "exportAvailable": false,
            "recentUnreadable": true
        });
        const e2 = H.find(games, "games-export");
        verify(!e2.active, "inactive without a game, not hidden");
        compare(e2.y, 460, "the slot does not move");
        compare(H.find(games, "games-recent").label, "Recent games");
    }

    // Spec scenario "Games from another source": nothing in the Games group says Stockfish,
    // and the group works with a game row of another source.
    function test_games_from_another_source() {
        const games = make(fakeComponent, gamesComponent, H.state({
                "screen": "games",
                "back": "active",
                "exportAvailable": true,
                "recentCount": 3
            }));
        const texts = [];
        (function walk(item) {
            if ("text" in item && item.text !== undefined && item.text !== "")
                texts.push(item.text);
            for (let i = 0; i < item.children.length; i++)
                walk(item.children[i]);
        })(games);
        for (const text of texts)
            verify(!text.includes("Stockfish"), "no group text says Stockfish: " + text);
        compare(H.find(games, "games-recent").label, "Recent games\n3 games");
        tap(games, "games-recent");
        tap(games, "games-export");
        compare(games.backend.commands, [
                {
                    "cmd": "recent"
                },
                {
                    "cmd": "exportOpen"
                }
            ]);
    }

    // The whole app names the screens; an unknown screen is the home screen.
    function test_the_backend_names_the_screen() {
        const main = createTemporaryObject(mainComponent, testCase);
        const backend = main.children[0];
        const loader = backend.children[0];
        const send = st => loader.messageReceived(2, JSON.stringify(st));
        verify(H.find(main, "home-play").visible);
        verify(!H.find(main, "backButton").visible, "no Back on Home");
        send(H.state({
            "screen": "play",
            "back": "active"
        }));
        verify(H.find(main, "play-newgame").visible);
        verify(H.find(main, "backButton").visible);
        send(H.state({
            "screen": "offline",
            "back": "active",
            "gameInProgress": true,
            "status": "Your move"
        }));
        verify(!H.find(main, "play-newgame").visible);
        verify(H.find(main, "statusLine").visible);
        compare(H.find(main, "statusLine").text, "Your move");
        send(H.state({
            "screen": "nonsense"
        }));
        verify(H.find(main, "home-play").visible, "unknown screen is Home");
        verify(!H.find(main, "backButton").visible);
    }
}
