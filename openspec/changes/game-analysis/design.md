# Design

## Context

See `proposal.md`. What shapes the approach:

- `engine.rs` runs one Stockfish process that dies with the backend (`PR_SET_PDEATHSIG`), is started with `Hash` 16 and `Threads` 1, reads its output in a **reader thread** (lines ≤ 8192 bytes, a move token ≤ 5 characters), is polled by the controller loop (`next_event`, `due_in`), and recovers from a crash, an illegal answer or no answer in 20 s by killing the process (`Stockfish stopped.`, `Restart engine`). Today it only knows `go movetime 3000` and `bestmove`; every `info` line is dropped.
- `game-archive` (open, PAPER-18) keeps validated games in `games/<id>.json` (`id` 16 hex characters, `startFen`, `moves` in UCI, `colour`, `strength`, `result`, `source`, `endedAt`), loads them strictly, opens them in a viewer (`screen: "review"`, `Review {game, ply}`, `view {kind, ply, plies}`) and says later changes "may add files of their own next to the games, not inside them" (its decision 9). The viewer's rows are laid out down to the pixel (header 46 + 86 + 44, board 1404, button row 150, move list 142).
- `lichess-play` (open) decision 10: the local engine runs only in offline mode and only when no locking marker exists; `ensure_engine()` and `settle()` are guarded by it; a test with a fake engine's pid file proves it.
- The rules of `AGENTS.md`: no engine help in a Lichess game, seek or puzzle; engine output is untrusted; nothing panics; a saved game is never lost.
- Measured while planning, with Stockfish 17.1 in the sandbox (x86-64): depth 12 from the start position took 24,069 nodes and 72 ms (334 knps). The reMarkable 2 is a 32-bit Cortex-A7; a factor of 10 to 30 slower is a guess (unverified, Manual M1), which makes a quiet depth-12 search 1–3 s and a sharp middlegame one many times that. This is why every search has a time cap.

## Goals / Non-Goals

**Goals:** a game analysed once, in a time a user will wait for; marks that match what Lichess would show for the same game; a screen that works on e-ink; every untrusted input checked; data a later puzzle change can use.

**Non-Goals:** live analysis, opponent marks, MultiPV, puzzles, accuracy score, opening book.

## Decisions

### 1. Method

For a game with moves `m1 … mn` from `startFen` there are `n + 1` positions `P0 … Pn`. Each one that is not game-over (checkmate, stalemate, or a draw by insufficient material, decided by `shakmaty`) is searched once:

```text
setoption name Skill Level value 20      (once, at start; also UCI_LimitStrength stays false)
position fen <Pi>
go depth 12 movetime 2000
```

`depth 12` stops the search when it is reached; `movetime 2000` stops it after 2 s at the latest, whichever comes first. This gives a fast answer in quiet positions and a bounded one in sharp ones. MultiPV 1 (the default; not set). A game-over position gets its value from the rules: checkmate means the side to move has lost (`mated`), the others `cp 0`, and no search is done. The repetition and 50-move draws are **not** applied inside the analysis: each position is judged on its own by Stockfish from the FEN, so the evaluation of a position never depends on how it was reached (and a FEN carries no history anyway).

*Why `Skill Level 20`:* the game engine is set to the user's opponent strength (2…20). Analysis must not use the weakened play. The analysis engine is its own process (decision 5) and is configured freshly.

*Why not `movetime` alone or `depth` alone:* `movetime` alone makes quiet positions slower than needed and the numbers vary with the load of the tablet; `depth` alone has no upper bound on a slow core. Both together: the cap decides on a slow core, the depth on a fast one. The cap makes results depend on speed, so the file records `depth`, `movetimeMs` and the engine's name (`id name`, cut to 64 characters), to know what a number meant.

*Why MultiPV 1:* the better move is the best move of the position before the user's move. A second line would cost 50–100 % more time per position for something this change does not show (see open question 5).

*Why every position and not only the user's:* the evaluation before the user's move (`Pi`, best play) and after it (`Pi+1`) are both needed. The position after the user's move is the position before the opponent's, and the position after that is the user's next one, so every position is needed once; searching only the user's positions would need `Pi+1` anyway.

