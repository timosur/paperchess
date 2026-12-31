# chessnut-air Specification

## Purpose

The Chessnut Air over USB-C: connecting and disconnecting from the app under the USB role
rules, reading the user's moves from the board's stable positions, showing Stockfish's move on
the board's lights until it is played, and keeping the game intact when board and game differ.

## Requirements

### Requirement: The USB port always goes back to `gadget`

The app SHALL ensure the tablet's USB port is in `gadget` role: at every app start, when the
board disconnects, and when the app closes, and SHALL switch it to `host` only when the user
asks to connect the board. Recovery is layered: the backend exits by itself when its socket
closes, the wrapper forwards termination and restores `gadget` when the backend exits, and the
backend dies with its parent; every start restores `gadget` in any case.

#### Scenario: Start after a crash

- **WHEN** the app starts after a crash while the port was left in `host`
- **THEN** the port is in `gadget` before the user can ask to connect the board

#### Scenario: Backend killed

- **WHEN** the backend process is killed while the board is connected
- **THEN** the port ends up in `gadget`: when the backend's parent dies the kernel sends it
  SIGTERM and its handler writes `gadget`, and the start-time restore covers whatever remains

#### Scenario: App closed from the AppLoad UI

- **WHEN** the user closes the app while the port is in `host`
- **THEN** the backend notices the socket closing, the terminate message or the SIGTERM it
  gets from its parent's death, writes `gadget` and exits, and the port is in `gadget` when
  the app is gone

#### Scenario: Board unplugged

- **WHEN** the board's USB cable is pulled while connected
- **THEN** the app switches the port back to `gadget`, the notice line reads
  `Board is not connected. Touch play works.`, and the game continues by touch

#### Scenario: User connects the board

- **WHEN** the user taps `Connect board`, or `Chessnut Air` in the menu
- **THEN** the port switches to `host`, the app waits for the board, and the notice line
  reads `Connecting to the board…`

#### Scenario: Board not found

- **WHEN** the user asked to connect the board and it does not answer in time
- **THEN** the port is back in `gadget`, the notice line reads
  `Board not found. Check the cable. Touch play works.`, and the game continues by touch

#### Scenario: The USB port cannot be switched

- **WHEN** writing `host` to the role file fails after the user asked to connect the board
- **THEN** the port stays as it was, the notice line reads `The USB port could not be switched.`
  and the game continues by touch
- **WHEN** writing `gadget` fails (at start, on a disconnect, on a device error or at exit)
- **THEN** the app writes it again at most once a second until it works, and shows
  `The USB port could not be switched.` as the notice meanwhile (joined with a failed-save
  notice by `  ·  `)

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

#### Scenario: Rook set down on its castling square

- **WHEN** the user moves a rook to the square it would land on when castling, and the king has
  not moved
- **THEN** the move is not played for about three seconds, so that the king can follow; if the king does,
  the castle is played, and if not, the rook move is played

#### Scenario: King set down on its castling square

- **WHEN** the user moves the king to its castling square first and the rook is still in its
  corner
- **THEN** no mismatch text is shown for about three seconds, so that the rook can follow; if it
  does, the castle is played, and if it does not, the mismatch text appears
- **WHEN** the rook is set down on its castling square while the king is still in the hand, or
  the king stands on its castling square while the rook is in the hand
- **THEN** no mismatch text is shown for about three seconds either, and the castle is played
  when it is whole

#### Scenario: Piece placed on a wrong square and corrected

- **WHEN** the user sets a piece down on an illegal square and then moves it to the legal
  destination, with a stable reading in between
- **THEN** the game sees one move from the last accepted position to the final position, if
  that is a legal move

### Requirement: A piece in the air is not judged

A position that lacks one or two pieces of the last accepted position, and differs in nothing
else, is pieces in the air: the app SHALL NOT play a move or show the mismatch text for it,
however long it lasts. Any other unexplained position SHALL show the mismatch text after one
second of identical reports.

#### Scenario: Two pieces held above the board

- **WHEN** the reported position lacks two pieces compared with the last accepted position
  (the captured piece and the capturing piece, say) and stays that way for many reports
- **THEN** no move is played, no mismatch text is shown, and the screen does not change

#### Scenario: Three pieces missing

- **WHEN** the reported position lacks three pieces, or one piece is missing and another has
  moved, and it is reported continuously for one second
- **THEN** the mismatch text appears

#### Scenario: Piece held above the board

- **WHEN** the reported position lacks one piece compared with the last accepted position and
  stays that way across many reports (the user holds the piece)
- **THEN** no move is played, no mismatch text is shown, and the screen does not change

