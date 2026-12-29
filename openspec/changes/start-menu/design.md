# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- The backend owns every text of the status line and sends one flat, always complete state message after each command; the frontend holds no chess rules (`offline-mvp`, design decision 9). `State.js` cleans the message.
- `Controller::status_str()` ends in `BOARD_DISCONNECTED` when nothing else applies. That is the odd text of every touch game. `lastMove` is already sent and never drawn.
- The app cannot see the board while the port is in `gadget`, and `AGENTS.md` allows `host` only when the user asks. The board has 10 s to answer (`DEFAULT_BOARD_WAIT`).
- The board sends its position about 10 times a second (`docs/chessnut-air.md`), so positions can be dropped without losing the current one.
- `lichess-play` (planned, not started) adds its own `screen` field with the backend as its owner. This change introduces that field, and that plan extends it.

## Goals / Non-Goals

**Goals:**

- One menu page that also has room for Lichess.
- One rule for what stands in the status line (what the user should do or know now) and what in the notice line (what does not stop play).

**Non-Goals:**

- A navigation framework. Two screens are two items with `visible`.
- A change of the save format or of move recognition.

## Decisions

### 1. The backend names the screen

`Controller` gets `screen: Screen { Menu, Offline }`, starting with `Menu`, sent as `"menu"` or `"offline"`. Commands: `menu` → `Menu`; `continueGame` → `Offline`; a valid `newGame` → `Offline`. An invalid `newGame` changes nothing, the screen included. `Main.qml` shows `MenuScreen` or `GameScreen`; `State.js` turns an unknown value into `"menu"`, and `state === null` shows the menu with inactive buttons.

*Why not in the frontend alone:* the backend must know that the menu is open to ignore board moves (decision 5), and `lichess-play` needs the backend to land on the right screen after a restart.

The start order stays: the saved game is restored and `settle()` asks for a pending reply, behind the menu.

### 2. State message

New fields, all cleaned in `State.js`:

| Field | Value | Fallback |
|---|---|---|
| `screen` | `"menu"`, `"offline"` | `"menu"` |
| `opponent` | `Stockfish · Normal · You play White` | `""` |
| `strength` | 2, 6, 11, 16 or 20 | 11 |
| `gameOver` | the game has a result | `false` |
| `check` | square of the king in check, or `null` | `null` |

The menu's first button follows from them: `gameInProgress` → `Continue`, `gameOver` → `Look at the last game`, else no button. The move number is `floor(moves.length / 2) + 1`. For a finished game the second line is `status`, which is then always the result. `check` comes from the position (`shakmaty`); the frontend does not work it out.

### 3. Status and notice

`status_str()`, first match wins: result · `Stockfish stopped.` · promoted to a queen · mismatch · `Make Stockfish's move on the board` · `Stockfish is thinking…` · `Your move — on the board or on the screen.` (synced board) · `Your move`. The connection and the damaged save leave this list.

`notice` joins at most two, in this order: failed save · damaged save · USB port (`gadget_pending` or `host_failed`, once) · connection. Two is what fits one line. A failed and a damaged save never occur together: the game change that can fail to save also clears the damaged-save text.

The connection text is `Connecting to the board…` while connecting, otherwise `board_notice: Option<&'static str>`:

- set when the phase has become `Disconnected` since the last look without the user asking: `Board not found. Check the cable. Touch play works.` from `Connecting`, `Board is not connected. Touch play works.` from `Connected`. The phase seen last is stored in the controller, because a failing light write disconnects outside `poll_board`;
- cleared by a user move on the screen, `newGame`, `connectBoard` and `disconnectBoard`. An engine reply does not clear it: it could come within a second and nobody would have read the text.

### 4. Random colour in the frontend

`Start` with `Random` sends `newGame` with `white` or `black`, drawn with `Math.random()`. The backend and the save know only real colours. *Alternative:* a `random` colour in the backend needs a source of randomness there and gains nothing. As a consequence the colour actually played is preselected next time, not `Random`.

Preselection: `MenuScreen` copies `userColour` and `strength` when the menu opens (first state, or `screen` changing to `menu`), not on every state.

### 5. The board while the menu is open

In `Menu`, `poll_board` keeps the connection going and creates the recognizer, but drops the positions. Someone setting up the pieces for a new game would otherwise pass through positions that are legal moves of the saved game.

On `continueGame` the recognizer is re-anchored to the game's position, unless it waits for the engine's move (then its state is still right, and the lights are still on). After a re-anchor the recognizer reads no move before the board has matched once, so a changed board is a mismatch and never a move. `newGame` re-anchors already.