*Score.* UCI scores are from the **side to move**: `cp <n>` or `mate <n>` (negative: the side to move is mated). The file stores them as sent, from the side to move (the task asked for this). Conversion to the user's side happens when marks are worked out and shown.

### 2. Classification

Win probability, as Lichess computes it (**verified** 2026-12-30 against `lichess-org/scalachess` `core/src/main/scala/eval.scala` at commit 952c527 (`WinPercent.winningChances`: multiplier `-0.00368208`, `Cp.CEILING` 1000) and `lichess-org/lila` `modules/tree/src/main/Advice.scala` at commit afb84c4 (`CpAdvice`). **Deviation:** lila marks on the difference of *winning chances* (range −1…1), with thresholds 0.1/0.2/0.3; that is 5/10/15 points of win% (0…100), the same numbers. Lila also has a separate `MateAdvice` for mate created/lost with cp-based thresholds (−999/−700, 999/700), not used here: a mate is 100/0 and the same three thresholds apply; this is simpler and differs only in mate cases):

```text
cp is clamped to [-1000, 1000]
win%(cp) = 50 + 50 · (2 / (1 + e^(−0.00368208 · cp)) − 1)        0…100
mate for the side to move   → 100;  mated → 0
```

For the user's move number `i` (user is the side to move in `Pi`):

```text
before = win%(P_i from the user's side)               # the user at best play
after  = 100 − win%(P_i+1 from its side to move)        # the opponent is to move there
drop   = max(0, before − after)
mark   = Blunder     if drop ≥ 15
         Mistake     if drop ≥ 10
         Inaccuracy  if drop ≥ 5
         none        otherwise
```

