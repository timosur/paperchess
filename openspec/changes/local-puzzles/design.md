# Design

## Context

See `proposal.md`. What shapes the approach (read in the repository and in the open changes):

- `AGENTS.md`: code from elsewhere needs a GPL-3.0-compatible licence and a note of origin; everything from files and engines is untrusted; no engine help in a Lichess game; simplest solution; no new dependency for a few lines of code; works offline; no telemetry.
- The package is a folder built by `scripts/package.sh` (manifest, icon, `resources.rcc`, `backend/entry`, the real backend, `stockfish/`, licence files); `THIRD_PARTY.md` carries credits. The backend reads its settings from the environment (`PAPERCHESS_DATA_DIR`, `PAPERCHESS_ENGINE`, with a default path next to the backend); the puzzle file gets the same kind of setting (`PAPERCHESS_PUZZLES`) so tests need no package.
- `game-archive` (open, PAPER-18): validated games in `games/<id>.json` (16 hex id, `startFen`, `moves` in UCI, `colour`, `source`), atomic writes, strict loading, "later changes may add files of their own next to the games".
- `game-analysis` (open, PAPER-22): `analysis/<id>.json` with, for each position, `cp`/`mate`, `best`, `pv` from the side to move; `analysis::marks(game, file, colour)` gives for each `Inaccuracy`/`Mistake`/`Blunder` of the user the FEN **before** the move, the move played and the best move; win-probability formula (clamp ±1000, 0.00368208) and the thresholds 5/10/15; one engine owner at a time (`engine_allowed()`); an engine call `Engine::analyse(token, fen)` with `go depth 12 movetime 2000` and a strict `info` reader. Its open question 5 says that MultiPV 1 cannot tell an "only move" and that `local-puzzles` may add a second pass.
- `lichess-play` (open): decision 16 (online puzzles: fetch, validate, check, no engine, nothing stored), decision 14 (puzzle screen: status 0–130, board 130–1534, buttons 1534–1684, info 1684–1872), decision 13 (board params for puzzles: 5 stable reports and 700 ms, pawn on last rank shows a picker), the screen `puzzle`.
- The Lichess puzzle database (database.lichess.org, `lichess_db_puzzle.csv`, CSV with `PuzzleId,FEN,Moves,Rating,RatingDeviation,Popularity,NbPlays,Themes,GameUrl,OpeningTags`) is described, to my knowledge, as CC0. Two things are **unverified** and task 1.1 checks them first, by reading the page of the database: the licence, and that `FEN` is the position **before** the opponent's first move, which is `Moves[0]`; the user then plays `Moves[1]`, `Moves[3]`, … (this differs from `/api/puzzle/next`, where the FEN is already after the opponent's move, `lichess-play` decision 16). Nothing is downloaded while planning.

## Goals / Non-Goals

**Goals:** puzzles that work on a tablet without a network from the first start; a set small enough to ship and good enough to practise with; the user's own mistakes as puzzles when they are clear; checking without an engine; progress that survives a close; reuse of the Lichess puzzle screen and rules.

**Non-Goals:** a rating system, multi-move puzzles from mistakes, timed modes, online sync, runtime download, themes before the answer.

## Decisions

### 1. The two sources compared, and the order

| | (a) Bundled from the Lichess database | (b) From the user's own mistakes |
|---|---|---|
| Content | about 3,000 curated puzzles, one-time build | 0 at first; a few per analysed game |
| Needs | nothing at runtime | `game-archive` + `game-analysis` merged, an analysed game, engine time on the tablet (about 2 s a position) |
| Solution quality | human-verified by Lichess play statistics (popularity, plays) | one engine search at depth 12 on a 32-bit tablet; only the clear "only move" cases are kept |
| Variety / themes / rating | ten rating buckets, eight themes | none: one tactic "you missed" at the user's own level; no themes, no rating |
| Learning value | general tactics practice | personal: the position came from the user's game |
| Risk | licence (verify), size, file validity | engine speed, shallow depth, few puzzles; depends on two open changes |
| Checking a move | stored solution, no engine | stored best move, no engine (see decision 5) |
| Effort | medium (tool, format, screen, progress) | medium, on top of (a)'s screen and progress |

