## ADDED Requirements

### Requirement: Player bars show both sides

The game screen SHALL show a player bar of 96 px above the board and one below it. The bar above SHALL belong to the colour at the top of the board and the bar below to the colour at the bottom, so that flipping swaps them. Each bar SHALL show an avatar, the name, the rating text when the state has one, the captured pieces and the lead as `+N` for the side ahead. The frontend SHALL show what the backend sends in `players` and SHALL NOT compute captures or material.

#### Scenario: Against Stockfish at the start

- **WHEN** a new game as White against Stockfish at `Strong` is shown
- **THEN** the top bar reads `Stockfish` and `Strong` with the engine avatar, the bottom bar reads `You` with the person avatar and no rating, neither bar shows a captured piece or a lead, and no clock box is drawn

#### Scenario: The user plays Black

- **WHEN** the user plays Black and the board is not flipped
- **THEN** the bar of White (`Stockfish`) is above the board and the bar of Black (`You`) below it

#### Scenario: The board is flipped

- **WHEN** the user taps `Flip board`
- **THEN** the two bars have swapped places with their pieces, leads and clocks, and the squares and both bars are marked for redraw

#### Scenario: The rating is text from the backend

- **WHEN** the state's `players.black.rating` is `≈1800` instead of `Strong`
- **THEN** the bar shows `≈1800` and nothing else in the screen changes

#### Scenario: Long and hostile texts

- **WHEN** a state carries a 5,000-character name, a `kind` that is not `engine` or `person`, `captured` of `"zzz"`, a `lead` of `-4` or `1e9`, or no `players` at all
- **THEN** the screen renders without errors, a name is shortened to 40 characters and elided before the clock box or the bar's end, an unknown `kind` is drawn as a person, and invalid `captured` and `lead` show no pieces and no lead

#### Scenario: Touching a bar

- **WHEN** the user touches a bar
- **THEN** nothing happens and nothing is sent

### Requirement: Captured pieces and material come from the backend

The backend SHALL send, for each colour in `players`, the pieces that colour has captured and its material lead, computed from the moves of the game shown. `captured` SHALL list the captured pieces as FEN letters, queen first, then rook, bishop, knight and pawn. `lead` SHALL be the material on the board of that colour minus that of the other (pawn 1, knight 3, bishop 3, rook 5, queen 9), or `0` when that colour is not ahead. The bar SHALL show `+N` only for a `lead` above `0`.

#### Scenario: A capture

- **WHEN** White takes a black pawn on d5
- **THEN** `players.white.captured` is `p`, `players.white.lead` is `1`, `players.black.lead` is `0`, and White's bar shows one pawn and `+1`

#### Scenario: En passant

- **WHEN** a pawn is taken en passant
- **THEN** it is counted as a captured pawn of the side that took it

#### Scenario: Equal trades

- **WHEN** both sides have taken a knight
- **THEN** both bars show a knight and no lead

#### Scenario: Promotion

- **WHEN** a pawn promotes to a queen without a capture
- **THEN** no piece is added to a captured list, and the promoting side's lead rises by 8

#### Scenario: A promoted piece is captured

- **WHEN** a queen that was promoted is captured
- **THEN** it counts as a queen in the captured list of the capturing side

#### Scenario: Take back

- **WHEN** the user takes back a move that was a capture
- **THEN** the captured piece and the lead are gone from the next state and the bar is marked for redraw

#### Scenario: A restored game

- **WHEN** the app starts with a saved game in which pieces were captured
- **THEN** the first state of the game screen already shows them, without a move being played

#### Scenario: The longest game

- **WHEN** a game of 1,100 half-moves is shown
- **THEN** the state is produced without a panic or a visible delay, and `captured` never holds more than 15 letters per colour

### Requirement: Avatars are drawn by the app

The avatar of an engine SHALL be a drawn robot and the avatar of a person a drawn generic figure, from pictures that are part of the app. The app SHALL NOT load an avatar from a network, and SHALL NOT use letters or the tablet's fonts as an avatar.

#### Scenario: Engine and person

- **WHEN** `players.black.kind` is `engine` and `players.white.kind` is `person`
- **THEN** Black's bar shows the engine avatar and White's the person avatar, and the two pictures differ

#### Scenario: No network

- **WHEN** the game screen is shown offline
- **THEN** every avatar and every captured piece is loaded from the app's own files and nothing is requested from a network

### Requirement: A clock has a fixed place in the bar

