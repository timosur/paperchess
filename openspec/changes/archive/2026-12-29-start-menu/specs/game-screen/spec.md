# Spec Delta

## ADDED Requirements

### Requirement: The header always names the opponent

The first line of the game screen's header SHALL name the opponent, the strength and the user's colour for the whole game, also after it ended.

#### Scenario: Opponent line

- **WHEN** the user plays Black against Stockfish at `Strong`
- **THEN** the first line reads `Stockfish · Strong · You play Black`, whatever the status and the notice are

### Requirement: The status line says whose turn it is

When the user can move and no other status applies, the status line SHALL read `Your move`, or `Your move — on the board or on the screen.` when a connected board shows the game's position. It SHALL be the largest text of the header. It SHALL never be empty while a game is in progress.

#### Scenario: The user's turn by touch

- **WHEN** it is the user's turn and no board is connected
- **THEN** the status line reads `Your move`

#### Scenario: A board that has not matched the game yet

- **WHEN** a board has just been connected, it is the user's turn, and the board has not matched the game
- **THEN** the status line reads `Your move` until the board matches or counts as different

#### Scenario: The longest texts fit

- **WHEN** the status is the mismatch text with eight squares and two notices are shown
- **THEN** all three lines of the header are readable in full, without overlap

### Requirement: The notice line shows at most two messages

The notice line SHALL show what does not stop play, joined by `  ·  `, and at most the first two of: a failed save, a damaged save, the USB port that could not be switched, the state of the board.

#### Scenario: Three messages at once

- **WHEN** a save has failed, the port could not be switched back, and the board was unplugged
- **THEN** the notice line reads `The game could not be saved. Play continues.  ·  The USB port could not be switched.`

### Requirement: The last move and a check are marked

The board SHALL mark the two squares of the last move and the square of a king in check. Each mark SHALL differ in shape or width from the selected square and from the targets, without relying on colour, and leave the piece readable.

#### Scenario: Stockfish's move

- **WHEN** Stockfish has played `g8f6`
- **THEN** g8 and f6 are marked, and no other square carries the mark

#### Scenario: Check

- **WHEN** the side to move is in check
- **THEN** its king's square carries the check mark, and it is gone after the check is answered

#### Scenario: Take back to the start

- **WHEN** the user takes back the only move
- **THEN** no square carries a mark

#### Scenario: Hostile marks

- **WHEN** a state names `z9` as the check square or a last move that is not two squares
- **THEN** no mark is drawn and the screen renders without errors

### Requirement: The board shows coordinates

The squares of the bottom row SHALL carry their file letter and those of the left column their rank number, for either side at the bottom, small enough not to touch the piece's middle.

#### Scenario: Flipped board

- **WHEN** Black is at the bottom
- **THEN** the bottom row reads `h` to `a` from left to right and the left column `1` to `8` from top to bottom

### Requirement: A finished game offers what comes next

When a game ends while the game screen is shown, a panel SHALL show the result with `Rematch`, `Look at the board` and `Menu`. `Rematch` SHALL start a game with the same colour and strength without a question. `Look at the board` SHALL close the panel for this game.

#### Scenario: Rematch

- **WHEN** the user lost as White at `Easy` and taps `Rematch`
- **THEN** a new game as White at `Easy` begins and the panel is gone

#### Scenario: Look at the board

- **WHEN** the user taps `Look at the board`
- **THEN** the final position and the move list are visible, and the panel does not come back with later states of this game

#### Scenario: Taking back a finished game

- **WHEN** the user closes the panel after a checkmate, takes back, and the game ends again
- **THEN** the panel is shown again

#### Scenario: The game ends while the menu is open

- **WHEN** Stockfish gives checkmate while the menu is open
- **THEN** no panel is shown, and the menu shows `Look at the last game` with `Checkmate — Stockfish wins.`

#### Scenario: The last move could not be saved

