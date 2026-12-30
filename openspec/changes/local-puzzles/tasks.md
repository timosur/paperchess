# Tasks

Every section leaves `make check` passing (no warning). Names in backticks after a capability are spec scenarios (`capability: scenario`); every scenario of the delta specs is named in a task with an automated test, apart from the manual checks of the last section. Sections 1–8 are the bundled puzzles and the shared parts; sections 9–11 are the puzzles from mistakes and **need `game-archive` and `game-analysis` merged** (if they are not, stop after section 8 and ask the board member whether to split 9–11 off). `README.md` is changed last.

## 1. Verify first (nothing is taken before this)

- [x] 1.1 Read https://database.lichess.org/#puzzles (if the sandbox may reach it; otherwise request the host `database.lichess.org:443` with `request_approval`, one host, reason: licence and format check): confirm that the puzzle database is **CC0**, and record the wording and the date in `docs/puzzles.md`. If it is not CC0 or not clearly GPL-3.0-compatible: stop, drop the bundled source (sections 2–3, the `packaging` delta) and ask. Mark in `docs/puzzles.md` what was verified.
- [x] 1.2 Verify the format on a small sample (the first 200 rows, `Range` request or a documented excerpt): column names, that `FEN` is the position **before** `Moves[0]` and the user plays `Moves[1]`, that `Themes` and `Popularity` are as designed, and that `Moves` never has an odd count. Store 10 rows as `backend/tests/fixtures/puzzles/db-sample.csv`. A test replays each: the first move is legal in the FEN, the second in the position after it. If the convention is the other one, fix `design.md` decision 3 first.
- [x] 1.3 Verify the checker rule against `lila` (`ui/puzzle/src/moveTest.ts`: correct move equals the solution or mates) and note the source in `docs/puzzles.md`; if `lichess-play` has landed, only reference its note.

## 2. The model, the checker and the strict reader (pure code, shared with `lichess-play`)

- [x] 2.1 `backend/src/puzzle/model.rs`: `Puzzle`, `validate`, the normal form of `design.md` decision 2, the position after the opponent's first move for database rows. If `lichess-play` has landed, move its puzzle parsing and checker here (no copy); otherwise create them for it. Tests: `local-puzzles: A puzzle that fails when chosen`, `Castling and promotion`, and a table of hostile inputs (illegal FEN, 61 moves, bad id, rating 99999).
- [x] 2.2 `backend/src/puzzle/check.rs`: the checker (equals solution move or checkmate; replies; solved). Tests: `Solving by touch`, `A wrong move`, `Another mating move`, `Castling and promotion`, `Try again and next`, `A good but different move` (with a stored best move).
- [x] 2.3 `backend/src/puzzle/bundled.rs`: strict TSV reader, lazy load, the file location (`PAPERCHESS_PUZZLES`, otherwise next to the backend, the same code as the engine path). Tests: `A damaged line`, `A hostile file` (10 MB, 1 MB line, byte > 127, rating 99999, move `e2e9`, no header), `The file is missing`, and a size assertion on the committed file.

## 3. The build tool and the committed set

