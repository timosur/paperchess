# Tasks

Names in backticks after a capability are spec scenarios. Every section from 2 to 9 leaves `make check` passing. Sections 2 to 4 are backend only; 5 and 6 add screens.

## 1. Verify first

- [x] 1.1 Manual (NOT VERIFIED, needs the tablet; assumptions in `docs/clock.md`): on a reMarkable 2 without Wi-Fi, set the clock, restart the tablet, and read the date from the app's side (a one-line probe or `date` over SSH): does the tablet keep its clock? Record the answer in `docs/` and in `design.md` (risk "Clock"). If it does not, the date part of a row is left out for a date before 2024-01-01 as specified, and nothing else changes.

## 2. The id of a game

- [x] 2.1 `save.rs`: optional `gameId` (16 hex characters, `serde(default)`), made at first start, new game and rematch, kept over take back; a save without one gets one on the next save; a bad id is damaged. No new dependency: 8 bytes from `/dev/urandom`, with the time and a counter as the fallback. Tests: `saved-game: A new game gets an id`, `An older save without an id`, `An id that is not valid`; a take back keeps the id; the old save fixtures still load.

## 3. The archive store

- [x] 3.1 New `backend/src/archive/` (`mod.rs`, `tests.rs`): the entry type, `encode`/`decode` with the limits of design decision 1 (replay with `shakmaty`, result checked against the last position), the writer (temp file, `fsync`, rename, `fsync` of the directory, `games/` created on first write), `delete .tmp at start`. Tests: `game-archive: A game ends by checkmate` (file content), `Crash while writing` (left-over `.tmp` is never loaded and is deleted), `The data directory has no games folder`, `A game from another start position`, `A game is read from a file only`; a write that fails returns an error without a partial file.
- [x] 3.2 Strict loading and the list of summaries: names, 200 entries, `.damaged` rename once, unreadable files left alone. Tests: `Truncated, garbage and oversized files`, `Illegal move or wrong version` (including a `checkmate` file that is no mate), `Strange names` (directory, symlink, `x.json`, `../save`), `Unreadable directory`; a fuzz-style test of random bytes and of mutated valid files never panics.
- [x] 3.3 Pruning: at most 50, oldest by `endedAt` then `id`, the new game never removed, a failing delete ignored. Tests: `The 51st game`, `A clock that went backwards`, `Removal fails` (read-only file system or a directory in the way).
- [x] 3.4 Row texts and the dates: `texts.rs` for the results and rows, a date function by hand (days since epoch to `30 Dec`, year added in another year, date before 2024-01-01 left out). Tests: `Row texts`, `Unfinished game`, every result text, leap years, 1 move/16 moves, a result for White and for Black. No new dependency.

## 4. When a game enters the archive

- [x] 4.1 `controller.rs`: archive on the end of a game (move by the user, reply of the engine, resignation), in the same step as the save and **before** the app is ready for input; `New game` writes the old game's entry first (only with ≥ 1 move), then replaces the save; `Rematch` and a new game over a finished game write nothing. Tests: `Resignation`, `New game over a game in progress`, `New game with no move played`, `New game over a finished game, and rematch`, `The same game is archived twice` (take back, end again; and a simulated crash between the entry and the save, run twice), a game ending on the engine's move.
- [x] 4.2 Failures: the notice `The game could not be added to Recent games.` after the save notice within the two-message limit, the dialog `Start without keeping the old game?`, `Cancel` leaves the save. Tests: `The game ends and the disk is full`, `New game and the old game cannot be kept`; the saved game is intact in both; the archive never changes `save*` (bytes and modification time), and a damaged archive leaves `Continue` as it is (`saved-game: A damaged archive leaves the save alone`, `Directory is created on first save`, `Saved game survives a package update`).
- [x] 4.3 The confirmation text `Start a new game? The current game goes to Recent games.` in `texts.rs` and the frontend. Tests: `start-menu: Start while a game is in progress`, `The replaced game is in the list`; `game-screen: New game confirmation`.

## 5. Looking through moves (backend)