A bar SHALL show a clock box of 360×96 px at x 1020 when, and only when, the state's `clock` for that colour is not empty. The box SHALL show the text the backend sends, drawn white on black while `clockRunning` is `true` for that colour and plain otherwise. A game without clocks SHALL show no box and no empty frame. The offline game SHALL send no clock.

#### Scenario: No clock offline

- **WHEN** the user plays against Stockfish
- **THEN** neither bar has a clock box, and the name and the captured pieces may use the space

#### Scenario: A running clock

- **WHEN** a state has `players.black.clock` `9:58` and `players.black.clockRunning` `true`
- **THEN** Black's bar has a clock box at x 1020 reading `9:58` in white on black, and the other box is plain

#### Scenario: A clock tick

- **WHEN** only the running clock's text changes between two states
- **THEN** only that clock box is marked for redraw, and no bar, square, line or button is

#### Scenario: Hostile clock text

- **WHEN** a clock text is longer than 10 characters or holds characters other than digits, `:` and `.`
- **THEN** no clock box is drawn for that colour

### Requirement: Move targets never cover a piece

An empty square the selected piece can move to SHALL be marked with a black dot of 44 px. A square holding a piece the selected piece can capture SHALL be marked with black triangles in its four corners, drawn under the piece, and SHALL NOT show a dot, a ring or any other item above the piece. The mark of a capture SHALL differ in shape from the selected square's frame, the last move's frame and the check ring.

#### Scenario: A quiet target

- **WHEN** the user taps a pawn on e2 in the start position
- **THEN** e3 and e4 each show a dot and no corner triangles

#### Scenario: A capture target

- **WHEN** the user taps a knight that can take a black pawn on e5
- **THEN** e5 shows four corner triangles under the pawn, no dot and no ring, and the pawn is fully drawn

#### Scenario: No dot on an occupied square

- **WHEN** any piece is selected in any position, including one with a capture, a check and a promotion
- **THEN** no square that holds a piece shows a dot, and no item of a target mark is above the piece

#### Scenario: Castling and en passant

- **WHEN** the king can castle, or a pawn can take en passant
- **THEN** the target square, which is empty, shows a dot

#### Scenario: A capture on an edge square

- **WHEN** a capture target is on the bottom row or the left column
- **THEN** the file letter or rank number is still readable on its white chip

#### Scenario: Selection ends

- **WHEN** the selection is dropped or the move is played
- **THEN** no target mark is left on any square, and only the squares that carried one are marked for redraw

### Requirement: Buttons carry an icon and a label

Every button of the game screen's row SHALL show its own drawn icon above its text label: `Menu`, `Take back`, `Resign`, `Flip board`, `Connect board` or `Disconnect board`, and `Restart engine`. The row SHALL sit below the bottom bar, 150 px tall, with 24 px margins and 12 px gaps, and the visible buttons SHALL share its width equally. A button with an icon SHALL keep the label text exactly as named here.

#### Scenario: Four buttons

- **WHEN** the tablet cannot switch the USB port and the engine runs
- **THEN** the row shows `Menu`, `Take back`, `Resign` and `Flip board`, each 330 px wide and 150 px tall with its icon above its label

#### Scenario: Five and six buttons

- **WHEN** the board can be connected, and then the engine has stopped
- **THEN** the row shows five buttons of 265 px and then six of 216 px, each at least 120 px wide and 100 px tall, with no label cut off

#### Scenario: Connect and disconnect

- **WHEN** the board is connected
- **THEN** the button reads `Disconnect board` with the struck-through board icon, otherwise `Connect board` with the plain one

#### Scenario: A button that cannot be used

- **WHEN** `Resign` is inactive because no game is in progress
- **THEN** its icon and label are drawn grey and a tap does nothing

#### Scenario: Missing icon file

- **WHEN** an icon file cannot be loaded
- **THEN** the button still shows its label and works

## MODIFIED Requirements

### Requirement: The game is playable fully by touch

Every action — moving a piece, promotion choice, new game with colour and strength, take back, resign, flip, connect or disconnect the board — SHALL be reachable by touch alone, with touch targets of at least 100 px in both directions for buttons and about 162 px for board squares.

#### Scenario: A move by touch

- **WHEN** the user taps a piece and then an empty or capturable square it can legally move to
- **THEN** the piece moves there, and only the changed squares, the move list, the status line and the bar of a side whose captures or lead changed refresh

#### Scenario: Buttons are large enough