### 6. The menu at 1404×1872

Margins 72 px, content 1260 px wide. Headings 40 px, title 64 px, button labels 34 px.

| y | Part |
|---|---|
| 60–160 | `Paperchess` |
| 190–390 | `Continue` or `Look at the last game`, 1260×200, two lines; empty when there is no game |
| 440–490 | heading `Play on` |
| 500–640 | `Screen`, `Chessnut Air`: 620×140, gap 20 |
| 650–700 | notice line (28 px) |
| 760–810 | heading `New game against Stockfish` |
| 820–960 | `White`, `Black`, `Random`: 406×140, gap 21 |
| 990–1130 | the five strengths: 236×140, gap 20 |
| 1170–1330 | `Start`, 1260×160 |
| 1400–1872 | free; `lichess-play` puts `Play on Lichess` at y 1450 |

Nothing moves when a part is missing. States: **empty** (first start): no first button, White and `Normal` chosen. **Waiting**: `Chessnut Air` chosen, second line `Connecting…`. **Error**: notice line. `Chessnut Air` is chosen while `board` is `connecting` or `connected`; there is no second record of the choice. While connecting, `Screen` cancels.

`Start` with a game in progress opens the existing `ConfirmDialog`. Refresh: a tap redraws the two buttons that swap; a change of screen redraws everything once.

*Alternative:* a home page and a page for the new game. One page needs fewer taps and one full refresh less, and it fits.

### 7. The game screen at 1404×1872

| y | Part | before |
|---|---|---|
| 0–46 | opponent line, 28 px | – |
| 46–132 | status: 48 px, shrinks to 34 px on two lines for long texts (`fontSizeMode: Text.Fit`) | 0–86 |
| 132–176 | notice, 28 px, shrinks to 22 px | 86–130 |
| 176–1580 | board, 1404×1404 as before | 130–1534 |
| 1580–1730 | buttons: `Menu`, `Take back`, `Resign`, `Flip board`, `Connect board` (and `Restart engine`) | 1534–1684 |
| 1730–1872 | move list, 142 px: three rows, twelve full moves | 188 px, four rows |

The header takes its 46 px from the move list, not from the board: the squares stay 175 px, and the list scrolls.

### 8. Marks

Drawn in `BoardView`, black, under the piece:

- **last move**: a 5 px frame inside both squares;
- **check**: an 8 px ring around the king, almost as wide as the square;
- **selected**: the existing 10 px frame, which wins over the last-move frame; **targets**: unchanged;
- **coordinates**: 24 px, the letter bottom right in the bottom row, the number top left in the left column.

`Board.snapshot` and `Board.dirtySet` gain the marks and the header lines: a square is dirty when its piece or its mark changed. A quiet move therefore refreshes four squares instead of two. Whether the frames ghost is a manual check.

### 9. The game-over panel

`GameOverPanel.qml`, 1000×620, centred on the board: the result at 48 px and three buttons of 300×140. It opens when `gameOver` goes from `false` to `true` while `screen` is `offline`, and closes on a button or when `gameOver` is `false` again. So it does not open after a restart, or when a game that ended behind the menu is opened: in both cases the user has just read the result in the menu. `Rematch` sends `newGame` with `userColour` and `strength`. The panel lies on the board only, so the header with the notice stays visible.

### 10. Effect on `lichess-play`

Updated in the same planning step:

- `Menu` and `Offline` together are what that plan calls offline mode: the engine may run and the save may be written in both.
- The button `Play on Lichess` in the menu replaces `Lichess` in the button row. `lichessBack` leads to the menu, and its button reads `Back to menu`.
- A Lichess game that is still running opens at once at the start, before the menu: its clock is running. This is the one exception to "the app opens on the menu", and that plan's specs state it.
- The Lichess screens keep their own layout with a 130 px status area. They have no opponent line: the bars name the players.

## Risks / Trade-offs

- [One more tap to continue a game] → chosen by the user; `Continue` is the largest button at the top.
- [Two outlined squares per move may ghost on e-ink] → manual check; the frame's width is one constant.
- [`Text.Fit` with wrapping may pick an unexpected size with the tablet's font] → tests measure the longest texts in the sandbox; the tablet is a manual check.
- [`offline-mvp` is not archived, and this change modifies its requirements] → archive `offline-mvp` first, then this, then `lichess-play`. `openspec validate` reports it until then.
- [`better-chess-pieces` may also touch the board's drawing] → this change does not touch `Piece.qml`.
