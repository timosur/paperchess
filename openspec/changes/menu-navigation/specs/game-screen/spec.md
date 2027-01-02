## ADDED Requirements

### Requirement: The game screen is laid out under the header

The game screen SHALL be laid out at 1404×1872 in six regions under the header, whose status and notice lines are in the header. The button row SHALL hold no `Menu` button, and its buttons SHALL share x 24–1380 equally with a gap of 12 px. `Back` SHALL leave the look at earlier moves and show the running game; there SHALL be no `Close` button.

#### Scenario: The regions

- **WHEN** the game is rendered at 1404×1872
- **THEN** the header is y 0–148 (status line y 6–92 and notice line y 96–140 in x 248–1380), the top bar y 148–244, the board y 244–1524, the bottom bar y 1524–1620, the strip (the move list) y 1620–1720 and the button row y 1720–1872, they add up to 1872, the board is 1280 px with squares of 160 px, and nothing overlaps

#### Scenario: Three to five buttons

- **WHEN** the game is shown with `Take back`, `Resign` and `Flip board`, then also with `Connect board`, then also with `Restart engine`
- **THEN** the buttons are 444, 330 and 261 px wide, all 152 px tall, and no label is cut off

#### Scenario: The longest status texts

- **WHEN** the status line shows the mismatch text with eight squares, with two notices, and a 40-character name is in a bar
- **THEN** the status line shrinks to at most 34 px and is then elided, and nothing overlaps the header's Back button

#### Scenario: Back in the game

- **WHEN** the user taps `Back` in the game
- **THEN** Play is shown and the game is unchanged

#### Scenario: Back while looking at earlier moves

- **WHEN** the user taps `Moves`, steps back twice and taps `Back`
- **THEN** the running game is shown at the latest position with its buttons, and the game screen, not Play, is shown

## MODIFIED Requirements

### Requirement: A finished game offers what comes next

When a game ends while the game screen is shown, a panel SHALL show the result with `Rematch`, `Look at the board` and, where there is something to export, `Export`. The panel SHALL cover the board only, not the Back button, and Back SHALL lead to Play. `Rematch` SHALL start a game with the same colour and strength without a question. `Look at the board` SHALL close the panel for this game.

#### Scenario: Rematch

- **WHEN** the user lost as White at `1500` and taps `Rematch`
- **THEN** a new game as White at `1500` begins and the panel is gone

#### Scenario: Look at the board

- **WHEN** the user taps `Look at the board`
- **THEN** the final position and the move list are visible, and the panel does not come back with later states of this game

#### Scenario: Back from the panel

- **WHEN** the game ended by checkmate and the user taps `Back`
- **THEN** Play is shown with `Look at the last game` and `Checkmate — Stockfish wins.`, and the game is unchanged

#### Scenario: Taking back a finished game

- **WHEN** the user closes the panel after a checkmate, takes back, and the game ends again
- **THEN** the panel is shown again

#### Scenario: The game ends while the menu is open

- **WHEN** Stockfish gives checkmate while Play is open
- **THEN** no panel is shown, and Play shows `Look at the last game` with `Checkmate — Stockfish wins.`

#### Scenario: The last move could not be saved

- **WHEN** the game ends and saving it fails
- **THEN** the panel shows the result, and the notice line `The game could not be saved. Play continues.` stays visible
### Requirement: The empty and fresh states are explicit

Before the first move the app SHALL show the starting position with an empty move list, and
a new game SHALL be started only from the menu or with `Rematch`. The game screen SHALL have
no choices for colour and strength.

#### Scenario: New game choices

- **WHEN** the game screen is shown
- **THEN** its button row is `Back`, `Moves`, `Take back`, `Resign`, `Flip board` and `Connect board` (or
  `Disconnect board`), without `New game`, and tapping `Back` shows the menu with the choices

### Requirement: The running game can be looked through move by move

The game screen SHALL have a `Moves` button, inactive until a move was played. It SHALL turn the button row into `Back`, `Start`, `Previous`, `Next`, `End` and `Flip board` and show the position after the chosen move, one step back at first with its marks, the move highlighted, and the status line `Looking at move 12 of 31`. `Back` returns to the live position. `Take back`, `Resign` and `Back` are not reachable while looking, and taps on the board do nothing.

#### Scenario: Look one move back

- **WHEN** 31 plies are played and the user taps `Moves`
- **THEN** the board shows the position after ply 30, the move list highlights that move, the status line reads `Looking at move 30 of 31`, and the button row shows `Back`, `Start`, `Previous`, `Next`, `End` and `Flip board`

#### Scenario: Step and return

- **WHEN** the user taps `Start`, then `End`
- **THEN** the board shows the start position with `Looking at move 0 of 31`, then the live position and the normal button row

#### Scenario: Close

- **WHEN** the user taps `Back` after stepping back five moves
- **THEN** the live position, the normal button row and the live status line are shown, and the game, the saved game and the archive are unchanged

#### Scenario: Taps do nothing

- **WHEN** the user taps a piece or a square while looking back
- **THEN** nothing is selected, no move is played, and no command is sent

#### Scenario: The game goes on while the user looks

- **WHEN** the user looks at move 20 and Stockfish's reply is played
- **THEN** the board still shows move 20, the status line reads `Looking at move 20 of 32`, and the notice line reads `Your move is waiting. Tap End.`

#### Scenario: The game ends while the user looks

- **WHEN** the game ends while the user looks at an earlier move
- **THEN** no game-over panel is shown, the position stays, and `End` or `Back` shows the live position with the result

#### Scenario: Moves with no move played

- **WHEN** the game screen shows the start position of a new game as White
- **THEN** `Moves` is drawn inactive and sends nothing

#### Scenario: Looking is not saved

- **WHEN** the app is closed while the user looks and started again
- **THEN** the menu is shown and `Continue` shows the live position

#### Scenario: Only what changed is redrawn

- **WHEN** the user taps `Back` once
- **THEN** only the changed squares, the two move-list rows and the status line are marked for redraw, and no full-screen refresh is requested

#### Scenario: Layout

- **WHEN** the game screen is rendered at 1404×1872 in the normal and in the stepping row, with the Chessnut Air offered and the engine stopped
- **THEN** every button is at least 120 px wide and 100 px tall, no text is cut off, and header, board, row and move list do not overlap

### Requirement: The game-over panel offers export

The panel that opens when a game ends SHALL have an `Export` button beside `Rematch`, `Look at the board` and `Back`. It SHALL open the export screen for the finished game, and `Back` there SHALL return to the panel.

#### Scenario: Export from the panel

- **WHEN** a game ends in checkmate and the user taps `Export`
- **THEN** the export screen opens for that game, and `Back` shows the panel again with the result

#### Scenario: Layout of the panel

- **WHEN** the panel is shown at 1404×1872
- **THEN** all four buttons are at least 120 px wide and 100 px tall and nothing overlaps
