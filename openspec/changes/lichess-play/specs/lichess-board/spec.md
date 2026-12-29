# Spec Delta

## Purpose

The Chessnut Air in Lichess games and puzzles: when a board move is final, what happens when the
board and the game differ while the clock runs, how the opponent's move is shown, and what
happens when the board is pulled out.

## ADDED Requirements

### Requirement: A board move is sent only when it is stable, legal and the user's to make

In a Lichess game the app SHALL send a move read from the board only when all hold: the position
was reported unchanged in 8 consecutive reports and for at least 700 ms of wall time (after the piece-in-the-air and castle-hold rules of
`chessnut-air`); exactly one legal move in the live position explains the change; it is the
user's turn; no earlier move of the user is pending; the game stream is connected. No confirm
tap SHALL be required. A move that is not legal SHALL never be sent.

#### Scenario: A clean move

- **WHEN** the board reports the position after `e2e4` unchanged for 8 reports
- **THEN** exactly one `POST …/move/e2e4` is sent, after the 8th report and not before

#### Scenario: Reports in a burst

- **WHEN** 8 identical reports arrive within 200 ms
- **THEN** the move is sent only after 700 ms of wall time since the first of them

#### Scenario: A reading that flickers

- **WHEN** the reports show the move for 7 reports, then the old position for 1, then the move again for 8
- **THEN** one move is sent, after the last 8 reports, and none before

#### Scenario: A piece put down and moved on within a second

- **WHEN** a piece lands on a wrong square for 5 reports and is then moved to the right square for 8
- **THEN** only the move from the starting square to the right square is sent

#### Scenario: Pieces in the air

- **WHEN** one or two pieces are missing from the position for 5 seconds
- **THEN** nothing is sent and no mismatch text appears

#### Scenario: An illegal rearrangement

- **WHEN** two pieces are swapped so that no legal move explains the position
- **THEN** nothing is sent, and after one second the mismatch text is shown

#### Scenario: Capture and castling

- **WHEN** a capture is made in either order, or a castle king first or rook first
- **THEN** one correct move is sent after the stability window, with castling as the king's two-square UCI move (`e1g1`)

#### Scenario: En passant

- **WHEN** the board shows an en passant capture (the capturing pawn moved, the passed pawn removed) for 8 reports and 700 ms
- **THEN** one `POST …/move/e5d6` is sent

#### Scenario: Promotion with a capture

- **WHEN** a white pawn on d7 captures a rook on c8 and a queen is put down on c8
- **THEN** `d7c8q` is sent; with only the pawn on c8 nothing is sent and the picker is shown

#### Scenario: Not the user's turn

- **WHEN** the board shows a legal move for the user while the opponent is to move
- **THEN** nothing is sent and the board is a mismatch after one second

#### Scenario: The stream is down

- **WHEN** the board shows a legal move while the game stream is down
- **THEN** nothing is sent, the status shows `No connection to Lichess. Reconnecting…`, and the board counts as differing from the game until it shows the game's position

### Requirement: One status text wins, in a fixed order

The status in a Lichess game SHALL be the first that applies of: the result; `Your Lichess sign-in is no longer valid.`; the connection and send texts; `Lichess did not accept your move.`; the promotion text; the mismatch text; `Make your opponent's move on the board`; `<name> has left the game.`; the move prompts; `Board is not connected. Touch play works.`.

#### Scenario: A lit opponent move with the clock running

- **WHEN** the opponent has moved, the lights are on, the user's clock runs and the board still shows the position before the opponent's move
- **THEN** the status is `Make your opponent's move on the board` (not a mismatch)

#### Scenario: A lit opponent move and a board that shows something else

- **WHEN** the same, but the board shows a position that is neither the one before nor the one after the opponent's move
- **THEN** after one second the status is `Board and game do not match: e4, d5. Your clock is running. Move the pieces to match, or play on the screen.` and the lights stay on

