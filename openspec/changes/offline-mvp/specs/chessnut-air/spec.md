# Spec Delta

## Purpose

The Chessnut Air over USB-C: connecting and disconnecting from the app under the USB role
rules, reading the user's moves from the board's stable positions, showing Stockfish's move on
the board's lights until it is played, and keeping the game intact when board and game differ.

## ADDED Requirements

### Requirement: The USB port always goes back to `gadget`

The app SHALL ensure the tablet's USB port is in `gadget` role: at every app start, when the
board disconnects, and when the app closes — including when the backend crashes or is killed —
and SHALL switch it to `host` only when the user asks to connect the board.

#### Scenario: Start after a crash

- **WHEN** the app starts after a crash while the port was left in `host`
- **THEN** the port is in `gadget` before the user can ask to connect the board

#### Scenario: Backend killed

- **WHEN** the backend process is killed while the board is connected
- **THEN** the port ends up in `gadget` (the start-time wrapper restores it when the child
  exits)

#### Scenario: Board unplugged

- **WHEN** the board's USB cable is pulled while connected
- **THEN** the app switches the port back to `gadget`, the status line reads
  `Board is not connected. Touch play works.`, and the game continues by touch

#### Scenario: User connects the board

- **WHEN** the user taps `Connect board`
- **THEN** the port switches to `host`, the app waits for the board, and the status line shows
  that it is connecting

### Requirement: The user's move is read from stable positions

The app SHALL accept a board position as the user's move only after it has been reported
identically three times in a row, and SHALL interpret it as the move it makes from the last
accepted position: a simple move, a capture (in either order of the two changes), a castle
(king or rook moved first), or an en-passant capture. A position that no legal move explains
is not played.

#### Scenario: Simple move on the board

- **WHEN** the user moves a piece on the board and the new position is reported stably
- **THEN** the move is played in the game and the move list updates

#### Scenario: Capture with the captured piece lifted first

- **WHEN** the captured piece is lifted before the capturing piece lands, across separate
  reports
- **THEN** the app still recognises the capture once both changes are present and stable

#### Scenario: Castling with the rook moved first

- **WHEN** the user castles and moves the rook before the king, in separate reports
- **THEN** the castle is played in the game

#### Scenario: Piece placed on a wrong square and corrected

- **WHEN** the user sets a piece down on an illegal square and then moves it to the legal
  destination, with a stable reading in between
- **THEN** the game sees one move from the last accepted position to the final position, if
  that is a legal move

### Requirement: Promotion on the board follows the piece placed down

When the user promotes on the board, the piece put down on the last rank decides the promotion
piece. If a pawn still rests on the last rank when the position goes stable, the app SHALL
play a queen promotion and offer to change it on screen.

#### Scenario: Knight placed down

- **WHEN** the user puts a knight on the last rank and the position is stable
- **THEN** the game plays a knight promotion

#### Scenario: Pawn left on the last rank

- **WHEN** the position is stable with a pawn still on the last rank
- **THEN** the game plays a queen promotion and the status line reads
  `Promoted to a queen — change it on the screen`, where the promotion picker can correct it

### Requirement: Stockfish's move is shown with lights until played

When Stockfish's move is played, the app SHALL light the from and to squares on the board and
keep them lit until the board position matches the position after the move; then it SHALL
clear the lights.

#### Scenario: Lights stay until the reply is played

- **WHEN** Stockfish's move is played while the board is connected
- **THEN** the from and to squares light up and stay lit while the board still shows the old
  position, and go dark once the user has made the move on the board

#### Scenario: Lights cleared on board change

- **WHEN** the board position matches the position after Stockfish's move
- **THEN** the lights on the from and to squares are cleared

### Requirement: Board and game differing never changes the game

If the board's stable position cannot be explained as the next legal move, the app SHALL show
which squares differ, SHALL wait, and SHALL NOT change the game. Touch play SHALL keep working
in this state.

#### Scenario: Illegal position on the board

- **WHEN** the board's stable position differs from the game in a way no legal move explains
- **THEN** the status line reads `Board and game do not match: <squares>. Move the pieces to
  match, or play on the screen.`, the game is unchanged, and touch moves still work

#### Scenario: User fixes the board by hand

- **WHEN** the user moves the board's pieces until its position matches the game
- **THEN** the app detects the match, clears the message, and board and game are in sync again

### Requirement: Board code is tested from recorded messages

Board behaviour SHALL be testable from recorded message streams without the hardware:
decoding position reports, encoding LED messages, and the move-recognition state machine.

#### Scenario: Position decode

- **WHEN** a recorded position report (report ID `01`, 32 bytes, squares h8…a1, values 0–12)
  is fed to the decoder
- **THEN** the decoded position matches the expected board

#### Scenario: LED encode test

- **WHEN** the app asks to light square a2
- **THEN** the encoded LED message is the byte sequence the decode/encode test fixes for a2,
  verified against the recorded-message test

### Requirement: The app works without the board

Every board feature SHALL be optional: with no board connected, or with the cable pulled
mid-game, the game SHALL continue fully by touch and no board error SHALL block play.

#### Scenario: Play with no board ever connected

- **WHEN** the user never connects a board
- **THEN** the game is fully playable by touch and no error is shown