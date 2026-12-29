# Proposal

## Why

The app opens on a chess board without saying who the opponent is: the first start silently begins a game as White against Stockfish at `Normal`. The line above the board reads `Board is not connected. Touch play works.` on every turn of a touch game, which reports a problem the user does not have and never says that it is their move. Lichess comes next (`lichess-play`) and needs a place to start from that is not a game against Stockfish.

## What Changes

- **A menu is the first screen**, at every start. It holds, on one page: `Continue` with a description of the saved game, the choice between playing on the screen or on the Chessnut Air, and a new game against Stockfish (colour, strength, `Start`).
- **Screen or Chessnut Air** is chosen in the menu. The app cannot see a plugged-in board while the USB port is in `gadget`, so choosing `Chessnut Air` connects at once and the menu shows the result. Touch always keeps working.
- **New game choices**: `Random` joins White and Black, and the colour and strength of the last game are preselected.
- **A header with the opponent**: one line that always names opponent, strength and the user's colour, and one large line with the turn (`Your move`), the engine's thinking or the result. Messages about a missing board move to the notice line and appear only after the user asked for the board.
- **Marks on the board**: the squares of the last move, the king in check, and coordinates in the edge squares.
- **A game-over panel** with `Rematch` (same colour and strength), `Look at the board` and `Menu`.
- The button row starts with `Menu` instead of `New game`. The new-game dialog is removed.
- **The plan `lichess-play` is updated with this change**: its entry is a button in this menu, not in the game's button row, and leaving Lichess leads to the menu.

Works offline? **Yes, completely.** Nothing here uses the network.

Out of scope, deliberately:

- Anything of Lichess in the menu before Lichess works. This change only leaves the space for its button.
- Two people playing each other, other engines, several saved games, a game history.
- Remembering `Random` or the choice of the Chessnut Air. The first would need a new save format; the second would switch the USB port without being asked.
- Finding the board without the user asking, the board's battery level, a clock, a list of captured pieces.
- New piece artwork (change `better-chess-pieces`).

## Capabilities

### New Capabilities

- `start-menu`: the first screen: continuing the saved game, choosing screen or board, starting a new game, and the way back to the menu.

### Modified Capabilities

`openspec/specs/` is still empty: these capabilities come from `offline-mvp`, which must be archived before this change.

- `game-screen`: the header, the texts of the status and the notice line, the marks on the board, the game-over panel, the button row, and where a new game is chosen.
- `chessnut-air`: where the connection texts appear, a text for a board that is not found, and no board moves while the menu is open.
- `saved-game`: a start leads to the menu, and the saved game continues from there.

## Impact

- Backend: `controller.rs` (which screen is shown, status and notice), `texts.rs`, `game.rs` (the king in check). The state message gains `screen`, `opponent`, `strength`, `gameOver` and `check`; new commands `menu` and `continueGame`. The save format does not change.
- Frontend: new `MenuScreen.qml` and `GameOverPanel.qml`; `GameScreen.qml`, `BoardView.qml`, `Board.js`, `State.js`, `Texts.js` and `Main.qml` change; `NewGameDialog.qml` is removed.
- Planning: `openspec/changes/lichess-play/` (design, tasks and specs). `README.md` is updated.
- No new dependency. The package layout does not change.
