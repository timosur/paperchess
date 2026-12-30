## ADDED Requirements

### Requirement: Earlier positions of the running game can be looked at without changing it

The app SHALL let the user look at the position after any earlier move of the running game, and the start position, without changing the game: no move is played, taken back or undone, the turn, the clocks of a Lichess game, the pending engine reply and the saved game stay as they are, and nothing about looking is saved. The position shown SHALL be worked out from the game's moves by the backend. A request for a position outside the game SHALL be ignored.

#### Scenario: The game is unchanged by looking

- **WHEN** the user steps back five moves and returns
- **THEN** the move list, the position, the turn and the save file are exactly what they were

#### Scenario: Looking at the start position

- **WHEN** the user looks at move 0
- **THEN** the standard starting position is shown with no last-move mark

#### Scenario: A position outside the game

- **WHEN** a command asks for move 99 in a game of 31 plies, or a negative number, or a text
- **THEN** nothing changes and the app does not panic

#### Scenario: A reply arrives while looking

- **WHEN** the engine's move is played while the user looks at move 12
- **THEN** the game contains the move, it is saved, and the position shown is still that of move 12

#### Scenario: A Lichess game

- **WHEN** a Lichess game is open and the user looks at an earlier move
- **THEN** the position of that move is shown, the game and its clocks go on, and no local engine runs