and **no mark** when the played move equals the best move found in `Pi` (search noise must not make the engine's own choice a mistake), or when `Pi` or `Pi+1` has no evaluation (not analysed yet).

Numbers (computed from the verified formula, tested in `analysis/score/tests.rs`): at an equal position the first losses that are marked are **55 cp** (inaccuracy, 5.05 points), **111 cp** (mistake) and **169 cp** (blunder); the earlier figures −45/−90/−130 of the first draft were too small (45 cp is 4.1 points, 90 cp 8.2, 130 cp 11.7). At +600 cp (90.1 %) dropping to +300 cp (75.1 %) is 14.995 points: a mistake, just under the blunder line; the same drop from 0 to −300 is 25 points, a blunder. +900 to +700 (3.6 points) is not marked, +900 to +600 (6.4) is an inaccuracy. Missing a mate (100) that leaves +700 gives an inaccuracy (7.1), leaving +800 does not (4.99). Walking into a mate gives a drop to 0: a blunder.

*Why win probability and not centipawns:* 150 cp lost when ahead by +1000 changes nothing; 150 cp lost at 0 can decide the game. A fixed cp threshold marks the first and misses the second. The same function is also what the user sees on Lichess for the same game, so the two are comparable.

*Thresholds are not stored.* The file holds evaluations. Marks are worked out on loading (about 100 operations), so the numbers can change in a later version without a new analysis. A test pins the table.

### 3. Time on a reMarkable 2

Constants in one place, `analysis/mod.rs`: `DEPTH = 12`, `MOVETIME_MS = 2000`, `HANG_MS = 20_000` (the engine's existing limit), `SAVE_EVERY = 10`.

| Game | Positions | Typical (guess, 1 s) | Worst (2 s each) |
|---|---|---|---|
| 20 moves each side | 41 | 40 s | 82 s |
| 40 moves each side | 81 | 80 s | 162 s |
| 80 moves each side | 161 | 160 s | 322 s |

*Measured in the sandbox (task 1.3, x86-64, Stockfish 17.1, `Threads 1`, `Hash 16`, `Skill Level 20`, `go depth 12 movetime 2000`, a recorded 40-move game of 81 positions, `backend/tests/analysis_measure.rs`)*: every position reached depth 12 long before the cap; total 7.9 s, average 98 ms, median 83 ms, 90th percentile 169 ms, worst 349 ms; nodes: minimum 1,842, median 13,527, maximum 98,972. The test `analysis_measure.rs` sends each position as a FEN (as the analysis will; no game history) and on a second run measured total 4.1 s, average 50 ms, median 34 ms, 90th percentile 87 ms, worst 469 ms, nodes median 13,757, maximum 147,750; the numbers vary from run to run with the load. The cap was never reached, so on this machine `movetime` plays no role. On the tablet a factor of 10 to 30 (a guess) gives 1 to 3 s average and a worst case above 2 s, where the cap decides; M1 measures it.

*Recorded engine output (task 1.1, `backend/tests/fixtures/analysis/`)*: the grammar of decision 6 matches what Stockfish 17.1 prints. Seen: `info depth 0 score mate 0` plus `bestmove (none)` for a checkmated position, `info depth 0 score cp 0` for a stalemate (both rejected by depth 1..127: no usable line), `upperbound` lines at the end of a long search (rejected), `multipv 2` and `3` lines with `MultiPV` set (rejected), `bestmove X ponder Y`, `info string NNUE …` lines. A position with one legal move still gets a normal depth 12 line (`one_legal_move.txt` is a mated-in-1 position with one reply). Real lines carry `seldepth`, `nodes`, `nps`, `hashfull`, `tbhits`, `time`, `multipv`, all handled; `wdl`, `currline`, `refutation` and `showrefutations` are not printed by default and make a line `None` if they ever are.
Unverified: the "typical" column assumes 1 s per position on average; Manual M1 measures it with a real game on the tablet and the constants are set from the result (open question 1). Game-over positions cost nothing, and a game that ends in mate saves one search.

*Progress.* The notice line of the viewer shows `Analysing… 23 of 81 · about 60 s left`; the time left is the average time per finished position times the positions left, rounded up to 10 s, shown from the third finished position on. It is sent in the state (`analysis: {state, done, total, secondsLeft}`) after each position, but the frontend redraws that line only when the text changed (so at most once per position, never the board).

*Usable screen.* One position is one `go`; the controller loop already `poll`s the AppLoad socket and the engine's channel (`next_event(wait)`), so a command is answered within the loop wait, as for the game's engine. The controller never waits for the engine inside a command. The user can step through the game, flip the board and open the list while the analysis runs; marks that are already known (finished positions) appear when both positions of a move are done.

*Stop.* `Stop` sends `stop` (`Engine::abort_search`); the search ends with a `bestmove` within milliseconds, which is thrown away (a stopped position is not recorded); if none arrives in 2 s the engine is killed. The finished positions are saved, and the notice reads `Analysis stopped at 40 of 81. Tap Analyse to go on.`

*Saving and resuming.* The result file is written when 10 more positions are done, at the end, on `Stop`, on leaving the viewer and on a failure; each write replaces the whole file (temp file, `fsync`, rename, `fsync` of the directory, as `game-archive`). A file with fewer than `n + 1` positions is **partial**; `Analyse` on a game with a partial file goes on at the first missing position, provided the settings (`depth`, `movetimeMs`) and the game's digest match. A complete file is never written again: the button reads `Mistakes`. A write that fails shows `The analysis could not be saved.` in the notice line and the analysis goes on in memory (it can be viewed; the next write tries again).

### 4. Which games, and the engine rule

- **Games:** every entry the archive loads: offline games (`source: stockfish`), unfinished ones (`left`), and, once `lichess-play` stores them, Lichess games (`source: lichess`), all standard chess from a legal `startFen`. A game with 0 moves has nothing to analyse: `Analyse` is drawn inactive.
- **Guard.** `engine_allowed()` is true only in offline mode (`screen` is not a Lichess screen, no seek, no Lichess game, no puzzle) **and** no locking `lichess.json` marker exists. It is the guard of `ensure_engine()` and `settle()` in `lichess-play`; here it is called before the analysis engine is started, at **every** `go` (so a marker that appears or a mode that changes in the middle ends it), and in the command `analyse`. If false: no engine process is started, and the notice says `Analysis is not available while a Lichess game is open.` Entering seek, game or puzzle, which kills the engine in `lichess-play` (decision 10), stops a running analysis first: the analysis engine is that engine.
- **A finished Lichess game** (the archive holds only ended games) is analysed like any other. It is read from `games/` and needs no network. The viewer is a menu screen; Lichess games are not open then; and the guard makes sure.
- **Test with the fake engine:** a test like `engine_off` of `lichess-play` (pid file, `go` log) proves that with a locking marker present or in a Lichess mode no engine process starts for `analyse`, and that an analysis in progress is stopped and the engine gone when a seek starts.

### 5. The engine has one owner at a time

On the tablet one core is shared with the UI. A second engine process at the same time (game reply and analysis) would double the load and the memory (`Hash` 16 MB each). So:

- The **game** needs the engine when it is the engine's turn in a game in progress (a reply is pending or being computed) or the engine is stopped with a reply pending. Then `Analyse` is inactive and the notice reads `Stockfish is playing its move. Try again in a moment.` (the reply comes within seconds; for a stopped engine the user first goes through `Restart engine` in the game, text `Stockfish stopped.`).
- Otherwise `Analyse` kills the **game engine** if one is idle, starts a fresh `Engine` (`EngineConfig::new(path, 20)`, so `Skill Level` 20) and runs. The analysis owns it until it ends, is stopped, or the user leaves the viewer; then `kill()`. The game's engine is started again by the normal `settle()` the next time it is needed (as after any `kill`), so nothing in the game's code path changes.
- While the analysis owns the engine **no command can make the game need it**: the viewer ignores game commands (`game-archive`), `Menu` and `Recent games` stop the analysis first, and `settle()` is guarded by `analysis.running()`. A test sends `continue`, `newGame`, `restartEngine` and `takeBack` during an analysis and asserts the analysis is stopped (or the command refused) and never two engine processes exist.

The Chessnut Air is not involved: the viewer ignores the board.

### 6. Reading `info` lines (untrusted)

The reader thread keeps its existing line limit (8192 bytes; longer lines are dropped whole, not parsed) and a new `parse_info(line) -> Option<Info>`:

- The line must start with the token `info` and be ASCII; any other byte, a line over the limit, or `info string …` gives `None`.
- Tokens are split on single spaces. Known keys: `depth <u32 1..=127>`, `multipv <u32>`, `score cp <i32>` or `score mate <i32>` optionally followed by `lowerbound` or `upperbound`, and `pv <move>…` (takes all remaining tokens). Other keys (`seldepth`, `nodes`, `nps`, `time`, `hashfull`, `tbhits`, `currmove`, …) are skipped together with their one value; an unknown key makes the line `None`, not a guess.
- Accepted values: `cp` within ±32,000 (outside: line dropped), `mate` non-zero and within ±999, `multipv` equal to 1 (or absent), a `score` with `lowerbound`/`upperbound` is **not** accepted (it is not exact), a move token matches `[a-h][1-8][a-h][1-8][qrbn]?`, at most 8 moves taken from the `pv`.
- Duplicate keys, a missing value, a `pv` without a score before it, a number that does not parse: `None`. Nothing panics; an `info` line costs no allocation beyond the small `Info`.
- When `bestmove` arrives the reader reports `Scored {token, best, score, pv, depth}`: `best` is the `bestmove` token (checked as 4–5 characters like today); `score` and `pv` are from the **last accepted** `info` line with the greatest `depth`. If there was none (`info depth 0 score cp 0` and `bestmove (none)` for a game-over position, or no usable line), the position fails: it is the same failure as no answer.
- The controller checks the result with the game logic before it is stored: `best` must be legal in `Pi`; the `pv` is cut at its first illegal move (applied one by one with `shakmaty`), and a `pv` whose first move is not `best` is replaced by `[best]`. An illegal `best` is `Failure::IllegalMove`: the engine is treated as failed.

Recorded real output (task 1.1) and invented hostile lines (a 10 MB line, `score cp 99999999999`, `pv` with 1000 moves, non-UTF-8 bytes, `info depth 12 score mate 0`) are the test inputs.

### 7. Crash, hang, illegal answer, close

- **Crash or hang (20 s without `bestmove`).** As for a game move: the process is killed, the analysis state becomes `stopped`, the finished positions are saved, and the notice reads `Stockfish stopped.` plus ` Tap Analyse to try again.` The `Analyse` button then starts a **new** engine and resumes at the failed position. There is no automatic retry: a position that crashes the engine twice would loop. A second consecutive failure at the same position does the same; the user may stop trying.
- **Illegal or unusable answer** (illegal `best`, no valid `info`): the same as a crash.
- **The app closes** (socket closed, SIGTERM, tablet shut down): the engine dies with the backend (`PR_SET_PDEATHSIG`); the last 10-position save is on disk; the start never resumes by itself (the user taps `Analyse`). With a partial file whose game is gone, the file is an orphan (below).
- **Tablet asleep during a position.** Unverified; at worst the 20 s rule fires on wake-up and shows `Stockfish stopped.` (M4).
- **Engine missing** (`available_engine` finds nothing): `Analyse` is drawn inactive and the notice reads `Stockfish is not available.`

### 8. The result file

`<data dir>/analysis/<id>.json`, where `<id>` is the game's id. A separate directory, not `games/`, so the archive's directory rules (regular files named `<16 hex>.json`, at most 200 entries) are untouched and nothing of ours can be read as a game.

```json
{"version":1,"id":"9f2c41d07ab3e655","plies":62,"movesFnv":"00f1a8c3d2e45b17",
 "engine":"Stockfish 17.1","depth":12,"movetimeMs":2000,
 "positions":[
  {"cp":28,"best":"e2e4","pv":["e2e4","e7e5","g1f3"]},
  {"cp":-31,"best":"e7e5","pv":["e7e5","g1f3"]},
  {"mate":-3,"best":"d8h4","pv":["d8h4"]},
  {"over":"mate"}
 ]}
```

- `positions[i]` is the evaluation of `Pi`, from its side to move: `cp`, or `mate` (negative: the side to move gets mated), or `over` (`mate`, `stalemate`, `draw`) with no `best`. `best` is the engine's best move in UCI; `pv` at most 8 moves, all legal.
- `movesFnv` is the FNV-1a 64 bit of the game's `startFen` and moves joined by spaces, as 16 hex characters, and `plies` their count. The game file can be replaced under the same id (take back after an end, then the game ends differently, see `game-archive` decision 3); an analysis whose digest does not match is **stale**: it is ignored and replaced when the user taps `Analyse`. A stale file never marks a move.
- Loading is strict, like the archive: size ≤ 256 KiB (1,001 positions of at most 120 bytes, with room), `deny_unknown_fields` (the `second` field of open question 5 is added with a version-1 reader that knows it, in the later change), `version` 1 only, `positions.len() ≤ plies + 1`, every move a legal UCI move in its position (replayed once), numbers in the accepted ranges, strings short. A bad file is ignored (treated as no analysis), renamed once to `<id>.json.damaged` if no such file exists, never deleted, never panics; the viewer just offers `Analyse`.
- **Orphans.** At start and after the archive's pruning, files `analysis/<id>.json` whose game is not in the archive list are deleted (and `.tmp` files). The archive is the owner; this keeps at most 50 analysis files, 12.5 MB at the hard limit, about 6 KB each in practice (81 positions × about 70 bytes).
- **Atomic.** The same helper as the archive's (temp file `<id>.json.tmp`, `fsync`, rename, `fsync` of the directory), directory created at the first write. A crash in the middle leaves the old file or none.
- **Does not touch the game.** A failing or damaged analysis never changes `save*` or `games/` (tested: bytes and modification times).

### 9. Marks, and what the screen shows

*State computed by the backend* (the frontend holds no chess rules and no thresholds):

```text
analysis: {state: "none"|"running"|"partial"|"done"|"stopped"|"failed",
           done, total, secondsLeft, counts: {inaccuracy, mistake, blunder}} | null
marks:    [{ply, san, number, class, symbol, evalBefore, evalAfter, bestSan, bestUci, playedUci}]   (user's moves only)
mark:     {…one of the marks…} | null          # the one the viewer shows
```

`ply` is the 0-based index of the move (the position before it is `Pply`). `san` is the SAN of the played move and `bestSan` of the better one, both computed in `Pply` (a `bestSan` of a legal UCI move cannot fail). `evalBefore` is the text for the user's side, `evalAfter` after the played move. Texts:

- Evaluation: `+0.4`, `−5.2` (U+2212, to one decimal of a pawn, cp / 100 rounded), `Mate in 3`, `Mated in 3`, `0.0`. Beyond ±10 pawns `+10+`/`−10+`.
- Class: `Inaccuracy` (`?!`), `Mistake` (`?`), `Blunder` (`??`).
- Counts: `1 blunder · 2 mistakes · 3 inaccuracies` (zero classes left out), or `No mistakes found.` when there are none and the analysis is done.

*Viewer (screen `review`)* — all of this lives in the viewer of `game-archive`; the rows and sizes below replace that change's row only for games that can be analysed.

- **Button row.** Seven buttons of 200 × 150 px: `Recent games`, `Start`, `Back`, `Forward`, `End`, `Flip board`, and the analysis button. It reads `Analyse` (state none, partial, stopped, failed), `Stop` (running) or `Mistakes` (done). It is inactive for a game of 0 moves, no engine, or the guard of decision 4.
- **Progress** in the notice line (decision 3), the game screen's status line stays `Move 12 of 31`.
- **Marks in the move list.** The user's marked moves get the symbol after the SAN (`Qxf7??`) and a bold weight; the highlight of the current move (`game-archive`) is unchanged. Not colour only.
- **Mistakes mode** (`view.mode = "mistakes"`, entered by `Mistakes` from the viewer or by a row of the list): the button row turns into seven buttons: `Close`, `List`, `Previous`, `Next`, `Back`, `Forward`, `Flip board`. `Close` returns to the normal viewer at the same ply. `Previous`/`Next` go to the previous/next mark (inactive at the ends); `Back`/`Forward` step one ply as in the viewer, so the user can see the played move and what follows; leaving the marked ply hides the arrows, returning to it shows them again. `List` opens the list.
  - Opening a mark shows the position **before** the played move (`Pply`), the status line `12. Qxf7?? — Blunder` (`12… Qxf7??` for Black), the notice line `Better: Nc3 (+0.4). After your move: −5.2.`.
  - **On the board:** the played move as a **thin outlined arrow** (a two-line outline, hollow), the better move as a **thick solid black arrow**, both drawn over the board from the centre of the origin square to the centre of the target. If both have the same origin they stay distinguishable by line style, not by colour (greyscale e-ink). The squares' own last-move marks stay as `game-archive` draws them. Castling arrows go from the king to its target; en passant ends on the target square. If the played move equals the better one (cannot be, no mark) nothing is drawn twice.
  - **Evaluation bar.** In Mistakes mode the move-list area (142 px) is split: a bar of 36 px on top and the move list in the remaining 106 px (two rows instead of three). The bar is full width, outlined, black fill from the left for the user's win probability (`after` of the position shown, or the `before` at a marked ply: it shows the evaluation of the **shown position** from the user's side), with the number at its end (`+0.4`) in a white box when it lies inside the fill. Not drawn outside the mode, and not for an unanalysed position.
- **List screen** `screen: "marks"`: header `Mistakes` and `Page 1 of 2`, eight rows of 150 px, nav row of three 150 px buttons `Game` (back to the viewer, same ply), `Earlier`, `Later` (outline only at the ends, not hidden). A row: line 1 (large) `12. Qxf7??  Blunder`, line 2 (small) `You had +0.8, now −4.1 · better Nc3`. Tapping a row opens Mistakes mode at that mark. Empty (analysis done, no marks): `No mistakes found.` and the `Game` button. Paging replaces the rows only; no full-screen refresh, no scrolling (as the `Recent games` list).
- **Refresh.** Progress changes the notice line only. A mark opens with dirty squares = those that differ from the position before, plus the arrows' squares (a mark is a rectangle of its squares' union), the bar, the status line and notice. `Previous`/`Next` between marks: squares that differ between the two positions plus the arrows' old and new squares. No full-screen refresh for any of it; no animation.
- **Backend commands:** `analyse`, `analysisStop`, `marksOpen {index}` (a hostile index is rejected without change), `marksStep {to: "previous"|"next"}`, `marksClose`, `marksList`, `marksPage {page}`; all others as the viewer. A command in the wrong state is ignored with the same state sent back.
- **New state fields** are cleaned in `State.js` with a fallback (unknown `state`, counts negative, `mark` with moves that are not UCI squares: the screen shows the plain viewer).