- [x] 3.1 `backend/examples/make_puzzles.rs`: reads the CSV from standard input, applies the selection of `design.md` decision 3 (popularity, plays, deviation, even move count 2–8, whitelist of eight themes, 200-point buckets with round-robin quota, one puzzle per FEN, sorted by id, no randomness), validates with section 2's code, prints counts per bucket and theme, fails if a bucket has fewer than 100 puzzles. Tests with the fixture of 1.2: `A puzzle that cannot be built`, determinism (same input, same bytes), the quota.
- [x] 3.2 Run the tool on the real database once (ask for the host as in 1.1 if needed; the file is downloaded to a new empty directory, read only through standard input, never executed) and commit `puzzles/bundled.tsv` and `puzzles/SOURCE` (database address, date, CC0, the tool's command line). Test: `Every committed puzzle is valid` (all puzzles through `validate`, unique ids and FENs, bucket counts, at most 600 KB). If the sandbox cannot reach the database, this task is done by the board member on the Mac and the section stays open: sections 4–8 use the fixture. Note: first bucket starts at 600 and quota is 300 (see `docs/puzzles.md`).

## 4. Packaging

- [ ] 4.1 `scripts/package.sh`: copy `puzzles/bundled.tsv` and `puzzles/SOURCE` into `puzzles/` of each folder; `THIRD_PARTY.md` gains the credit (database, address, date, CC0). `scripts/package-test.sh`: assert both files are present, non-empty, identical across the two CPUs. Tests: `packaging: The credit travels with the package`, `A missing or empty puzzle file`, `The package holds the file`, `First launch without Wi-Fi` (the package test starts the backend with no network namespace access to a puzzle and asserts it loads from the folder); the existing "folders differ only in binaries" test still passes. Update `docs/packaging.md`.

## 5. Progress and selection

- [x] 5.1 `backend/src/puzzle/progress.rs`: `progress.json` (strict, atomic write with the archive's helper or a copy of its few lines, damaged file renamed once), the first-attempt rule. Tests: `Solved first time`, `A wrong move fails at once`, `Retry does not repair the mark`, `Shown again later`, `Left without trying`, `Progress cannot be written`, `A damaged progress file`, atomic write killed in the middle. Note: the archive helper is not on `main` yet, so `progress.rs` has its own few-line `write_atomic`; switch to the archive's when `game-archive` lands.
- [x] 5.2 `backend/src/puzzle/select.rs`: difficulty bands, themes, class order, the last-20 memory, an injectable random source (`/dev/urandom`, fallback). Tests: `Choosing a band and theme`, `Untried before tried`, `Not the same puzzle twice in a row`, `Nothing matches`, `Order of choice`, `The user chooses…` counts line.

## 6. The controller and the state

- [ ] 6.1 Screens `puzzles` and `localPuzzle`, commands `puzzles`, `puzzleStart`, `puzzleNext`, `puzzleRetry`, `puzzleHint`, `puzzleBack` (and `move`/`promote` in `localPuzzle`), the state fields (`puzzle {source, rating, themes, hint, counts}`), the choices kept in memory, the guard for a Lichess game (`engine_allowed()` of `game-analysis`/`lichess-play`, or "never open" while those are not merged). Tests with the controller harness: `A game in progress`, `Stockfish replies during a puzzle` (fake engine), `Leaving`, `The app closes mid-puzzle`, `Lichess game open`, `A hostile command` (unknown source, difficulty 9, move in the wrong screen: ignored).
- [ ] 6.2 Hints: two steps, reset after a move, state `hint {from, to}`. Tests: `First and second step`, `The hint resets`, `Hints on the board`.
- [ ] 6.3 Texts in `texts.rs` (all of `design.md` decision 12) and a test that each text appears once and no text of the specs is missing.

## 7. The screens

- [ ] 7.1 `PuzzlesScreen.qml` and `Texts.js`: layout of `design.md` decision 10, choices, count line, notice, `Start`, `Back`, empty and error states. QML tests: `Layout of Puzzles` (three states), `Choices change only what they should`, grey rows for `My mistakes`.
- [ ] 7.2 The puzzle screen: reuse `lichess-play`'s `PuzzleScreen.qml` if it exists (then add `Hint`, the source-dependent info line and `Back`), otherwise create it to that layout (status 0–130, board 130–1534, buttons 1534–1684, info 1684–1872). QML tests: `Layout of a puzzle`, `A hint redraws little` (dirty set).
- [ ] 7.3 `MenuScreen.qml`: the `Puzzles` button with the counts. Tests: `Button with counts`, `Not tried`, `Before the first state`, `A Lichess game is open`, `Layout with the new button` (with `Recent games` and `Play on Lichess` when those exist).

## 8. The Chessnut Air

- [ ] 8.1 Board in puzzles: accepted position = the puzzle's, the recogniser parameters of `lichess-play` decision 13 for puzzles (add them here if that change has not landed), opponent's reply lit, mismatch text, back to the saved game's position on `Back`. Recorded board messages only; tests: `A move on the board`, `A wrong move on the board`, `The board is unplugged`, `Back from a puzzle`, the USB role file is never written by a puzzle.

## 9. Engine: two lines (after `game-analysis` is merged)

- [ ] 9.1 `engine.rs`/`analysis/uci.rs`: `Engine::analyse(token, fen, lines)`, `setoption MultiPV 2` before and `1` after, the reader keeps the last accepted `info` per `multipv`; `multipv 2` is accepted only in a two-line search. Tests with recorded real output (fixture from `/usr/games/stockfish`, skipped with a message when missing) and hostile lines (`multipv 3`, `multipv 2` in a one-line search, `lowerbound` on line 2, line 2 missing), crash and hang as `game-analysis` does.

## 10. Puzzles from mistakes

- [ ] 10.1 `backend/src/puzzle/mine.rs`: the file (strict, 200 limit and eviction, atomic, damaged renamed, `processed` list). Tests: `The game leaves the archive`, `Full`, `A hostile file`, `Written atomically`, `The same position twice`.
- [ ] 10.2 The creation step in the analysis run: selection of at most 12 positions, the win-percentage rules with the function of `game-analysis`, `Making puzzles… n of m`, `Stop`, `processed`, the notices. Tests with the fake engine and scripted two-line answers: `An only move becomes a puzzle`, `Two good moves`, `The second line walks into a mate`, `Already lost`, `Stop`, `Processed once`, `Engine crash or hang while making puzzles`, `Not while a Lichess game is open` (no engine process, as the analysis guard test).
- [ ] 10.3 A puzzle from a mistake as a `localPuzzle` (`source: mine`): start position, status with `lastSan`, check against the best move only, `Line:` after solving, the `Puzzles` source count. Tests: `The best move`, `The move the user played in the game`, `A good but different move`, `Puzzles work offline and send nothing` (no network call: the test binds no socket and the code path has no HTTP client).

## 11. README and wrap-up

- [ ] 11.1 Update `README.md` to what is built (the two puzzle sources, hints, progress, the Chessnut Air), the licence note, and `docs/puzzles.md` (how the set was built, how to rebuild it). Run `make check` and `make package`.

## 12. Manual checks

- [ ] 12.1 Manual: M1 — on the tablet, start ten bundled puzzles of different bands: board and pieces readable, no ghosting after a reply, the touch targets work with a finger and the pen, `Hint` redraws only a little.
- [ ] 12.2 Manual: M2 — the speed of choosing and checking a puzzle and the first read of the 360 KB file on a reMarkable 2 (no delay a user would notice; note the time).
- [ ] 12.3 Manual: M3 — on the Chessnut Air: set up a puzzle, play a right and a wrong move, make the opponent's reply from the lights, leave with `Back` and `Continue` the game; the port is `gadget` afterwards.
- [ ] 12.4 Manual: M4 — analyse three real games and count the puzzles made and the time of the second search; judge whether the "only move" ones are right. Adjust the three constants (35, 15, 12) if too few or too wrong.
- [ ] 12.5 Manual: M5 — close the app and put the tablet to sleep during a puzzle and while puzzles are made; the saved game and the progress are intact.