- **WHEN** the layout is inspected
- **THEN** every button is at least 120 px wide and 100 px tall, and board squares are 162 px

### Requirement: The layout fits 1404×1872 portrait

The screen SHALL show, top to bottom: the status area (status line and notice line, 130 px), the top player bar (96 px), the 1296×1296 board at x 54 with squares of 162 px, the bottom player bar (96 px), the scrollable move list (104 px) and the row of buttons (150 px), all within 1404×1872 without overlap.

#### Scenario: Full layout on the tablet resolution

- **WHEN** the frontend is rendered at 1404×1872
- **THEN** the regions start at y 0, 130, 226, 1522, 1618 and 1722 with the heights above, ending at 1872, everything is visible without scrolling the page, and the move list scrolls inside its own area

#### Scenario: The longest texts fit

- **WHEN** the status is the mismatch text with eight squares, two notices are shown, and both bars hold a 40-character name, 15 captured pieces and a lead
- **THEN** every text is readable, nothing overlaps, and the status area stays 130 px

### Requirement: Only changed areas refresh

After a move or any other change, the app SHALL mark only the areas that changed for redraw — the board squares whose piece or mark changed, the move list, the changed lines of the status area, a player bar whose captured pieces, lead, name or rating changed, and a clock box whose text changed — and SHALL NOT redraw the whole screen for a single move.

#### Scenario: Refresh after a quiet move

- **WHEN** the user plays a simple move with no capture
- **THEN** exactly the two squares of the move, the two squares that carried the mark of the move before it, the move list and the status line are marked for redraw, and no other square and no bar is

#### Scenario: Refresh after a capture

- **WHEN** a move captures a piece and the capturing side was not ahead before
- **THEN** the squares of the move, the move list, the status line and the bar of the capturing side are marked for redraw, and the other bar is marked too only when its lead changed

#### Scenario: Refresh after castling

- **WHEN** the user castles
- **THEN** the four affected squares and the two squares that carried the mark of the move before it are marked for redraw, and no other square is

#### Scenario: Refresh after a check

- **WHEN** a move gives check, or answers one
- **THEN** the square of the king whose mark appears or goes is marked for redraw as well

### Requirement: The empty and fresh states are explicit

Before the first move the app SHALL show the starting position with an empty move list, and a new game SHALL be started only from the menu or with `Rematch`. The game screen SHALL have no choices for colour and strength.

#### Scenario: New game choices

- **WHEN** the game screen is shown
- **THEN** its button row is `Menu`, `Take back`, `Resign`, `Flip board` and `Connect board` (or `Disconnect board`), each with its icon, without `New game`, and tapping `Menu` shows the menu with the choices

### Requirement: Pieces are readable in greyscale

White pieces SHALL be filled white with a black outline, and black pieces SHALL be mainly black, on light and dark squares alike. A board piece SHALL be shown at its stored size of 140×140 px, without scaling, and SHALL leave the border of its square free.

#### Scenario: White and black pieces on both square colours

- **WHEN** any piece stands on a light or a dark square
- **THEN** of the piece itself, without the square around it, at least a third is white if it is White's, and at least 60% is black if it is Black's

#### Scenario: The selected square stays visible

- **WHEN** the user taps a piece that can move
- **THEN** the 10 px selection border is visible on all four sides of the 162 px square and the piece does not cover it

### Requirement: The status line says whose turn it is

When the user can move and no other status applies, the status line SHALL read `Your move`, or `Your move — on the board or on the screen.` when a connected board shows the game's position. It SHALL be the largest text of the status area. It SHALL never be empty while a game is in progress.

#### Scenario: The user's turn by touch

- **WHEN** it is the user's turn and no board is connected
- **THEN** the status line reads `Your move`

#### Scenario: A board that has not matched the game yet

- **WHEN** a board has just been connected, it is the user's turn, and the board has not matched the game
- **THEN** the status line reads `Your move` until the board matches or counts as different

#### Scenario: The longest texts fit

- **WHEN** the status is the mismatch text with eight squares and two notices are shown
- **THEN** both lines of the status area are readable in full, without overlap

## REMOVED Requirements

### Requirement: The header always names the opponent

**Reason**: The player bars name both sides for the whole game, so the first header line is no longer needed and its 46 px go to the bars.

**Migration**: The opponent bar shows `Stockfish` and the strength; the user's colour is shown by the side of the board. The text `Stockfish · Strong · You play Black` stays in the start menu's `Continue` button and in the state's `opponent` field.
