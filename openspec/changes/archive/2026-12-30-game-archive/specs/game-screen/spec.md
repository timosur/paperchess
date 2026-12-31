## ADDED Requirements

### Requirement: The running game can be looked through move by move

The game screen SHALL have a `Moves` button, inactive until a move was played. It SHALL turn the button row into `Close`, `Start`, `Back`, `Forward`, `End` and `Flip board` and show the position after the chosen move, one step back at first with its marks, the move highlighted, and the status line `Looking at move 12 of 31`. `Close` returns to the live position. `Take back`, `Resign` and `Menu` are not reachable while looking, and taps on the board do nothing.

#### Scenario: Look one move back

- **WHEN** 31 plies are played and the user taps `Moves`
- **THEN** the board shows the position after ply 30, the move list highlights that move, the status line reads `Looking at move 30 of 31`, and the button row shows `Close`, `Start`, `Back`, `Forward`, `End` and `Flip board`

#### Scenario: Step and return

- **WHEN** the user taps `Start`, then `End`
- **THEN** the board shows the start position with `Looking at move 0 of 31`, then the live position and the normal button row

#### Scenario: Close

- **WHEN** the user taps `Close` after stepping back five moves
- **THEN** the live position, the normal button row and the live status line are shown, and the game, the saved game and the archive are unchanged

#### Scenario: Taps do nothing

- **WHEN** the user taps a piece or a square while looking back
- **THEN** nothing is selected, no move is played, and no command is sent

#### Scenario: The game goes on while the user looks

- **WHEN** the user looks at move 20 and Stockfish's reply is played
- **THEN** the board still shows move 20, the status line reads `Looking at move 20 of 32`, and the notice line reads `Your move is waiting. Tap End.`

#### Scenario: The game ends while the user looks

- **WHEN** the game ends while the user looks at an earlier move
- **THEN** no game-over panel is shown, the position stays, and `End` or `Close` shows the live position with the result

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

## MODIFIED Requirements

### Requirement: The empty and fresh states are explicit

Before the first move the app SHALL show the starting position with an empty move list, and
a new game SHALL be started only from the menu or with `Rematch`. The game screen SHALL have
no choices for colour and strength.

#### Scenario: New game choices

- **WHEN** the game screen is shown
- **THEN** its button row is `Menu`, `Moves`, `Take back`, `Resign`, `Flip board` and `Connect board` (or
  `Disconnect board`), without `New game`, and tapping `Menu` shows the menu with the choices

### Requirement: Destructive actions ask for confirmation

`Resign` and, in the menu, `Start` while a game is in progress SHALL show a confirmation dialog before
changing anything, with the labels fixed below.

#### Scenario: Resign confirmation

- **WHEN** the user taps `Resign`
- **THEN** a dialog asks `Resign this game?` with buttons `Resign` and `Cancel`, and the game
  changes only on `Resign`

#### Scenario: New game confirmation

- **WHEN** the user taps `Start` in the menu while a game is in progress
- **THEN** a dialog asks `Start a new game? The current game goes to Recent games.` with buttons
  `New game` and `Cancel`, and nothing changes on `Cancel`