#### Scenario: A mismatch and a lost connection

- **WHEN** the board differs and the game stream is down
- **THEN** the status is `No connection to Lichess. Reconnecting…`, and the mismatch text returns when the stream is back and the board still differs

### Requirement: A promotion on the board needs the new piece

A pawn left on the last rank SHALL never be sent as a default queen in a Lichess game or puzzle. The status SHALL be `Promotion: put the
new piece on the board, or pick it on the screen.` and the screen SHALL show the promotion picker. Putting the new piece on the last rank, or picking on the screen, SHALL send the move with that piece.

#### Scenario: A pawn rests on the last rank

- **WHEN** a white pawn is put on e8 and stays for 8 reports
- **THEN** nothing is sent, the status and the picker are shown

#### Scenario: The piece is put down

- **WHEN** a knight is put on e8 instead
- **THEN** `e7e8n` is sent

#### Scenario: The picker is used

- **WHEN** the user picks the rook on the screen
- **THEN** `e7e8r` is sent

### Requirement: When the board differs the clock keeps running and the app does not move for the user

If the board shows a position that the game does not, the app SHALL show which squares differ, SHALL NOT change the game or send a move from the board, SHALL keep the clocks running, and touch play SHALL keep working. The text on the user's turn SHALL name the running clock; on the opponent's turn it SHALL be the offline text.

#### Scenario: Mismatch on the user's turn

- **WHEN** it is the user's turn and the board shows `e4` and `d5` differently from the game for one second
- **THEN** the status is the first text, `boardWait` is `mismatch`, the user's clock box keeps counting, and no request was sent

#### Scenario: Mismatch on the opponent's turn

- **WHEN** it is the opponent's turn and the board differs
- **THEN** the status is the second text and the opponent's clock keeps counting

#### Scenario: The user plays on the screen instead

- **WHEN** the board differs and the user plays a legal move by touch
- **THEN** the move is sent, the board is compared with the new position, and the mismatch text follows if it still differs

#### Scenario: Lichess refuses a board move

- **WHEN** the move request answers `400`
- **THEN** the game returns to the server's position and the status is `Lichess did not accept your move. Move the pieces back to match.`

### Requirement: The opponent's move is lit until it is made on the board

When the opponent moves and a board is connected, the app SHALL light the move's two squares and show `Make your opponent's move on the board`
until the board shows the new position, then put the lights out. This SHALL be the offline rule for the engine's move.

#### Scenario: One opponent move

- **WHEN** `gameState` adds `e7e5` and a board is connected
- **THEN** the LED message lights e7 and e5, the status is `Make your opponent's move on the board`, and when the board shows the new position the lights go out

#### Scenario: Several moves at once after a reconnect

- **WHEN** a new `gameFull` brings three opponent moves
- **THEN** the board is a mismatch until it shows the final position, and no old move is lit

### Requirement: Pulling out the board does not touch the game

When the board is unplugged, times out or fails, the USB port SHALL go back to `gadget`, the
lights SHALL be forgotten, the status SHALL say `Board is not connected. Touch play works.` where nothing more
important applies, and the game, the clocks and the streams SHALL not change. A move still being recognised SHALL not be sent.

#### Scenario: Unplugged mid-game

- **WHEN** the board device fails while a game is running and the user has a move half made on it
- **THEN** `gadget` is written, no move is sent, the clocks keep counting and the user can move by touch

#### Scenario: Connecting a board mid-game

- **WHEN** the user taps `Connect board` in a Lichess game and the board shows another position
- **THEN** the mismatch text is shown and the game is unchanged

### Requirement: Puzzles use the board the same way

In a puzzle a board move SHALL be judged after 5 stable reports, and a correct move's reply SHALL be lit as in a game.

#### Scenario: A puzzle on the board

- **WHEN** the board shows the puzzle's first solution move for 5 reports
- **THEN** the move is judged correct, the reply is lit and `Make your opponent's move on the board` is shown
