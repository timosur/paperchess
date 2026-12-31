# Proposal

## Why

The idea of Paperchess ends with puzzles: practice that works on a tablet with no network. `lichess-play` (open) adds Lichess puzzles, but they need a sign-in and Wi-Fi, and they come from strangers' games. Two things can be offered offline: a **bundled set** taken from the Lichess puzzle database, and **puzzles from the user's own mistakes** that `game-analysis` (open, task PAPER-22) finds. Both are checked against a stored solution, so the engine is not needed to solve them.

## What Changes

- **Bundled puzzles** (new capability `local-puzzles`): a curated set of about 3,000 puzzles from the Lichess puzzle database (CC0 — licence to be verified before use), stored in one text file in the package. A build-time tool picks them (rating bands, a fixed list of themes, popularity) and validates every one (legal FEN, every solution move legal). A test validates the committed file again.
- **Puzzles from the user's own mistakes** (`local-puzzles`, `game-analysis`): when an analysis is complete, each `Mistake` or `Blunder` whose better move is *clearly* the only good one (a second search with two lines, `MultiPV 2`) becomes a puzzle: position before the mistake, the best move, the move the user played. Kept in one file in the data directory, independent of the archive.
- **Solving** (`local-puzzles`): by touch or on the Chessnut Air; the move is checked against the solution (or any checkmate); the opponent's replies are played; `Hint` (two steps); `Try again`; `Next puzzle`; the result of the **first** attempt is recorded.
- **Choice and progress** (`local-puzzles`): a `Puzzles` screen with the source (`Puzzles`, `My mistakes`), the difficulty (`Easy`, `Medium`, `Hard`, `Expert`) and a theme; counts `Solved`/`Failed` per source; no local rating (see Open questions).
- **Start menu** (`start-menu`): a `Puzzles` button.
- **Package** (`packaging`): the puzzle file and its credit (`THIRD_PARTY.md`).
- **Second search** (`local-puzzles`): after the last position of an analysis the app runs a two-line search on the marked positions and keeps the puzzles that pass. This is the "second-best move" that `game-analysis` left open (its open question 5). It is written as requirements of `local-puzzles`, because the capability `game-analysis` is not in `openspec/specs/` yet; the implementation changes the analysis run.
- **Shared with `lichess-play`**: one puzzle screen, one move checker, one board-recognizer setting for puzzles (see `design.md`, decision 2).

Out of scope, deliberately:

- Puzzles from Lichess (that is `lichess-play`), reporting anything to Lichess, a download of puzzles at runtime, puzzle themes shown before solving, puzzle streaks, timed or "storm" modes, daily puzzles.
- Puzzles of several user moves from the user's own games (only one move; see `design.md` decision 5), puzzles from the opponent's mistakes, puzzles from a game that is not archived.
- A local puzzle rating, syncing progress, an editor, import of other puzzle sets.
- Changing `README.md` before the code exists (the last task does that).

Works offline? **Yes, fully.** Both sources are local files; the bundled file is part of the package; nothing is sent anywhere and nothing is fetched at runtime.

## Capabilities

### New Capabilities

- `local-puzzles`: the two sources, the puzzle file formats, validation, the solving rules, hints, progress, selection, the board, failures.

### Modified Capabilities

- `start-menu`: the `Puzzles` button.
- `packaging`: the puzzle file in the package, the credit and the licence note.

## Impact

- Depends on `game-archive` (open, PAPER-18) and `game-analysis` (open, PAPER-22) for part (b) only; part (a) needs neither. Both branches existed when this was written and were read. Part (b) needs `Engine::analyse`, the analysis file and `analysis::marks` of `game-analysis`.
- Depends on `lichess-play` (open) only for sharing: its puzzle screen and checker. Whichever change is implemented second adapts to the first (`design.md` decision 2); neither blocks the other.
- New backend modules `backend/src/puzzle/` (`model.rs`, `bundled.rs`, `mine.rs`, `progress.rs`, `select.rs`, `check.rs`), a tool `tools/make-puzzles/` (not shipped), new QML `PuzzlesScreen.qml` and the puzzle screen shared with `lichess-play`; `texts.rs`, the controller and the state message grow.
- New files: `puzzles/bundled.tsv` in the package (about 330 KB), `<data dir>/puzzles/mine.json` (≤ 200 entries, ≤ 128 KiB), `<data dir>/puzzles/progress.json` (≤ 256 KiB). No new dependency.

## Open questions

Each has a recommendation; none blocks the work.

1. **One source or both, and in which order?** Recommended: both, bundled first (sections 1–8, nothing to wait for), mine second (sections 9–11, after `game-analysis` is merged). One change, one pull request, as the board member wants.
2. **Local puzzle rating?** **DECIDED (board member, recommendation taken).** Recommended: no. A made-up Elo next to Lichess ratings misleads, and counts plus the four bands are enough. Revisit if the user wants a goal.
3. **How many bundled puzzles?** **DECIDED (board member, recommendation taken).** Recommended: 3,000 (about 330 KB). 10,000 would be about 1.1 MB: also fine for the package, but nobody solves them on a tablet. The number is one constant of the tool.
4. **Are puzzles from mistakes limited to the clear "only move" case?** Recommended: yes (gap of at least 15 win-percentage points between the best and second-best move), so no engine is needed to check a move. The cost is that fewer mistakes become puzzles.
5. **Several moves in a puzzle from a mistake?** **DECIDED (board member, recommendation taken).** Recommended: no, one move. A forced continuation needs a two-line search at every step. A later change may add it.
6. **Does a mate in any number of moves also count?** **DECIDED (board member, recommendation taken).** Recommended: yes, any checkmate counts as a solution (as Lichess does), for both sources.
7. **Show themes?** **DECIDED (board member, recommendation taken).** Recommended: after the puzzle ends, never before (they give the answer away, as in `lichess-play`), and they are the filter on the `Puzzles` screen only as a choice the user makes.
8. **The database licence.** **Verified (task 1.1, 2026-12-30): CC0, see `docs/puzzles.md`.** It was checked on database.lichess.org before anything is taken. If it is not CC0-compatible with GPL-3.0 the bundled source is dropped and only (b) remains.
9. **A puzzle while Stockfish still owes a reply in the saved game?** Recommended: the reply is still played and saved (as with `Menu`); the puzzle is unaffected.
10. **Puzzles while a Lichess game is open?** **DECIDED (board member, recommendation taken).** Recommended: not available (`Puzzles` inactive). The bundled set uses no engine, but the puzzles from mistakes carry engine knowledge, and one rule is simpler than two.