### 10. For `local-puzzles`

The file holds, for every position `Pi`, `best` and `pv` from the side to move, and the viewer's marks are derived from it by a function that is public in the backend, `analysis::marks(game, file, colour) -> Vec<Mark>` with the fields above and the **position before** the move as FEN. A later change can turn each `Mistake`/`Blunder` into a puzzle: start FEN `Pply`, the solution `best` (and `pv`). Open question 5 says what is missing for "only move" puzzles and where it can go (an optional field on the same positions, version 1). Nothing else in this change prepares puzzles.

### 11. Texts

All texts are in `texts.rs` and `Texts.js`: `Analyse`, `Stop`, `Mistakes`, `List`, `Previous`, `Next`, `Close`, `Game`, `Earlier`, `Later`; `Analysing… {done} of {total} · about {n} s left` (`about 2 min left` from 100 s: rounded up to 10 s below 100 s, to 30 s above, minutes as `min`), `Analysis stopped at {done} of {total}. Tap Analyse to go on.`, `Stockfish stopped. Tap Analyse to try again.`, `Stockfish is playing its move. Try again in a moment.`, `Stockfish is not available.`, `Analysis is not available while a Lichess game is open.`, `The analysis could not be saved.`, `No mistakes found.`, `Mistakes` (list header), `Better: {san} ({eval}). After your move: {eval}.`.

