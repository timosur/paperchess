# Design

## Context

See `proposal.md`. What shapes the approach:

- `save.rs` writes one game to `save` (with `save.prev`, `save.tmp`, `save.damaged`), strict, never panics, ≤ 64 KiB. The archive reuses its rules and, where it can, its helpers (temp file, `fsync`, rename, `fsync` of the directory; `lichess-play` plans the same helper as `store.rs`).
- The backend owns the screen (`screen` in the state message) and every text; the frontend holds no chess rules. Looking at a position therefore means the backend sends the position of the viewed move in the existing `fen`, `lastMove`, `check` and `moves` fields, and the frontend draws it.
- `GameScreen.qml` already uses all of 1404×1872: header 46 + 86 + 44 px, board 1404, button row 150, move list 142. There is no room for a second row.
- The Chessnut Air is compared with the live position only (`chessnut-air`, `No move is read while the menu is open`).
- `lichess-play` (open) keeps its own state and never touches `save*`; a Lichess game must never wake the local engine.

## Goals / Non-Goals

**Goals:** no game is lost; a calm list; stepping through moves with few redraws; a stored format that analysis and puzzles can read.

**Non-Goals:** analysis, puzzles, PDF/PGN export, deleting by hand, Lichess archive writing.

## Decisions

### 1. Storage

`<data dir>/games/<id>.json`, one file per game, `id` = 16 lower-case hex characters. The directory is created on the first archive write. Files are written as `<id>.json.tmp`, `fsync`ed, renamed to `<id>.json`, and the directory is `fsync`ed. A `.tmp` found at start is deleted (ours, never loaded).

*Why JSON, not PGN:* the app already has serde and strict JSON loading with `deny_unknown_fields`, replaying UCI moves reuses the save's validation, and PGN would need a parser for untrusted input (comments, variations, NAGs) that nothing else needs. A PGN writer is about 40 lines and can be added later from this data.

*Why one file per game, not one archive file:* a damaged file loses one game, not all; writing is one small file; removal of the oldest is one `unlink`.

```json
{"version":1,"id":"9f2c41d07ab3e655","source":"stockfish","colour":"white","strength":11,
 "startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
 "moves":["e2e4","e7e5"],"result":"white","reason":"checkmate","endedAt":1767000000}
```

- `source`: `stockfish` (this change). `lichess` is for the later Lichess archive; it will add optional fields (opponent name, game id, ratings, time control) and raise `version` to 2. The loader accepts the versions it knows and treats others as damaged. Version-1 readers never see version 2: the reading app and the writing app are the same.
- `strength` is the number the save uses since `engine-elo` (`Strength::number`): an Elo from 1320 to 3190, or 20 for `Max`; required for `stockfish`. Old skill levels are never written to the archive. The row shows the strength's label (`1800`, `Max`) instead of the earlier names `Normal`/`Strong`.
- `result`: `white`, `black`, `draw` or `unfinished`. It is absolute, not relative to the user: "You won" is worked out from `colour`.
- `reason`: `checkmate`, `stalemate`, `repetition`, `fifty-move`, `insufficient`, `move-limit`, `resigned`, `left` (a game left behind by `New game`). For `unfinished` it is `left`. Later reasons (`timeout`, `agreed`) arrive with Lichess.
- `moves`: UCI strings, replayed from `startFen` on loading; the result must be consistent with the replayed position (a `checkmate` file whose last position is no mate is damaged; `resigned` and `left` are accepted on any position). A start position that is not the standard one is accepted if `startFen` is a legal position (`game-analysis` and `local-puzzles` may start from other positions).
- `endedAt`: Unix seconds, the time of the entry. Order of the list: `endedAt` descending, then `id`.
- Limits: a file ≤ 64 KiB (`MAX_SAVE_BYTES`), ≤ 1000 plies, `startFen` ≤ 100 bytes, unknown fields rejected. Only regular files named `<16 hex>.json` are looked at; at most 200 directory entries are examined, so a full or hostile directory cannot slow the start.

### 2. Loading and damaged files

At start (and after each write) the backend reads `games/` into a list of summaries (id, colour, strength, result, reason, move count, `endedAt`) and keeps the moves of at most the opened game in memory; 50 files of a few KB read in well under a second (tested; unverified on the tablet, manual check). A file that does not parse, is too big, has an unknown version, an illegal move or an inconsistent result is **skipped**: it is not listed, not counted against the limit, and **never deleted by the app**. It is renamed to `<id>.json.damaged` once (so it is not read again at every start; an existing `.damaged` is not overwritten, the file stays where it is). An unreadable file (permission, I/O) is skipped and left as it is. No text is shown to the user for a skipped file in the list; the menu button does not mention it. (A single notice for it would be noise on every start; the file is still there for a person.) Nothing here panics: all of it is `Result`, tested with truncated, garbage, oversized, wrong-version and illegal-move files.

