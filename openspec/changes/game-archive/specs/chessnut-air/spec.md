## ADDED Requirements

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