## Risks / Trade-offs

- **Speed is a guess.** Decision 3's numbers are not measured on the tablet. The caps bound the worst case (2 s a position) and everything else is a constant; Manual M1 decides.
- **Depth 12 is shallow.** Marks near the threshold can differ from a deeper analysis (Lichess uses far more). Accepted: it finds the clear errors, which is what is useful to learn from, and a cap on time is the price of a 32-bit ARM tablet. The file records depth and time.
- **`movetime` makes results load-dependent.** The same game analysed twice may differ by a few centipawns. It is analysed once and cached, so the user sees one consistent result.
- **Lichess thresholds** were checked against the source of `scalachess` and `lila` (decision 2); only the mate cases are simplified.
- **Dependency on two open changes.** `game-archive` and `lichess-play` are not merged. The viewer's layout is re-checked when `game-archive` is merged; the guard is a one-line function until the marker exists.
- **One engine owner** costs the user a short wait ("Try again in a moment") in one rare case: viewing an archived game while the engine still plays a reply in a game in progress.
- **The evaluation bar and the arrows cost QML work** that has to be tested without the tablet (`qmltestrunner`) and looks right only on the tablet (Manual M2, M3).
- **Disk:** at most 50 files of ≤ 256 KiB; in practice about 6 KB each.

## Notes from the implementation (round 2)

