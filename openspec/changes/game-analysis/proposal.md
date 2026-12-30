# Proposal

## Why

The user can now keep and look through finished games (`game-archive`), but not learn from them. The idea of Paperchess names the next step: let the local Stockfish go through a game after it ended, mark where the user went wrong, and show what would have been better. This is useful on a tablet with no network and no Lichess account, and it is the base for `local-puzzles` (puzzles from the user's own mistakes), which needs the position and the best move of each mistake.

## What Changes

- **Analyse a stored game** (new capability `game-analysis`): the viewer of an archived game gets an `Analyse` button. The backend asks the local Stockfish for an evaluation and a best move of every position of the game, one `go depth 12 movetime 2000` at a time (MultiPV 1, no strength limit), and shows its progress. The user can stop it, and can step through the game and look at the board meanwhile.
- **Marks** (`game-analysis`): from those evaluations the app classifies each of the **user's** moves with the win-probability drop that Lichess uses: `Inaccuracy` (≥ 5 points), `Mistake` (≥ 10), `Blunder` (≥ 15), see `design.md`. A move that is the engine's best move is never marked.
- **Screen** (`game-analysis`, viewer): `Mistakes` opens a list of the marked moves (8 per page); tapping one shows the position before that move with the played move and the better move drawn on the board, an evaluation number and a bar, and `Previous`/`Next` go to the other marks. Marks also show in the move list (`Qxf7??`).
- **Cached in a file** (`game-analysis`): the result is written to `analysis/<game id>.json` (atomically, every 10 positions and at the end), so a game is analysed once, a stopped or interrupted analysis goes on where it stopped, and the data for `local-puzzles` (position, best move, short line) is on disk.
- **Engine** (`engine`): a way to ask the engine for the score of one position, a strict reader of its `info` lines, and the same crash and hang recovery as for a game move. The analysis owns the engine while it runs; the offline game never needs it at the same time.
- **The engine rule holds**: no analysis while a Lichess game, seek or puzzle is open or while the Lichess lock marker of `lichess-play` exists. A **finished** Lichess game, once `game-archive` stores those, can be analysed like any other.

Out of scope, deliberately:

- Live analysis or hints in a running game, an evaluation bar during play, analysis of the opponent's moves, opening names or an opening book, endgame tablebases.
- Puzzles themselves (`local-puzzles`), export, sharing, or the analysis of Lichess by the Lichess server (`/api/.../analysis` is not used: this is the local engine).
- Several variations per position (MultiPV 2 or more), a configurable depth, background analysis after the user left the viewer.
- Analysis of games that are not in the archive (an imported PGN, the running game).
- Changing `README.md` before the code exists (tasks do that last).

Works offline? **Yes, fully.** Local Stockfish, local files; nothing is sent anywhere.

## Capabilities

### New Capabilities

- `game-analysis`: when a game can be analysed, the method and the classification, progress and cancelling, the cached result file, the list of marks, the board marks and the evaluation, failures, the data kept for puzzles.

### Modified Capabilities

- `engine`: scoring one position (`go depth 12 movetime 2000`, no strength limit), reading `info` lines strictly, recovery as for a move, and the engine kept to one owner at a time.

## Impact

- Depends on `game-archive` (open change, task PAPER-18): its viewer, `Review {game, ply}`, the loader of validated games, the stored fields (`startFen`, `moves`, `colour`, `source`, `id`) and its `view` state. The viewer's button row, move list and `games/` folder are that change's; the deltas for them are written here as requirements of `game-analysis`, because the capability `game-archive` does not exist in `openspec/specs/` yet. Implement after `game-archive` is merged; the viewer tasks (7, 8) re-check the row layout then.
- Depends on `lichess-play` (open) only for the engine rule: the guard `engine_allowed()` is the one of that change's decision 10 (offline mode and no locking marker). If `lichess-play` is not merged yet, the guard is "always offline" and gets the marker condition when it lands.
- New backend modules `backend/src/analysis/` (`uci.rs`, `score.rs`, `store.rs`, `run.rs`, `marks.rs`); `engine.rs` gains `analyse` and one event; `texts.rs`, the controller (screens, commands) and the state message grow; new QML `MarksScreen.qml`, an arrow layer and an evaluation bar in `GameScreen.qml`.
- New files: `<data dir>/analysis/<id>.json`, at most 256 KiB each, one per analysed game, removed when the game leaves the archive. No new dependency.

## Open questions

Each has a recommendation; none blocks the work.

1. **Depth and time per position.** Recommended `depth 12` with a hard cap `movetime 2000`. Unverified on the tablet: Manual check M1 measures it and the two numbers are constants in one place. If a whole game takes longer than 4 minutes on a reMarkable 2, lower to depth 10 / 1500 ms.
2. **Thresholds.** Recommended: the win-probability drop of Lichess (5, 10, 15 points). Alternative: centipawn loss (50/100/200), simpler but wrong near a decided position. The thresholds are not stored in the file, so they can change without a new analysis.
3. **Whose perspective?** Recommended: every number and the bar are from the **user's** side (`+0.4` is good for the user, whichever colour or board direction). The alternative, White's side, is what books and Lichess show, but turns every sign around for a Black player.
4. **May the analysis go on after the user leaves the viewer?** Recommended: no. Leaving (`Recent games`, `Menu`) stops it and keeps what is done; `Analyse` then goes on. A background run would compete with the game's engine on one slow core and need a second owner of the engine.
5. **Second-best move for puzzles.** A puzzle wants "the only good move". MultiPV 1 cannot say that. Recommended: not now; `local-puzzles` may add a second pass with MultiPV 2 on the few marked positions, and the file leaves room (optional `second` field, version stays 1).
6. **Mark the opponent's moves too?** Recommended: no; the screen is about the user's play and half of the work (list, bar, counts) would double.
7. **An accuracy percentage per game** (as on Lichess)? Recommended: not now; the counts are enough, and the number needs its own formula and tests.
8. **Count in `Recent games` rows** (`2 blunders`)? Recommended: later, it changes the list of `game-archive`.
9. **Tablet asleep during an analysis.** Unverified whether the 20 s hang rule trips on wake-up; the effect is only `Stockfish stopped.` and a resumable analysis (Manual check M4).
