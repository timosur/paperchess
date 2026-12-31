# Proposal

## Why

Today the app keeps one game. Starting a new one throws the old one away (`Start a new game? The current game will be lost.`), and a finished game is only there until the next one starts. The user cannot look back at how a game went, and nothing is kept for the later steps of the idea: analysing a game with Stockfish (`game-analysis`) and puzzles taken from the user's own games (`local-puzzles`). This change keeps every game that was played, shows the recent ones in a list, and lets the user step through the moves of any game — an archived one, or the running one, as "look only".

## What Changes

- **Archive** (new capability `game-archive`): every game that ends (checkmate, draw, resignation) is written to its own JSON file in `games/` of the data directory, atomically (temp file, `fsync`, rename, `fsync` of the directory). A game left behind by `New game` with at least one move played is kept too, as `Not finished`. The newest 50 games are kept; older ones are removed. Loading is strict: a damaged, oversized or unknown file is skipped and never panics.
- **Recent games** (`start-menu`): a `Recent games` button on the start menu opens a list, 8 rows per page, newest first. A row shows the result, the opponent, the strength, the colour, the move count and the date. Tapping a row opens the game in the viewer.
- **Viewer** (`game-archive`, `game-screen`): the board shows the position after the chosen move; `Start`, `Back`, `Forward` and `End` step through the game and the current move is highlighted in the move list. Nothing in an archived game can be changed.
- **Look back in the running game** (`chess-game`, `game-screen`, `engine`, `chessnut-air`): a `Moves` button on the game screen turns the button row into the same four step buttons plus `Close`. While looking, the game is unchanged, taps on the board do nothing, no move is read from the Chessnut Air, and the engine is neither started nor stopped for it. It also works while a Lichess game runs (see `lichess-play`): only the position shown changes, the local engine never runs there.
- **Identity of a game** (`saved-game`): a saved game gets an id, so the same game is never archived twice and a crash between archiving and replacing the save repeats harmlessly.
- **Stored format is made for later changes**: full move list in UCI, start position, colour, strength, result, reason, end time and a `source` (`stockfish` now, `lichess` later), enough for `game-analysis` and `local-puzzles`.

Out of scope, deliberately:

- Stockfish analysis of a game, puzzles, export as PDF into the reMarkable library (a separate investigation), annotations.
- Export as PGN (see "Open questions"), import of games, deleting a single game by hand, searching or filtering the list.
- Archiving Lichess games: the format has room for them, but `lichess-play` writes them (its own task, once both are merged).
- Playing on from a position of an archived game, take back to a looked-at position.
- Syncing or uploading games anywhere. No network, no telemetry.

Works offline? **Yes, fully.** The archive is local files; nothing is sent anywhere.

## Capabilities

### New Capabilities

- `game-archive`: the stored games, when a game enters the archive, the limit, strict loading, the list, the viewer for archived games.

### Modified Capabilities

- `saved-game`: the game's id; the data directory also holds `games/`.
- `start-menu`: the `Recent games` button; the confirmation of `Start` says where the old game goes.
- `game-screen`: the `Moves` button, the step buttons, the looking-back states, the new-game confirmation text.
- `chess-game`: looking at earlier positions of the running game.
- `engine`: looking never starts or stops the engine.
- `chessnut-air`: no move is read from the board while the user looks back.

## Impact

- New backend module `backend/src/archive/` (store, entry, list, summaries), `texts.rs` gains the new texts; `save.rs` gains an optional `gameId`; the controller gains the screens `recent` and `review` and the `look` state; the state message gains `recent`, `view` and `recentCount`.
- New QML: a `RecentScreen.qml`; `GameScreen.qml` gets the step row and the viewer mode; `MenuScreen.qml` gets one button.
- No new dependency (ids from `/dev/urandom` with a fallback, dates by hand: see `design.md`).
- Interaction with `lichess-play` (open change, not merged): it adds a `Play on Lichess` button and its own saved state; this change touches the same menu and `saved-game` files, so the second change to be merged re-checks the other's deltas. `lichess-play` gains an archive entry on the end of a game in a follow-up, not here.

## Open questions

Each has a recommendation; none blocks the work.

1. **A blocked tap or a jump?** A tap on a board square while looking back: *blocked* (recommended; the status line says `Looking at move 12 of 31`, the notice says what waits) or *jump to the live position*. A tap that moves the view by itself is surprising on e-ink, where an accidental jump costs a visible redraw of the whole board. **DECIDED (board member, 2026-12-30): blocked tap.**
2. **Unfinished games in the list?** Recommended: yes, as `Not finished`, when at least one move was played. Without it, `New game` would still lose games, against the rule that a saved game is never lost. **DECIDED (board member, 2026-12-30): yes, as `Not finished`.**
3. **When the old game cannot be archived at `New game`?** Recommended: ask `Start without keeping the old game?` instead of starting silently or refusing for good. **DECIDED (board member, 2026-12-30): ask `Start without keeping the old game?`.**
4. **Limit of 50 games?** Recommended; 50 files of at most 64 KiB is 3.2 MB at the worst, a full game of 100 plies is about 1 KB. Easy to raise. **DECIDED (board member, 2026-12-30): 50 games.**
5. **Dates in UTC?** Recommended, because a time zone database on the tablet is not assumed (unverified). Near midnight the day can be off by one. **DECIDED (board member, 2026-12-30): UTC.**
6. **Export as PGN?** Recommended: not in this change; the JSON is enough for `game-analysis`, and the PDF investigation decides what leaves the tablet. A `Save as PGN` button can follow without changing the stored format. **DECIDED (board member, 2026-12-30): later, not in this change.**
7. **Delete one game by hand?** Recommended: later, when the list shows it is needed; the limit removes the oldest. **DECIDED (board member, 2026-12-30): later, not in this change.**
8. **Does the tablet keep its clock without Wi-Fi?** Unverified; the order and dates of the list depend on it (task 1.1 checks it first). Still open: needs the tablet; manual and unverified (`docs/clock.md`).