- `EngineConfig::new(path, 20)` of decision 5 is `analysis_config(path)` in `engine.rs`: `Strength::Max` (`UCI_LimitStrength` false and `Skill Level` 20, since `engine-elo` replaced the level numbers).
- `Engine::analyse(token, fen)` keeps the last exact `info` line in the reader thread (only while an analysis runs; play still drops every `info` line) and checks the best move and the line against the FEN in the engine (`analysis::uci::checked_line`) before it emits `EngineEvent::Scored`. An illegal best move and "no usable line" are both `Failure::BadMove` (no new failure kind); a game ignores `Scored` (`apply_event` returns `Dropped`).
- A stopped analysis search has 2 s to answer `stop` (`STOP_GRACE`); then the engine is killed and `next_event` reports `Died { Hung }`. Play is unchanged.
- `Engine::start_exclusive(cfg, Some(&mut game_engine))` kills and reaps the game's engine before the analysis engine is spawned; the controller uses it at the start of an analysis.

## Notes from the implementation (round 3, the backend wiring)

- **The Lichess guard.** `lichess-play` is not merged, so `Controller::engine_allowed()` is `!lichess_open()`, and `lichess_open()` is a private function that is always false outside the unit tests, where a test-only field (`lichess_lock`) switches it on. It is asked in the `analyse` command, before every `go` (a lock that appears stops the run, saves, and kills the engine) and in `blocker()` for the state. `lichess-play` replaces the body of `lichess_open()`.
- **Where the code is.** `controller/analysis.rs` holds the commands, the per-loop `pump_analysis` (one `go` per turn, `next_event(ZERO)`: the loop never waits for the engine; while a search is in flight the loop waits at most 20 ms for the socket, `SEARCH_WAIT`), the saves (every 10 positions, at the end, on `Stop`, on leaving, on a failure, on shutdown) and the state fields. `controller.rs` only has the field, the new screen, the dispatch and the guards.
- **State.** New top-level fields: `analysis` (`state`, `done`, `total`, `secondsLeft`, `counts`, `marks`, `canStart`, `evaluation {text, percent}` in Mistakes mode, `markedPlies`), `marks`, `mark` (only at the marked ply of Mistakes mode) and `marksView` (the page of the list on screen `marks`: `page`, `pages`, `count`, `rows [{index, title, detail}]`, `empty`). `view.mode` is `viewer` or `mistakes` for an archived game. `moves` of the viewer carry the symbols (`Qxf7??`), `analysis.markedPlies` says which. The key count of the state is 31. `canStart` is false while running, when done, with no move, with no engine, behind the Lichess guard and while the game's engine is computing its reply; the reason is in the `notice`.
- **Progress.** While running the line shows the number of the position being searched (`Analysing… 1 of 81`, the position after 22 finished ones is `23 of 81`); after `Stop` it shows how many are finished (`Analysis stopped at 40 of 81`).
- **Engine name.** The file records `Stockfish`, not the engine's `id name`: the reader drops those lines and a hostile flood of them would need the same care as the `UCI_Elo` lines for little use.
- **`Stop`.** The engine gets `stop` and stays until it has answered (or the 2 s grace of round 2 has passed), then goes; leaving the viewer and shutdown kill it at once.
- **Orphans** are removed at start and after every write of the archive (which prunes), never when the archive could not be read.
- **Not tested at controller level:** the 20 s hang (the limit is not injectable through `Settings`; the engine-level test covers it) and a real `serve` loop (the controller methods are driven directly, as the other controller tests do).