#### Scenario: Mismatch waits a second

- **WHEN** a position that no legal move explains is reported continuously for one second
- **THEN** the mismatch text appears; before that, nothing is shown for it

### Requirement: Promotion on the board follows the piece placed down

When the user promotes on the board, the piece put down on the last rank decides the promotion
piece. If a pawn still rests on the last rank when the position goes stable, the app SHALL
play a queen promotion and offer to change it on screen; changing it on screen replaces the
last move with the chosen promotion and restarts the engine's search from the corrected
position.

#### Scenario: Knight placed down

- **WHEN** the user puts a knight on the last rank and the position is stable
- **THEN** the game plays a knight promotion

#### Scenario: Pawn left on the last rank

- **WHEN** the position is stable with a pawn still on the last rank
- **THEN** the game plays a queen promotion and the status line reads
  `Promoted to a queen — change it on the screen`, where the promotion picker can correct it.
  On that square a pawn of the same colour counts as matching the game's queen, so the pawn
  left there is not a mismatch afterwards (after the engine's reply, for example); a pawn
  anywhere else that is not the game's piece is a mismatch, and the square is forgotten when
  the promotion is corrected, on a new game and on a take back

#### Scenario: Correcting the promotion on screen

- **WHEN** the user changes a queen-default promotion to a knight on screen
- **THEN** the last move is replaced by the knight promotion and the engine searches again
  from the corrected position

### Requirement: Stockfish's move is shown with lights until played

When Stockfish's move is played, the app SHALL light the from and to squares on the board and
keep them lit until the board position matches the position after the move; then it SHALL
clear the lights. While the lights are pending, the board showing the position before
Stockfish's move is the expected state, not a mismatch.

#### Scenario: Lights stay until the reply is played

- **WHEN** Stockfish's move is played while the board is connected
- **THEN** the from and to squares light up and stay lit while the board still shows the old
  position, and go dark once the user has made the move on the board

#### Scenario: Old position with lights is not a mismatch

- **WHEN** Stockfish's move is played and the board still reports the position from before it
- **THEN** no mismatch text is shown and the status line reads
  `Make Stockfish's move on the board`

#### Scenario: Lights cleared on board change

- **WHEN** the board position matches the position after Stockfish's move
- **THEN** the lights on the from and to squares are cleared

### Requirement: Board and game differing never changes the game

If the board's stable position cannot be explained as the next legal move, the app SHALL show
which squares differ, SHALL wait, and SHALL NOT change the game. Touch play SHALL keep working
in this state. This also covers connecting mid-game: the board's position must match the
game, and a position that differs shows the mismatch text without touching the game.

#### Scenario: Illegal position on the board

- **WHEN** the board's stable position differs from the game in a way no legal move explains
- **THEN** the status line reads `Board and game do not match: <squares>. Move the pieces to
  match, or play on the screen.`, the game is unchanged, and touch moves still work

#### Scenario: User fixes the board by hand

- **WHEN** the user moves the board's pieces until its position matches the game
- **THEN** the app detects the match, clears the message, and board and game are in sync again

#### Scenario: Connect mid-game with a different position

- **WHEN** the board is connected mid-game and its position differs from the game without a
  legal move explaining it
- **THEN** the mismatch text is shown and the game is unchanged

### Requirement: Board moves interlock with the engine

While the engine is thinking, the app SHALL NOT accept board moves: the game waits for the
engine's reply. Once the reply is played, the last accepted board position becomes the
position after it, and board recognition continues from there. A take back with the board
connected resets the accepted position to the restored game position and clears the lights;
if the physical board still shows the pre-take-back position, the normal mismatch handling
applies.

#### Scenario: Board move while the engine thinks

- **WHEN** the user moves a piece on the board while Stockfish is computing its reply
- **THEN** the move is not played from the board and the game is unchanged until the engine's
  reply is played

#### Scenario: Board connected, the user's turn

- **WHEN** a board is connected and shows the game, it is the user's turn, and no other text
  applies (no mismatch, no waiting for the engine's move, the engine is not thinking)
- **THEN** the status line reads `Your move — on the board or on the screen.`

#### Scenario: Take back with the board connected

- **WHEN** the user takes back while the board is connected
- **THEN** the lights are cleared, the accepted board position is the restored game position,
  and a board still showing the old position is handled as a mismatch, never replayed

### Requirement: Board code is tested from recorded messages

Board behaviour SHALL be testable from recorded message streams without the hardware:
decoding position reports, encoding LED messages, the move-recognition state machine, and the
usbfs device layer's error mapping and device lookup over a fake filesystem tree.

#### Scenario: Position decode

- **WHEN** a recorded position report (report ID `01`, 32 bytes, squares h8…a1, values 0–12)
  is fed to the decoder
- **THEN** the decoded position matches the expected board

#### Scenario: LED encode test

- **WHEN** the app asks to light square a2
- **THEN** the encoded LED message is the byte sequence the decode/encode test fixes for a2,
  verified against the recorded-message test

#### Scenario: Device errors map to disconnect

- **WHEN** any usbfs operation on the board device fails (open, disconnect, claim, transfer,
  release)
- **THEN** the app treats it as the board being disconnected and keeps the game playable

### Requirement: The app works without the board

Every board feature SHALL be optional: with no board connected, or with the cable pulled
mid-game, the game SHALL continue fully by touch and no board error SHALL block play.

#### Scenario: Play with no board ever connected

- **WHEN** the user never connects a board
- **THEN** the game is fully playable by touch and no error is shown

### Requirement: The board is offered only where the port can be switched

The app SHALL offer connecting the Chessnut Air only on a tablet that has the USB role file of the reMarkable 2. On any other tablet it SHALL NOT show the button to connect the board, SHALL NOT read or write a USB role, and SHALL NOT show `The USB port could not be switched.` or any other board text. The wrapper SHALL likewise write `gadget` only when the role file exists, and SHALL then end silently. Whether the role file exists SHALL be learnt once, at start.

#### Scenario: A tablet without the role file

- **WHEN** the app starts on a tablet where the role file does not exist
- **THEN** the button row has no `Connect board`, nothing is written to any USB file, and the notice line is empty

#### Scenario: A reMarkable 2

- **WHEN** the app starts on a tablet where the role file exists
- **THEN** `Connect board` is shown and the board works as before

#### Scenario: Closing and crashing without the role file

- **WHEN** the app is closed, or the backend is killed, on a tablet without the role file
- **THEN** the wrapper and the backend end without writing a role and without an error message about the USB port

#### Scenario: A command to connect anyway

- **WHEN** the frontend sends `connectBoard` on a tablet without the role file
- **THEN** nothing is written, the board stays disconnected, and the game is unchanged

#### Scenario: A state without the field

- **WHEN** the frontend gets a state without `boardAvailable`, or with a value that is not `true` or `false`
- **THEN** it does not show `Connect board`

### Requirement: No move is read while the menu is open

While the menu is open the app SHALL keep a connected board connected and SHALL NOT read moves from it. When the game screen opens, the board SHALL match the game once before a move is read from it, unless Stockfish's move still waits to be made on the board.

#### Scenario: Setting up the pieces in the menu

- **WHEN** a game is in progress, the menu is open, and the user moves pieces on the connected board so that they show a legal move of that game for five seconds
- **THEN** the saved game is unchanged

#### Scenario: Continue with a different board

- **WHEN** the user then taps `Continue`
- **THEN** the move is not played, and the mismatch text is shown after a second

#### Scenario: Start with the pieces set up

- **WHEN** the board shows the starting position and the user taps `Start` as White
- **THEN** the status line reads `Your move — on the board or on the screen.` and a move on the board is played

#### Scenario: Stockfish replied while the menu was open

- **WHEN** Stockfish plays its reply while the menu is open and the user taps `Continue`
- **THEN** the lights show the move, the status line reads `Make Stockfish's move on the board`, and making it brings board and game in sync

### Requirement: No move is read while the user looks at earlier moves

While the user looks at an earlier position of the running game, or at an archived game, the app SHALL compare the board only with the live game and SHALL NOT read a move from it. A connected board SHALL stay connected, a pending light SHALL stay on, and the viewed position SHALL NOT be sent to the board. When the user returns to the live position, the board SHALL match the game once before a move is read from it, unless Stockfish's move still waits to be made on the board.

#### Scenario: Pieces moved while looking

- **WHEN** the user looks at move 12 and moves a piece on the connected board so that it shows a legal move of the live game for five seconds
- **THEN** the game and the saved game are unchanged

#### Scenario: Returning with a different board

- **WHEN** the user then taps `Close`
- **THEN** the move is not played, and the mismatch text is shown after a second

#### Scenario: Stockfish's move is lit

- **WHEN** Stockfish's move is waiting on the board and the user looks at an earlier move
- **THEN** the lights stay on the live move, and the notice line reads `Stockfish's move is waiting on the board. Tap End.`

#### Scenario: Board unplugged while looking

- **WHEN** the board is unplugged while the user looks
- **THEN** the game, the viewed position and the stepping buttons are unchanged, and the usual board notice shows after `Close`