### 3. When a game enters the archive

| Event | Archived as |
|---|---|
| Checkmate, stalemate, a draw rule, insufficient material (by either side's move) | the result and reason |
| `Resign` confirmed | `black`/`white` (the engine's colour), `resigned` |
| `New game` (menu `Start` confirmed) over a game in progress with ≥ 1 move | `unfinished`, `left` |
| `New game` over a finished game | nothing: it was archived when it ended |
| `Rematch` | nothing: the game had ended |
| Take back after a game ended | nothing now: the entry stays; the game is in `save` again |

*Identity.* The saved game gets an optional `gameId` (same 16 hex characters; created at `New game`/`Rematch`/first start; a v1 save without one gets one when it is next saved). The archive file name is the `gameId`, so archiving the same game again **replaces its file**: a game that was taken back after the end and ended again differently has one entry, and a crash between "archive written" and "save replaced by the new game" is repeated without a duplicate. The entry stays as it was while the taken-back game goes on (it says `Checkmate` while the game is in progress again): nothing is deleted, and the next end or `New game` rewrites it. The entry is also written first, the save second: the other order could lose the old game.

*Order at `New game`:* (1) write the archive entry of the old game; (2) only then replace the save with the new game. If (1) fails (full disk, read-only), the app shows the dialog `Start without keeping the old game?` with `New game` and `Cancel`; only on `New game` does the old game go. At the end of a game, a failing archive write does not stop the game: the notice line shows `The game could not be added to Recent games.` (an existing notice of the same kind as `The game could not be saved. Play continues.`, counted in the same two-message limit, after the save notice), and `New game` later tries again.

*Pruning.* After a successful write, if more than 50 valid games are listed, the oldest (by `endedAt`, then `id`) are deleted until 50 remain. The game just written is never deleted, even with a wrong clock. A failing delete is ignored (the next write tries again).

### 4. The list (`Recent games`)

- **Where:** `MenuScreen.qml` gets a button `Recent games` under `Continue`/`Look at the last game` and above `Play on` (the exact place is inside the menu's existing layout; the menu must still fit without scrolling, so the button replaces no existing one and the New game section keeps its place; the gap between the `Continue` block and `Play on` takes it). It shows `Recent games` and, in smaller text, `12 games`/`1 game`/`No games yet`. It is always tappable; with no games the list shows `No games yet.` and `Back`.
- **Screen:** `screen: "recent"`. Header: `Recent games` (status size), a line `Page 2 of 5`. Eight rows of 150 px (full width, ≥ 120 px wide, ≥ 100 px tall), then a row of three buttons of 150 px: `Menu` (back to the menu), `Newer`, `Older`. 176 + 8×150 + 150 = 1526 px; the rest is free space, so nothing scrolls and nothing overlaps. `Newer`/`Older` are drawn inactive (outline only, not hidden) at the ends. Paging replaces the rows: the row area is marked for redraw, the header line and the two arrows when they change; no full-screen refresh is requested. No scrolling, because dragging a list on e-ink ghosts.
- **Row:** two lines.
  - Line 1 (large): the result for the user: `You won — checkmate`, `You lost — checkmate`, `Draw — stalemate`, `Draw — threefold repetition`, `Draw — 50-move rule`, `Draw — insufficient material`, `You resigned`, `Not finished`.
  - Line 2 (small): `Stockfish · Normal · You played White · 31 moves · 30 Dec`. `31 moves` is the full-move count (`ceil(plies/2)`, `1 move`); the year is added when it is not the current year: `30 Dec 2025`; a date before 2024-01-01 (clock never set) is left out.
- **Open:** tapping a row sends `openGame {id}`; the backend loads the file again (strictly), and shows the viewer. A file that has become unreadable since the start leaves the list as it is and shows the notice `This game could not be read.` and drops it from the list.
- **Empty and error states:** no games: `No games yet.`; directory unreadable: `Recent games could not be read.` and an empty list; the menu button then shows no count.
- **Backend state:** `recent: {count, page, pages, rows:[{id, title, detail}]}`; the texts are made by the backend, the frontend draws them. The list is read at start and updated in memory after each archive write (no directory scan per redraw).

### 5. The viewer (archived game)

`screen: "review"`, drawn by `GameScreen.qml` in a mode (`view.kind = "archive"`): header line 1 `Stockfish · Normal · You played White`, status line `Move 12 of 31` (the ply number; `Start position` at 0; at the end the status line reads the result text exactly as the game screen: `Checkmate — you win.`), notice line empty. The board shows the position after the chosen ply with the last-move and check marks of that position; board squares do not react. The move list shows all moves and **highlights the current one** (an outline and bold, not colour only), and scrolls so it stays visible; it does not move when a step does not need it. The button row is: `Recent games`, `Start`, `Back`, `Forward`, `End`, `Flip board`, each 234 px wide and 150 px tall. `Start`/`Back` are inactive at ply 0, `Forward`/`End` at the last ply (drawn inactive, not hidden, so nothing moves). It opens at the **last** ply (the result is what the user came for) and the user steps back from there. `Recent games` returns to the list on the same page.

*Stepping and e-ink.* `Back`/`Forward` change one ply: the dirty set is the squares whose piece or mark changed (two, or four for castling, up to three for en passant and the marks of the ply before), the two move-list rows (old and new highlight), and the status line. `Start`/`End` jump: the dirty set is the squares that differ between the two positions, computed by the existing `Board.dirtySet`. No full-screen refresh is requested by any step; there is no animation. A step is one command and one state message.

*Backend state:* the backend holds `Review {game, ply}` and sends `fen`, `lastMove`, `check`, `moves` (all of them), `view: {kind, ply, plies}`; `gameOver` and `status` as above. Commands: `look {to: "start"|"back"|"forward"|"end"}` (steps outside the range do nothing and send the same state), `openGame {id}`, `recent`, `recentPage {page}`, `flip`. Every other game command (`move`, `takeBack`, `resign`, `newGame`, `connectBoard`...) is ignored in `review`, except `menu`. A hostile `ply` or `id` is rejected without a state change.

*Not in the viewer:* take back, resign, continue, engine, board connection (a connected board stays connected and is ignored; lights are off).

### 6. Looking back in the running game

- **Entering and leaving.** The game screen's button row (`Menu`, `Take back`, `Resign`, `Flip board`, `Connect board`/`Disconnect board`, `Restart engine`) gains `Moves` in the second place. With all seven buttons each is 200 px wide, 150 px tall. `Moves` sends `look {to: "back"}`; the button row then turns into six buttons of 234 px: `Close`, `Start`, `Back`, `Forward`, `End`, `Flip board`. `Close` (and `End` at the last ply, which also leaves) returns to the live position and the normal row. `Menu`, `Take back` and `Resign` are not in the stepping row, so none of them can be reached by accident while looking. `Moves` at the first move of the game (no ply to go back to) is inactive.
- **State.** The backend holds `look: Option<usize>` (the ply shown) next to the unchanged game. `look` is memory only: restarting the app, `Menu` (not reachable) or a new game clear it, and a save never includes it.
- **What the user sees.** The board shows the viewed position and marks (the same rules as `The last move and a check are marked`); the move list highlights the viewed move; the status line is `Looking at move 12 of 31`. The notice line says what waits in the live game, first match: `Stockfish's move is waiting on the board. Tap End.` (a board is connected and lights are on), or `Your move is waiting. Tap End.` (the user's turn in a game in progress), else empty. It uses the notice line, not the status line, which carries the position. The header's first line is unchanged.
- **Taps and the board: blocked (recommended).** While looking, taps on board squares and the promotion picker do nothing; no board report is read as a move (`chessnut-air`). *Why not jump to live:* a stray finger would redraw the whole board and lose the position the user was studying; the way back is one labelled button. `Take back`, `Resign`, `Menu` do not exist in the stepping row.
- **The game goes on.** A pending Stockfish reply is played and saved while the user looks; the viewed ply stays (the view does not follow), the total grows (`of 32`), the notice changes to `Your move is waiting. Tap End.`. If the game ends while looking, no game-over panel appears (as with the menu), and the entry is archived (decision 3); `End`/`Close` return to the live position, where the status line shows the result. If the engine crashes meanwhile, the status stays the viewed position and the notice stays empty; `Restart engine` is seen after `Close`.
- **The engine.** Looking neither starts, stops, nor asks the engine; `settle()` is unchanged and runs as it does with the menu open. In a Lichess game (when `lichess-play` is merged) the same stepping row works on the Lichess game's moves, the clocks and the live state keep running and are shown in the notice as they are; **the local engine never runs there, and the viewer never asks for it**. Viewing archived games while a Lichess game is open is not offered: `Recent games` is a menu button, and a running Lichess game opens before the menu (`lichess-play`); leaving it is the lock-out rule of that change.
- **The Chessnut Air.** The board is compared with the **live** position only; while the user looks, no move is read and the lights are left as they are (a pending Stockfish move stays lit). On `Close`/`End` the same rule as after the menu applies: the board has to match the game once before a move is read from it. Setting up pieces on the board while looking does not play anything.
- **Refresh.** Entering `Moves` redraws the button row, the status line, notice, and the move-list highlight, but not the board until a step shows a different position. Same dirty-set rules as in decision 5; `Close` redraws the squares that differ from the viewed position.

### 7. State and texts

New fields, all cleaned in `State.js` with a fallback: `recentCount` (integer ≥ 0, else 0), `recent` (object or `null`), `view` (`{kind: "live"|"archive", ply, plies}` or `null`; a value out of range is clamped or ignored, so the screen shows the live game). `screen` gets `"recent"` and `"review"`; an unknown value still shows the menu. All texts live in `texts.rs` and `Texts.js`.

### 8. Layout at 1404×1872 and touch targets

- Menu: one more button, at least 120×100 px, no scrolling (decision 4).
- List: eight rows of 150 px; nav row 150 px with three buttons ≥ 400 px wide.
- Game screen and viewer: rows as above; the step buttons at least 200 px wide and 150 px tall. The board stays 1404×1404.
- Empty, waiting and error states: `No games yet.`, `Recent games could not be read.`, `This game could not be read.`, `The game could not be added to Recent games.`, `Start without keeping the old game?`.

### 9. What `game-analysis` and `local-puzzles` can rely on

A listed file has a replayable full move list from a legal start position, the user's colour, the strength, a result and a reason, `endedAt`, and `source`. Both later changes read files through the same loader, so they get validated games; they may add files of their own next to the games, not inside them.

## Risks / Trade-offs

- **Two changes touch the menu and `saved-game`.** `lichess-play` and this one both add menu buttons and edit `saved-game`. Merge one first; the second rebases its delta (`proposal.md`, Impact).
- **Clock.** A tablet without Wi-Fi might have a wrong date; the order and the pruning then follow `endedAt`. The new game is never pruned. Task 1.1 (manual, **unverified**: no tablet here) asks whether the reMarkable 2 keeps its clock without Wi-Fi. The code assumes it may not: `endedAt` is the system clock as it is, a date before 2024-01-01 is left out of a row, and order and pruning never need the date to be right. See `docs/clock.md`.
- **Archive and save can disagree after a crash** (archive written, save not yet replaced): the same `gameId` makes the retry idempotent; the old game shows once.
- **Stale entry after take back** (decision 3): harmless, replaced at the next end.
- **A user who never presses `New game`** sees the finished game in the list only once it ended; an unfinished running game is not in the list (it is `Continue`).
- **Disk use** is bounded: 50 files × 64 KiB.

## Notes from the implementation

- **`recentUnreadable`.** The state carries a top-level `recentUnreadable` (boolean) next to `recentCount`, so the menu button can show no count when `games/` cannot be read; `recent.unreadable` says the same on the list screen.
- **Menu positions.** To fit the `Recent games` button (y 410, 110 px high) everything under `Continue` moved down by 130 px (`Play on` at y 570, `Start` at y 1300). Nothing moves between a game in progress and none.
- **Button widths.** The normal game row has up to seven buttons (`Menu`, `Moves`, `Take back`, `Resign`, `Flip board`, `Connect board`, `Restart engine`), 1404/7 ≈ 200 px each; the stepping row has six of 234 px.
- **Backend API for the list and the viewer.** `look {to}` takes `start`, `back`, `forward`, `end`, `close` (running game) or a ply number; `recentPage {page}` is 1-based. While looking the state reports `gameOver: false` and an empty `legalMoves`.
- **Game-over panel on `End`.** When the game ended while the user was looking, the panel opens when they tap `End` or `Close`, because `gameOver` turns true then (accepted by the board member). It does not open while looking.
- **Reading all games.** `archive::games(dir)` yields every valid game newest first, `archive::load(dir, id)` one; both read the files only (task 8.1).