## Notes from the implementation (round 4, the viewer)

- **`analysis.markIndex`** (a whole number in Mistakes mode once a mark was opened, else null) is new in the state: `Previous` and `Next` go from the mark opened last, also after the user stepped away from its ply, so the frontend needs it to draw them inactive at the ends. Test: `black_as_the_user_gets_marks_on_black_moves_with_a_black_move_number`.
- **The button reads `Mistakes` only for `done`** (review round 6: a partial result with a mark could never be finished, since nothing else sends `analyse`). A partial, stopped or failed result reads `Analyse`, and the notice of a partial result says `Analysis stopped at N of T. Tap Analyse to go on.`; the marks found so far stay in the move list. The button is also drawn inactive when the state has no `analysis` block.
- **The arrow head is two bars** from the tip (a chevron), not a filled triangle: a triangle made from a clipped, turned square is not drawn right in a turned item (seen in an offscreen render), and `QtQuick.Shapes`/`Canvas` may be missing from the tablet's Qt. The played move is a hollow double-line shaft with thin bars, the better one a thick solid shaft with thick bars. The look on the tablet is manual check M2/M3.
- **The dirty set of an arrow** is the rectangle of its two squares (old and new arrows both), added to the squares whose piece or mark changed; a flipped board redraws all squares as before. `Board.snapshot` has two more fields, `arrows` and `bar`, and the `buttons` key of the row now includes the analysis button and the ends of the marks.
- **`State.js` allows `?` and `!` in a SAN** (up to 14 characters) so that `Qxf7??` is not replaced by `?`.

## Notes from the review (round 6)

- **Deferred (A11):** the state's `marks` array is sent on every message although the frontend only uses its length (for `Next`); it is bounded and small, and a later change may replace it by a count.
- The test `A finished Lichess game` is added by `lichess-play`, which introduces the Lichess source of an archived game.