- **WHEN** the game ends and saving it fails
- **THEN** the panel shows the result, and the notice line `The game could not be saved. Play continues.` stays visible

## MODIFIED Requirements

### Requirement: The layout fits 1404×1872 portrait

The screen SHALL show, top to bottom: a header (opponent line, status line and notice line), the 1404×1404 board, a row of
buttons, and the scrollable move list, all within 1404×1872 without overlap.

#### Scenario: Full layout on the tablet resolution

- **WHEN** the frontend is rendered at 1404×1872
- **THEN** header, board, buttons and move list are all visible without scrolling the page,
  and the move list scrolls inside its own area

### Requirement: Only changed areas refresh

After a move or any other change, the app SHALL mark only the areas that changed for redraw —
the board squares whose piece or mark changed, the move list and the changed lines of the header — and SHALL NOT redraw the whole
screen for a single move.

#### Scenario: Refresh after a quiet move

- **WHEN** the user plays a simple move with no capture
- **THEN** exactly the two squares of the move, the two squares that carried the mark of the
  move before it, the move list and the status line are marked for redraw, and no other square
  is

#### Scenario: Refresh after castling

- **WHEN** the user castles
- **THEN** the four affected squares and the two squares that carried the mark of the move
  before it are marked for redraw, and no other square is

#### Scenario: Refresh after a check

- **WHEN** a move gives check, or answers one
- **THEN** the square of the king whose mark appears or goes is marked for redraw as well

### Requirement: The status line shows error and end states with exact texts

The app SHALL report every error and end state in the header, on the line named in each scenario, with the exact texts
fixed there, and SHALL NOT use any other wording for them.

#### Scenario: Engine crashed

- **WHEN** the engine process dies
- **THEN** the status line reads `Stockfish stopped.` and a `Restart engine` button appears

#### Scenario: Board disconnected

- **WHEN** a connected board disconnects without the user asking for it
- **THEN** the notice line reads `Board is not connected. Touch play works.` until the user moves
  on the screen, starts a game, or connects or disconnects the board, and the status line keeps
  showing the turn

#### Scenario: Board never asked for

- **WHEN** the user plays by touch and has not asked to connect the board
- **THEN** neither line says anything about the board

#### Scenario: Board connecting

- **WHEN** the user has asked to connect the board and the board has not answered yet
- **THEN** the notice line reads `Connecting to the board…`

#### Scenario: Waiting for the user's board move

- **WHEN** Stockfish's move has been played, the lights are on, and the board still shows the
  old position
- **THEN** the status line reads `Make Stockfish's move on the board`

#### Scenario: Board differs

- **WHEN** the connected board's position cannot be explained as the next legal move and has
  been unexplained for one second
- **THEN** the status line lists the squares that differ and tells the user to match them or
  play on the screen, for example
  `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`

#### Scenario: Game over texts

- **WHEN** a game ends
- **THEN** the status line reads exactly one of `Checkmate — you win.`,
  `Checkmate — Stockfish wins.`, `Stalemate — draw.`, `Draw — threefold repetition.`,
  `Draw — 50-move rule.`, `Draw — insufficient material.`, `You resigned — Stockfish wins.`

#### Scenario: Damaged save texts

- **WHEN** a damaged save file is handled at start
- **THEN** the notice line reads `The saved game could not be read. Started the previous
  save.` or `The saved game could not be read. Started a new game.`, matching whether a
  previous save was restored

### Requirement: The empty and fresh states are explicit

Before the first move the app SHALL show the starting position with an empty move list, and
a new game SHALL be started only from the menu or with `Rematch`. The game screen SHALL have
no choices for colour and strength.

#### Scenario: New game choices

- **WHEN** the game screen is shown
- **THEN** its button row is `Menu`, `Take back`, `Resign`, `Flip board` and `Connect board` (or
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
- **THEN** a dialog asks `Start a new game? The current game will be lost.` with buttons
  `New game` and `Cancel`, and nothing changes on `Cancel`
