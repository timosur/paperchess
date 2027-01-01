## MODIFIED Requirements

### Requirement: A puzzle never touches the saved game or the USB port

Opening, solving or leaving a puzzle SHALL NOT read, write or change the saved game or the archive. A reply of Stockfish that is pending in the saved game SHALL still be played and saved while a puzzle is open. The USB port SHALL not be changed by a puzzle. `Puzzles` SHALL be opened from Practice. `Back` SHALL leave a puzzle at any time and lead to the puzzle choices; `Back` there leads to Practice, and `Back` on Practice to the home screen.

#### Scenario: A game in progress

- **WHEN** a game with 26 half-moves is saved, and the user solves three puzzles and returns to Home
- **THEN** `Continue` on Play still names 26 half-moves and the saved game file is byte-identical

#### Scenario: Stockfish replies during a puzzle

- **WHEN** the user opens a puzzle while Stockfish is thinking
- **THEN** the reply is played and saved, the puzzle is unaffected, and `Continue` shows the game with the reply

#### Scenario: Leaving

- **WHEN** the user taps `Back` mid-puzzle, then `Back` on the puzzle choices
- **THEN** Practice is shown, and the saved game is unchanged
