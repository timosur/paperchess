## MODIFIED Requirements

### Requirement: An archived game is opened in a viewer that cannot change it

Tapping a row SHALL open the game in a viewer at its last move, with the board, marks, move list and the status line `Move 12 of 31` (`Start position` before the first move). The buttons SHALL be `Back`, `Start`, `Previous`, `Next`, `End` and `Flip board`; those that cannot act are drawn inactive. `Back` leads to Recent games. The viewer SHALL accept no board input and SHALL never change the archive or the saved game.

#### Scenario: Open a game

- **WHEN** the user taps a row of a game of 31 plies
- **THEN** the board shows the final position, the status line shows the result, `Next` and `End` are inactive, and the last move is highlighted in the move list and marked on the board

#### Scenario: Step back and forward

- **WHEN** the user taps `Previous` three times and `Next` once
- **THEN** the board shows the position after ply 29, the status line reads `Move 29 of 31`, the move list highlights that move, and the saved game and the archive file are unchanged

#### Scenario: Start and End

- **WHEN** the user taps `Start`, then `End`
- **THEN** the board shows the start position with `Start position` and no mark, then the final position

#### Scenario: Only what changed is redrawn

- **WHEN** the user taps `Previous` or `Next` once
- **THEN** only the squares whose piece or mark changed, the two move-list rows, and the status line are marked for redraw, and no full-screen refresh is requested

#### Scenario: Castling and en passant

- **WHEN** a step passes a castling move or an en passant capture
- **THEN** the squares of the king and rook, or of the passed pawn, are marked for redraw as well

#### Scenario: Taps on the board do nothing

- **WHEN** the user taps squares in the viewer
- **THEN** nothing is selected and no state is sent

#### Scenario: Back to the list

- **WHEN** the user taps `Back` in the viewer
- **THEN** Recent games shows the page the game was on

#### Scenario: The file is damaged when it is opened

- **WHEN** the file of a row has become unreadable or damaged since the list was made
- **THEN** the list stays, the game leaves it, and the notice reads `This game could not be read.`

#### Scenario: Hostile commands

- **WHEN** a command names a game id that is not listed, a step outside the game or a wrong type
- **THEN** nothing changes and the app does not panic

#### Scenario: The viewer never wakes the engine

- **WHEN** an archived game is open
- **THEN** no engine process is started by it and no board is read as a move
### Requirement: Recent games are listed

The list SHALL show the archived games, newest first, eight to a page, with `Newer`, `Older`, `Back` and the text `Page 2 of 5`. Each row SHALL show the result for the user (`You won — checkmate`, `Draw — stalemate`, `You resigned`, `Not finished`) and, below it, the game (`Stockfish · 1800 · You played White · 31 moves · 30 Dec`). The year is added for another year; a date before 2024-01-01 is left out. The draw texts are those of the game screen.

#### Scenario: A page of games

- **WHEN** 11 games are archived and the user opens `Recent games`
- **THEN** page 1 shows the eight newest, `Page 1 of 2` is shown, `Newer` is inactive and `Older` works, and `Older` shows the other three

#### Scenario: Row texts

- **WHEN** a game as Black at `2100` was lost by checkmate on 28 Dec of this year with 31 plies
- **THEN** the row reads `You lost — checkmate` and `Stockfish · 2100 · You played Black · 16 moves · 28 Dec`

#### Scenario: Unfinished game

- **WHEN** the list shows a game left behind by a new game
- **THEN** its first line reads `Not finished`

#### Scenario: No games

- **WHEN** nothing is archived and the user opens `Recent games`
- **THEN** `No games yet.` and `Back` are shown, and no error

#### Scenario: Directory unreadable

- **WHEN** `games/` cannot be read
- **THEN** the list reads `Recent games could not be read.` and `Back` works

#### Scenario: Layout

- **WHEN** the list is rendered at 1404×1872 with a full page
- **THEN** all eight rows, the page text and the buttons are visible, nothing overlaps or scrolls, every row and button is at least 120 px wide and 100 px tall, and paging marks only the rows and the buttons that change for redraw