**Recommendation: both, (a) first.** (a) is independent, has the larger value on day one, and creates everything (model, checker, screen, progress, menu) that (b) reuses; (b) adds only the creation step, the second file and one source button. They are one change and one pull request (board member's decision); tasks sections 1–8 are (a) with the shared parts, sections 9–11 are (b) and wait for `game-analysis` to be merged. If `game-analysis` is not merged when implementation starts, (a) is implemented and sections 9–11 are left open, and the board member is asked whether to split (b) into its own change (it then needs nothing else from this one).

### 2. How this fits `lichess-play`

Shared, written once in the second change to be implemented (whichever it is, the other adapts; neither depends on the other being merged):

- **Normal form.** `puzzle::Puzzle { id, start_fen, solution: Vec<Move>, rating, themes }`, where `start_fen` has the user to move and `solution[0]` is the user's move, `solution[1]` the reply, and so on. For Lichess `/api/puzzle/next` this is the API's FEN and `solution` as is. For the bundled database the loader plays `Moves[0]` first and keeps its SAN and UCI as `opponent_move` for the status line; for a puzzle from a mistake `solution` is `[best]`.
- **Validation** (`Puzzle::validate`): the FEN is a legal position, 1 to 60 solution moves each legal in turn, rating 0–4000, id `[A-Za-z0-9]{1,12}`. This is the validation of `lichess-play` decision 16, moved into `puzzle/`.
- **Checker** (`puzzle::check`): user's move number *i* is correct if it equals `solution[2i]` as a chess move (so `e1g1` and `e1h1` are one castle) or **checkmates**; then `solution[2i+1]` is played at once; after the last move `Solved!`; wrong: taken back, `Not the solution. Try again.` Same function, same tests.
- **Screen.** One `PuzzleScreen.qml` at the layout of `lichess-play` decision 14, shown for the state `screen: "puzzle"` (Lichess) or `screen: "localPuzzle"` (this change); the state field `puzzle.source` (`"lichess"`, `"bundled"`, `"mine"`) decides the button row and info line. Differences: local has `Hint`, its `Back` leads to `Puzzles` and not to the Lichess menu, and its info line shows the source and the counts.
- **Board.** The same recogniser parameters as the Lichess puzzle (5 stable reports, 700 ms wall time, picker for a pawn on the last rank): it is the strictest set already designed for a puzzle and a wrong first move costs nothing, so one setting serves both. Only the accepted position (the puzzle's) differs.
- **Not shared:** the engine rule (Lichess puzzles kill the engine on entry; local puzzles do not need to, decision 7), the fetch, the stores.

If `lichess-play` has not landed when this is implemented, `puzzle/` is created here with these parts and `lichess-play` task 8.1 reuses them; if it has, the first task of section 3 moves the code instead of copying it.

### 3. The bundled set

**Source and licence.** Lichess states that its puzzle database is released under CC0 (to be verified, task 1.1). CC0 allows any use and GPL-3.0 does not conflict with it. `THIRD_PARTY.md` and `puzzles/SOURCE` name the database, its address, the download date and the CC0 dedication; the credit is a courtesy, not a requirement. If the page says anything else, nothing is taken and the change continues with (b) only.

**Selection (tool).** `backend/examples/make_puzzles.rs`, not shipped, run by hand: `zstd -dc lichess_db_puzzle.csv.zst | cargo run --example make_puzzles -- --out puzzles/bundled.tsv` (the CSV comes on standard input; the program takes no path to read; the download and `zstd` are the maintainer's step and are unverified until task 1.2). Rules, all constants at the top of the file:

- Keep a row if `Popularity ≥ 90`, `NbPlays ≥ 2000`, `RatingDeviation ≤ 90`, and the number of `Moves` is even, from 2 to 8 (the opponent's move, then 1 to 4 of the user's moves with the replies between them), and at least one theme is in the whitelist.
- Whitelist of eight themes, each shown by one label: `mateIn1` `Mate in 1`, `mateIn2` `Mate in 2`, `fork` `Fork`, `pin` `Pin`, `backRankMate` `Back rank`, `discoveredAttack` `Discovered attack`, `endgame` `Endgame`, and `hangingPiece` `Hanging piece`. A puzzle keeps all of its themes that are in the whitelist (the others are dropped from the file).
- Rating buckets of 200 from 600 to 2599 (10 buckets; the real database has only 18 puzzles under 600 that pass the filters, so the first bucket starts at 600 — deviation found by task 3.2); within a bucket the quota (300) is filled round-robin over the themes, so no theme is under about 5 % and a rare theme is not drowned by `middlegame`-like volume. Rows are first sorted by `PuzzleId`, so the same input gives the same output (no randomness).
- One puzzle per FEN. Every kept puzzle is validated with the same code as the app (decision 2): FEN legal, every move legal in turn from the FEN, `Moves` has an even count (the user's last move is the last one). A row that fails is dropped and counted; the tool prints counts per bucket and per theme, and fails if a bucket has fewer than 100 puzzles.

**Format** `puzzles/bundled.tsv`: first line `#paperchess-puzzles 1 <count> <yyyy-mm-dd of the database download>`, then one line per puzzle, tab-separated: `id`, `fen`, `moves` (UCI, space-separated, `Moves[0]` is the opponent's), `rating`, `themes` (codes, space-separated). About 120 bytes a line, so about 360 KB for 3,000 puzzles (an estimate; task 2.2 asserts at most 600 KB and prints the real size). Why TSV and not JSON: no escaping, no allocation per field, one line is one puzzle that can be skipped when damaged, and it is readable in an editor. Why not inside `resources.rcc`: Qt resources are for QML; the backend reads the file directly and `resources.rcc` is rebuilt for every QML change.

**Loading (untrusted).** The file is read once at the first need (not at start), at most 2 MiB, lines at most 512 bytes, at most 20,000 lines, ASCII only; the header must match; each line is parsed by splitting on tabs (exactly 5 fields; id charset; rating 0–4000; themes only from the whitelist; at most 40 moves of the shape `[a-h][1-8][a-h][1-8][qrbn]?`). A bad line is skipped and counted; more than 1 in 20 bad lines, a bad header or an unreadable file makes the source unavailable (`The puzzle file could not be read.`). The full validation of decision 2 runs when a puzzle is **chosen** (a few moves, microseconds to milliseconds), not for 3,000 puzzles at start; the build test runs it for all of them. A puzzle that fails at choice is skipped, never shown, and another is chosen.

**Where the file is.** `<folder>/puzzles/bundled.tsv` next to `backend/` and `stockfish/` in the AppLoad folder, found like the engine (environment variable, otherwise relative to the executable; the exact rule is the same code, task 2.1). One file for both CPUs: identical in `dist/armv7` and `dist/aarch64`.

### 4. Solving rules

- **Start.** Bundled: the app shows the position **after** `Moves[0]`, orientation with the user's side at the bottom, status `<Side> played <SAN>. Find the best move for <Side>.` (for example `White played Nxe5. Find the best move for Black.`). From mistakes: the position before the mistake, status `Find the best move for White.` and, when the game's previous move is known, `Black played d5. Find the best move for White.` (SAN stored with the puzzle). No animation; one redraw of the board.
- **Check, reply, solved:** as decision 2. Any checkmate counts (open question 6).
- **Wrong move.** Taken back at once; status `Not the solution. Try again.`; the puzzle goes on from the same position, no limit on attempts; `Try again` restarts from the start position, `Next puzzle` chooses another.
- **Hints.** `Hint` is one button with two steps: the first marks the **from-square** of the next solution move and says `Hint: move the piece on e2.`; the second shows the move (`Hint: e2 to e4.`, with an arrow if the board layer has one, else the two squares marked). The hint is for the **next user move** only; after the user's move it resets. Hints are for the screen; on the board the lights of the Chessnut Air are not used for them (the lights show the opponent's reply, `lichess-play` decision 13).
- **After the end** (`Solved!`): the info line shows the themes (bundled) or `From your game` (mine), nothing else; `Next puzzle` is the main button.

### 5. Puzzles from the user's mistakes

**Which marks become puzzles.** For each `Mistake` or `Blunder` of the user from a **complete** analysis (not `Inaccuracy`: too fine for "the" best move):

1. `before` (win percent of the position before the move, user's side) is at least **35** (a position that is already lost has no instructive best move) — thresholds are constants; they are not stored.
2. The position has at least two legal moves.
3. A second search at that position, `go depth 12 movetime 2000` with `MultiPV 2` (new use of the analysis engine, decision 6) gives two lines. Let `w1`, `w2` be their win percentages for the side to move. The position is an **only-move** position when `w1 − w2 ≥ 15` points (the same size as a Blunder), or line 2 is a move that gets mated and line 1 does not. The puzzle's solution is line 1's first move, and it must not be the move the user played (otherwise the mark was noise and there is no puzzle).
4. At most **12** positions per game are searched (the largest drops first), so creation adds at most 24 s to an analysis.

That gap rule is what makes checking without an engine sound: **only the stored best move (or any checkmate) counts**, because the search has said that the second-best move is clearly worse, by at least a Blunder's worth. An alternative with an equal evaluation cannot exist for a kept puzzle, since it would have been the second line, and a position where it does is simply not made a puzzle. This is the answer to "does an equal alternative count": it never arises, and a move that is worse than the stored one but not by much (say 20 points below, ahead of the user's own) is still "not the solution". Alternatives: (i) accepting any move within 15 points of the best would need the engine at solve time or a three-line search; (ii) asking the engine at solve time costs seconds on e-ink and the engine rule's ownership problems. Both are left for later.

**One move only.** The solution is `[best]`. A forced continuation would need the same test at each of the user's later moves (a two-line search at every step, and the opponent's reply taken from `pv` which is not forced). The result line after solving may show the engine's `pv` (up to 8 moves, kept from the analysis) as text `Line: Qxf7+ Kd8 Qf8#` for learning; it is not checked. A mating line is shown the same way.

**Stored** in `<data dir>/puzzles/mine.json` (separate from `analysis/` and `games/`, so removing a game or an analysis never removes a puzzle: the puzzle is a copy and self-contained):

```json
{"version":1,
 "puzzles":[{"id":"7c0e5b21a4d9f368","fen":"r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
             "best":"h5f7","played":"b1c3","lastSan":"Nf6","line":["h5f7"],"gameId":"9f2c41d07ab3e655","ply":6}],
 "processed":[{"gameId":"9f2c41d07ab3e655","fnv":"00f1a8c3d2e45b17"}]}
```

- `id` is the FNV-1a 64-bit of `fen + " " + best`, 16 hex characters: the same position and answer are never stored twice (also across two games). `processed` records that a game (with the digest of `game-analysis`) has been turned into puzzles, so a second analysis or a restart does not search again and does not bring back puzzles the user... cannot delete (there is no delete).
- At most **200 puzzles**: when full, the oldest **solved** one goes first, then the oldest of all. At most 100 `processed` entries (oldest out). File at most 128 KiB, written atomically (temp file, `fsync`, rename, `fsync` of the directory) after each game is processed.
- Loading is strict like the archive: size, `deny_unknown_fields`, version 1 only, FEN legal, `best` legal in it, `played` legal, `lastSan` at most 8 ASCII characters, `line` moves legal in turn. A bad entry is skipped; a bad file is renamed to `mine.json.damaged` once and the source starts empty (`Your puzzle list could not be read. Started a new one.`).

**When.** At the end of an analysis (the last position is stored), before the notice `Analysis complete`: the run continues with `Making puzzles… 3 of 7` and the same `Stop`; the engine is the analysis engine (`Skill Level` 20, `MultiPV` set to 2 only for these searches and back to 1 after, or the engine is simply restarted) and the same guard `engine_allowed()` applies at every `go`. Stop keeps what is made and does not mark the game `processed`; the next `Analyse` on a complete result goes straight to the puzzle step. A game with no marks, or none that pass, is `processed` with no puzzle (`No puzzles from this game.`). Nothing starts by itself while the user plays or looks elsewhere.

### 6. Engine changes (small)

`Engine::analyse(token, fen)` of `game-analysis` gains a `lines` parameter (1 or 2). With 2 the app sends `setoption name MultiPV value 2` before and `value 1` after, and the reader keeps the last accepted `info` per `multipv` (1 and 2) at the greatest common depth; `multipv` 2 is accepted in `parse_info` only then (it is refused in a one-line search, as today). If line 2 is missing (one legal move; or a line with `lowerbound`/`upperbound`), the position yields no puzzle. Crash, hang and illegal-answer recovery are the analysis's.

### 7. The engine rules

- **No engine at solve time**, for either source. Entering a puzzle does not start, stop or kill the engine; a pending reply of the offline game is still played and saved while a puzzle is open, as with `Menu`. The puzzle has no game: the saved game is **not read or written** by a puzzle, except by that reply.
- **While a Lichess seek or game is open** (`lichess-play`: screens `seek`, `game`, `puzzle`, or a locking marker): `Puzzles` is inactive and the notice reads `Puzzles are not available while a Lichess game is open.` The bundled set has no engine, but the user's mistakes carry engine knowledge, and the rule "no engine help in a Lichess game" is easier to keep whole. The creation step (decision 5) is guarded by the analysis's `engine_allowed()`.
- **Offline otherwise:** no network, no telemetry; both files are local.

### 8. Progress

`<data dir>/puzzles/progress.json` (version 1, at most 256 KiB, ≤ 20,000 entries, strict, written atomically after each recorded result):

```json
{"version":1,"bundled":{"00sHx":"s","01xYa":"f"},"mine":{"7c0e5b21a4d9f368":"s"}}
```

`"s"` solved, `"f"` failed, absent = not tried. **What is recorded:** a puzzle's mark is set by its **first attempt each time it is shown by `Start` or `Next puzzle`** (`Try again` is the same attempt):

- solved with no wrong move and no second-step hint: `s`;
- a wrong move, or the second hint step, at any time before the solution is complete: `f`, **recorded at once** (so closing the app does not lose it);
- leaving (`Back`, `Next puzzle`, app closed) without a wrong move and without finishing: nothing changes.

A later session that shows the same puzzle again and solves it clean sets `s`. Counts are the number of `s` and `f` entries of the source (`Solved 41 · Failed 7`). Entries for ids that no longer exist (a rebuilt file) are ignored and cleaned when the file is next written; a damaged file is renamed to `progress.json.damaged` and counts start from zero, with the notice `Your puzzle progress could not be read. Started again.` A write failure shows `Your progress could not be saved.` on the status line and the puzzle goes on.

**Why counts and not a rating** (open question 2): a rating needs a model (K factor, start, deviation) whose numbers would be compared with Lichess's, and the bundled ratings are Lichess's on another pool. Counts and the four bands show progress without claiming a number. The file format leaves room (a `"rating"` field would be added under version 1 with a reader that knows it).

### 9. Choosing a puzzle

The `Puzzles` screen sets a **source**, a **difficulty** and a **theme**; `Start` shows the first puzzle, `Next puzzle` the next with the same choices (kept in memory until the app closes; defaults: `Puzzles`, `Easy`, `Any`).

- Difficulty bands by rating: `Easy` under 1000, `Medium` 1000–1599, `Hard` 1600–1999, `Expert` 2000 and up. (An automatic band from past results is not done: counts say how the user is doing and the choice is theirs.)
- Candidates: the bundled puzzles in the band whose themes include the chosen theme (or any). Choice order: **never tried** first, then **failed**, then **solved**; inside a class a random one, not among the last 20 shown. Random numbers come from `/dev/urandom` with a time-seeded fallback, behind a function the tests replace.
- `My mistakes`: difficulty and theme are not used (the rows are drawn grey and say `Not used for My mistakes`); candidates are all puzzles, order: not tried first (newest first), then failed, then solved.
- When no puzzle matches: `No puzzles match. Choose another difficulty or theme.` (bundled) or `No puzzles from your games yet. Analyse a game under Recent games.`; `Start` is inactive and the count line says `0 puzzles`.
- The count line shows how many match and the source's counts: `312 puzzles · 41 solved · 7 failed` (for the whole source, not only the match, after the match count).

### 10. Screens at 1404×1872 (e-ink)

**`Puzzles` (screen `puzzles`)**, all buttons at least 120×100 (here 100–140 tall), chosen options white on black, one chosen per group:

```text
y    0–130   header: `Puzzles`
y  150–260   `Source`:      [ Puzzles ] [ My mistakes · 5 ]               two 640×110 buttons
y  290–420   `Difficulty`:  [ Easy ] [ Medium ] [ Hard ] [ Expert ]       four 320×110, the band under each in small text
y  450–800   `Theme`:       nine options in three rows of three 440×110 buttons: Any · Mate in 1 · Mate in 2 / Fork · Pin · Back rank / Discovered attack · Endgame · Hanging piece
y  840–920   count line:    `312 puzzles · 41 solved · 7 failed`
y  960–1100  `Start`        1000×140, inactive (grey) when nothing matches
y 1120–1220  notice line (empty, error or `No puzzles match…`)
y 1700–1800  `Back` (to the start menu) 500×100, left
```

A tap on an option redraws only the buttons that change and the count line. Empty state: `Start` inactive and the notice text; nothing else moves. Error state: the notice line shows the text. The bundled source unavailable: its button is drawn inactive with `The puzzle file could not be read.` as notice.

**Puzzle (screen `localPuzzle`)**: the layout of `lichess-play` decision 14: status 0–130, board 1404×1404 at y 130, a button row at 1534–1684 with `Hint` · `Try again` · `Next puzzle` · `Flip board` (four of 351 px; the board connection is chosen in the start menu as for offline play, so `Connect board` is not repeated), info 1684–1872 (`Puzzle rating 1544` or `From your game`, the counts line and `Back` 500×100 at the right). Refresh: the board squares that change, the status, the info line; a hint redraws only the marked squares and the status.

**Start menu:** a `Puzzles` button with the counts line `Solved 41 · Failed 7` (`Not tried yet` when both are 0), at least 120×100, that opens `Puzzles`. `game-archive` adds `Recent games` and `lichess-play` adds `Play on Lichess` to the same menu; whichever is implemented last re-checks that the menu still fits 1404×1872 without scrolling (task 7.3).

**Built (round 3):** `lichess-play` had not landed, so `frontend/PuzzleScreen.qml` and `PuzzlesScreen.qml` were created here to the layout above (the `Puzzles` screen uses the rows y 140–915, count line 950, `Start` 1060–1200, notice 1220, `Back` 1700). `lichess-play` reuses `PuzzleScreen.qml`: it reads `fen`, `orientation`, `legalMoves`, `lastMove`, `status` and `puzzle {source, rating, solved, themes, info, hint, counts}` and sends `move`, `puzzleHint`, `puzzleRetry`, `puzzleNext`, `puzzleBack`, `flip`. A hint is drawn as a new board mark `h`.

### 11. The Chessnut Air

Touch and board work as in an offline game, with the puzzle's position as the accepted position (`lichess-play` decision 13's recogniser for puzzles, decision 2 above): the user sets the puzzle's position on the board (a mismatch is shown as in a game), plays the solution move physically, a wrong move is a mismatch (`Not the solution. Move the pieces back to match, then try again.`) and the reply of the opponent is lit on the board's LEDs for the user to make. The screen is always enough. The USB role rules are those of the game: the port stays `gadget` unless the user connected the board, a missing, unplugged or different board never changes the puzzle, and leaving the puzzle compares the board with the **saved game** again; nothing a puzzle does is written to the game. Whether a board move made while the opponent's reply is still to be made behaves well is checked in the Manual checks (M3).

### 12. Texts

All in `texts.rs` and `Texts.js`: `Puzzles`, `Solved {n} · Failed {m}`, `Not tried yet`, `Source`, `My mistakes`, `Difficulty`, `Easy`, `Medium`, `Hard`, `Expert`, `Theme`, `Any`, `Mate in 1`, `Mate in 2`, `Fork`, `Pin`, `Back rank`, `Discovered attack`, `Endgame`, `Hanging piece`, `Not used for My mistakes`, `Start`, `Hint`, `Try again`, `Next puzzle`, `Flip board`, `Back`, `{n} puzzles · {s} solved · {f} failed`, `{Side} played {san}. Find the best move for {Side}.`, `Find the best move for {Side}.`, `Correct. Keep going.`, `Solved!`, `Not the solution. Try again.`, `Hint: move the piece on {sq}.`, `Hint: {from} to {to}.`, `Line: {san…}`, `From your game`, `Puzzle rating {n}`, `No puzzles match. Choose another difficulty or theme.`, `No puzzles from your games yet. Analyse a game under Recent games.`, `The puzzle file could not be read.`, `Your puzzle list could not be read. Started a new one.`, `Your puzzle progress could not be read. Started again.`, `Your progress could not be saved.`, `Your puzzles could not be saved.`, `Puzzles are not available while a Lichess game is open.`, `Making puzzles… {done} of {total}`, `No puzzles from this game.`, `{n} puzzles from this game.`.

## Risks / Trade-offs

- **Licence of the database** is assumed CC0; task 1.1 checks it before anything is taken. Fallback: (b) only.
- **FEN convention of the database** (before the opponent's move) is from memory; a wrong assumption would show wrong positions. Task 1.2 checks it on real rows with the app's own validator (the user's first move must be legal after the opponent's first move; if the convention were the other, validation fails for most rows and the tool stops).
- **Depth 12 on a slow core finds few "clear" puzzles.** The gap rule discards doubtful ones; the number per game may be 0–3. Accepted: a few good puzzles beat many wrong ones. Manual M4 counts them on real games.
- **File size** is small (about 360 KB) and does not touch the package's size limits that matter (Stockfish and the net are about 40 MB).
- **Shared code with an unmerged change.** If both land in the same week, the second one moves code; the tasks name the moves.
- **The database is large (about 250 MB compressed)**; only the maintainer downloads it, once, and the sandbox may not reach it (an approval for `database.lichess.org:443` would be requested at that task, not now).

## Built (round 4: merge with `main`, section 9)

- **Specs are archived.** The OpenSpec specs live in `openspec/specs/` on `main`; the delta specs of this change (`specs/local-puzzles`, `specs/packaging`, `specs/start-menu`) still apply (`openspec validate local-puzzles --strict` passes).
- **One guard, not two.** `game-analysis` and this change each had a private stand-in for "a Lichess seek, game or puzzle is open". They are one now: `Controller::lichess_open()` (with the test-only field `lichess_lock`), used by `engine_allowed()` of the analysis and by `Puzzles` (menu notice, `puzzles` command). `lichess-play` replaces its body.
- **`Engine::analyse_lines(token, fen, lines)`** (section 9) is the two-line search; `Engine::analyse(token, fen)` stays as the one-line call (it is `analyse_lines(.., 1)`), so the callers of `game-analysis` did not change. `EngineEvent::Scored` gained `second: Option<Alternative>` (first move, score, moves). `MultiPV` is not set "after": every analysis search sends `setoption name MultiPV value <lines>` first, so a reused engine never keeps the other count, and the game's engine never searches with it.
- **Reading line 2.** `analysis::uci::parse_info_lines(line, lines)` returns the line number (`multipv`, 1 when the line has none) and refuses a number outside `1..=lines`; `parse_info` is the one-line case. `Collector` keeps the last accepted line with the greatest depth per number; both lines are taken from the greatest depth that both reached (a search cut in the middle of a depth still gives the depth before); the second line is used only when its first move is legal and differs from `best`, and its moves are cut at the first illegal one (`alternative`).

## Built (round 4: section 10, puzzles from mistakes)

- `puzzle/mine.rs` is the file (`mine.json`, strict, 200 puzzles, 100 processed games, 128 KiB, atomic through `progress::write_atomic`, a bad file renamed `mine.json.damaged`, a bad entry skipped); `puzzle/maker.rs` is the rules (`candidates`, `decide`, the constants 35, 15 and 12) and the state of the step (`Maker`), both without engine or clock. The step itself is in `controller/analysis.rs` (`launch_making`, `pump_making`, `finish_making`), one search per loop turn like the analysis, with `Engine::analyse_lines(.., 2)`.
- **The step starts** when the last position is recorded, and on `Analyse` for a complete result whose game was not processed. For a game with nothing to search (no `Mistake`/`Blunder` that passes) no engine starts: it is processed at once with `No puzzles from this game.` The viewer says `partial` for a complete result with its step still open, so the existing `Analyse` button is there; a result with nothing to make says `done` (the `Mistakes` button).
- **`Stop`** keeps the puzzles made, writes the list, does not mark the game processed, and the notice reads `Making puzzles stopped at 1 of 2. Tap Analyse to go on.` (a text this change adds). `Analyse` then searches the 12 positions again; the ones already stored are not stored twice, and the notice counts only the puzzles that were new.
- **The guard** is the one of the analysis (`engine_allowed()` before every `go`): a Lichess game that opens during the step stops it and kills the engine; with one open, the step is closed (`done`, no button) and the list is not read for it.
- **Deviations.** The list is read at the start of the app (a small file; the bundled file is still read lazily). The count line says `1 puzzle` for one. `lastSan` is also kept out of the status when it is longer than 8 characters or not plain ASCII. A puzzle of this source has no theme and no rating; its info line after solving reads `From your game · Line: Qxf7+ Kd8` (one line, two when it wraps).
- **Hang** of the engine during the second search is the engine's `Hung` (tested in `engine::tests::a_two_line_search_that_crashes_or_hangs_fails_like_a_one_line_search`); the controller treats it like the crash it tests (`an_engine_that_crashes_while_making_puzzles_keeps_what_was_made_and_the_analysis`).