- [x] 5.1 `controller.rs`: the `look` state (`Option<usize>`) of the running game, the commands `look {to}` and the position at a ply from the move list (`fen`, `lastMove`, `check`, `moves`, `view`, status and notice texts); ignored: taps and moves, `takeBack`, `resign`, `newGame`, `menu`, while looking; `Close`/`End` clear it; a new game clears it; nothing of it in the save. Tests: `chess-game: The game is unchanged by looking`, `Looking at the start position`, `A position outside the game` (99, negative, a text), `A reply arrives while looking`; `game-screen: Taps do nothing`, `The game goes on while the user looks`, `The game ends while the user looks`, `Looking is not saved`, `Moves with no move played`.
- [x] 5.2 The engine and the board: `settle()` and the engine are untouched by looking; the board is compared with the live game and no move is read while looking; after `Close` the board has to match once. Tests: `engine: Engine thinking while the user looks` (the reply is played and saved), `Lichess game` (with the Lichess mode of `lichess-play` once merged; until then a test that the look state never calls the engine in any mode); `chessnut-air: Pieces moved while looking`, `Returning with a different board`, `Stockfish's move is lit`, `Board unplugged while looking`, with recorded reports.
- [x] 5.3 The viewer of an archived game in the backend: `screen: "review"` with `Review {game, ply}`, the commands `openGame`, `look`, `recent`, `recentPage`, `flip`; every other game command is ignored there; an unknown id or a hostile ply changes nothing. Tests: `game-archive: Open a game`, `Step back and forward` (the saved game and the file unchanged), `Start and End`, `Castling and en passant` positions, `The file is damaged when it is opened`, `Hostile commands`, `The viewer never wakes the engine`, `Back to the list`.

## 6. The list and the menu

- [x] 6.1 State fields `recentCount`, `recent`, `view`, `screen` values `recent` and `review` in the backend and `State.js` (cleaned, with fallbacks; wrong types, out-of-range ply, unknown screen show the menu). Tests: `start-menu: Before the first state`, `Unknown screen`-style cases for each new field, `Directory unreadable`.
- [x] 6.2 `RecentScreen.qml` (header, eight rows, `Newer`/`Older`/`Menu`, `No games yet.`) with the sizes of design decision 4; `MenuScreen.qml` gets `Recent games` with its count. Tests: `game-archive: A page of games`, `No games`, `Layout` (eight rows, no overlap, 120×100 px minimum), the dirty set of a page change; `start-menu: Button with games`, `No games`, `Layout with the new button` (with and without a game, nothing moves).
- [x] 6.3 `README.md`: `Recent games`, what a row says, the limit of 50, where the files are. Verify against `texts.rs`.

## 7. The viewer and the step row (frontend)

- [x] 7.1 `GameScreen.qml`: the `Moves` button (second place), the step row (`Close`, `Start`, `Back`, `Forward`, `End`, `Flip board`) and the viewer's row (`Recent games`, …), inactive buttons drawn inactive and not hidden, the highlight and auto-scroll in `MoveList.qml`, the board ignoring taps while `view` is set. Tests (`tst_layout`, `tst_main`): `game-screen: Look one move back`, `Step and return`, `Close`, `Taps do nothing`, `Layout` (seven buttons, six buttons, 120×100 minimum); `game-archive: Taps on the board do nothing`, `Open a game` (screen, status line, highlight in the list not by colour only).
- [x] 7.2 Dirty sets in `Board.js`: one step, a jump, castling, en passant, the move-list rows, the status line, no full-screen refresh; entering and leaving the step row redraws the row, status and notice and only the squares that differ. Tests (`tst_dirty`): `game-archive: Only what changed is redrawn`, `Castling and en passant`; `game-screen: Only what changed is redrawn`.
- [x] 7.3 `README.md`: the `Moves` button and the viewer, with what each button does. Verify against `Texts.js`.

## 8. Format for later changes

- [x] 8.1 One public loader and one iterator over the listed games (for `game-analysis` and `local-puzzles`), documented in a doc comment with the guarantees of design decision 9. Tests: `game-archive: A game is read from a file only` through the public function, with no save present.

## 9. Checks

- [x] 9.1 `make check` passes, including `grep -rn "will be lost" backend frontend README.md` finding only a text that is still true. (Gates run one by one: fmt, clippy, test, qmllint, qmltest, entry, armv7 pass; package and aarch64 fail only for the sandbox reasons: no aarch64 toolchain. No "will be lost" text is left.)

## 10. Manual checks

- [ ] 10.1 Manual: on the tablet, play a game to the end and see it first in `Recent games`; leave a game with `New game` and see it as `Not finished`; kill the app between the end of a game and the next input and see one entry.
- [ ] 10.2 Manual: step through a 40-move game in the viewer and in the running game; check ghosting after about 20 steps and whether the highlight in the move list is readable; note whether an occasional full refresh is needed.
- [ ] 10.3 Manual: the list with 50 games opens in under a second; paging is calm; the touch targets of the rows are comfortable.
- [ ] 10.4 Manual: on the reMarkable 2 with the Chessnut Air, look back during a game, move pieces on the board, tap `Close` and check the mismatch text; look back while a Stockfish move is lit.
- [ ] 10.5 Manual: after a reinstall of the package, the games are still listed; the dates in the list match the tablet's date (UTC).
