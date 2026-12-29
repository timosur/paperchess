# Tasks

Names in backticks after a capability are spec scenarios. Every section leaves `make check` passing.

## 1. Header: opponent, turn, notice

- [x] 1.1 `texts.rs` and `controller.rs`: `Your move`, the opponent line, `Board not found. Check the cable. Touch play works.`; the status order and the notice rule of design decision 3 with `board_notice`; state fields `opponent`, `strength`, `gameOver`. Tests: `game-screen: Opponent line` (five levels, both colours), `The user's turn by touch`, `A board that has not matched the game yet`, `Board never asked for`, `Board disconnected` (gone after a touch move, still there after an engine reply, also after a failing light write), `Board connecting`, `Damaged save texts`, `Three messages at once`; `chessnut-air: User connects the board`, `Board not found`, `Board unplugged`, `The USB port cannot be switched`. Existing tests that expect the old lines are changed to the new ones. The scenarios whose text did not change keep their tests, which still pass: `game-screen: Engine crashed`, `Waiting for the user's board move`, `Board differs`; `chessnut-air: Start after a crash`, `Backend killed`, `App closed from the AppLoad UI`.
- [x] 1.2 `State.js` cleans the three fields; `GameScreen.qml` gets the header and positions of design decision 7; `Board.snapshot` and `dirtySet` know the header lines; `Helpers.js` gets defaults. Tests: `game-screen: Full layout on the tablet resolution`, `The longest texts fit`, `Waiting for the engine`, the dirty set for each header line, wrong types for each field.
- [x] 1.3 `README.md`: the header and what its lines say. Verify against the screen texts in `texts.rs`.

## 2. Marks and coordinates

- [x] 2.1 State field `check` from the position, cleaned in `State.js`. Tests: check on either side, checkmate, no check, `game-screen: Hostile marks`.
- [x] 2.2 `BoardView.qml`: last-move frame, check ring, coordinates (design decision 8). Tests: `game-screen: Stockfish's move`, `Check`, `Take back to the start`, `Flipped board`; a selected square of the last move shows the selection frame.
- [x] 2.3 The dirty set includes the marks. Tests: `game-screen: Refresh after a quiet move`, `Refresh after castling`, `Refresh after a check`; the first move of a game marks only its two squares.
- [x] 2.4 `README.md`: marks and coordinates. Verify against what `BoardView.qml` draws.

## 3. The menu

- [x] 3.1 `controller.rs`: `Screen`, the commands `menu` and `continueGame`, `newGame` opens the game screen, field `screen`. Tests: `start-menu: Start with a game in progress`, `First start`, `To the menu and back` (orientation included), `Stockfish replies while the menu is open` (save file included), `The app is closed in the menu`, `The engine stops while the menu is open`, `Start a game`; an invalid `newGame` changes nothing; `saved-game: App closed mid-game`, `Tablet slept mid-game`, `App crashed mid-game`, `Resigned game stays over after restart`.
- [x] 3.2 The board while the menu is open (design decision 5). Tests with recorded reports: `chessnut-air: Setting up the pieces in the menu`, `Continue with a different board`, `Start with the pieces set up`, `Stockfish replied while the menu was open`; `start-menu: Start does not touch the USB port`, `Back to the screen`, `The board is not found`.
- [x] 3.3 `MenuScreen.qml` with the layout of design decision 6, `Main.qml` shows it or the game screen, `State.js` cleans `screen`. Tests: `start-menu: Before the first state`, `Unknown screen`, `Continue`, `A finished game`, `Damaged save`, `The board connects`, `The USB port cannot be switched`, `Random colour` (both colours within 64 starts), `Start while a game is in progress`, `Preselected choices`, `A state arrives while choosing`, `Layout`.
- [x] 3.4 `GameScreen.qml`: `Menu` replaces `New game`; `NewGameDialog.qml`, its texts and its confirmation there are removed, and its tests move to the menu. Tests: `game-screen: New game choices`, `New game confirmation`, `Resign confirmation`, `Buttons are large enough`. `grep -rn NewGameDialog frontend scripts` finds nothing.
- [x] 3.5 `README.md`: the menu, how to choose the board, the changed buttons. Verify that no text of the removed dialog is left in it.

## 4. The game-over panel

- [x] 4.1 `GameOverPanel.qml` (design decision 9). Tests: `game-screen: Rematch`, `Look at the board`, `Taking back a finished game`, `The game ends while the menu is open`, `The last move could not be saved`, `Game over texts` on the status line and the panel; the final position opened from the menu shows no panel; the buttons are at least 120×100 px.
- [x] 4.2 `README.md`: the panel. Verify that the button labels match `Texts.js`.

## 5. Integration

- [x] 5.1 Extend `backend/tests/controller_flow.rs`: start → menu → new game as Black → a few moves → menu → restart → continue → resign → rematch, with the fake engine, and with `/usr/games/stockfish` where present (a skip is reported).
- [x] 5.2 `make check` and `make test-gates` pass, and `openspec validate start-menu --strict` reports it valid.

## 6. Manual checks

- [ ] 6.1 Manual: on the tablet, the menu and the game screen are readable at arm's length, no text is cut off with the tablet's font, and every button can be hit.
- [ ] 6.2 Manual: after twenty moves the last-move frames and the check ring leave no disturbing ghosts, changing between menu and game refreshes cleanly, and a tap on a menu option refreshes only the buttons that change.
- [ ] 6.3 Manual: with a Chessnut Air, choose it in the menu with and without the cable plugged in; continue a game and start a new one; set up the pieces while the menu is open and check that the saved game did not change.
- [ ] 6.4 Manual: let the tablet sleep mid-game and again with the menu open; after waking, the game is unchanged and playable, and the USB port is in `gadget` unless the board was connected.
