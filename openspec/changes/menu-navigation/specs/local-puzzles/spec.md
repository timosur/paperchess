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
### Requirement: The first attempt is recorded

The first attempt at a puzzle SHALL set its mark: solved (`s`) when it is completed with no wrong move and no second hint step, failed (`f`) at once on the first wrong move or the second hint step. `Try again`, leaving or closing SHALL change nothing. Each change SHALL be written atomically to `puzzles/progress.json`, and the counts SHALL come from the marks.

#### Scenario: Solved first time

- **WHEN** the user solves a puzzle with no wrong move and at most the first hint step
- **THEN** its mark is `s` and the count of solved puzzles rises by one

#### Scenario: A wrong move fails at once

- **WHEN** the user makes a wrong move and the app is closed at once
- **THEN** after the next start the puzzle's mark is `f`

#### Scenario: Retry does not repair the mark

- **WHEN** the user fails a puzzle, taps `Try again` and solves it
- **THEN** the mark stays `f`, and the status is `Solved!`

#### Scenario: Shown again later

- **WHEN** a failed puzzle is shown again by `Next puzzle` and solved with no wrong move
- **THEN** its mark becomes `s` and the failed count falls by one

#### Scenario: Left without trying

- **WHEN** the user taps `Back` before any move
- **THEN** the puzzle's mark is unchanged

#### Scenario: Progress cannot be written

- **WHEN** the progress file cannot be written
- **THEN** the status line shows `Your progress could not be saved.` and the puzzle goes on

#### Scenario: A damaged progress file

- **WHEN** `progress.json` is not valid, too large, has version 2, or an unknown field
- **THEN** it is renamed `progress.json.damaged` once, the counts start at zero, the notice is `Your puzzle progress could not be read. Started again.`, and nothing panics

### Requirement: Puzzles work on the screen and on the Chessnut Air

Puzzles SHALL work fully by touch and on a connected Chessnut Air: the board is compared with the puzzle's position, a board move is judged after 5 stable reports and 700 ms, and the opponent's reply is lit. A board that is missing, unplugged or shows another position SHALL change neither the puzzle nor the saved game.

#### Scenario: A move on the board

- **WHEN** the board is connected and the user plays the correct move and holds it for 0.7 s
- **THEN** the status is `Correct. Keep going.` and the reply is lit on the board

#### Scenario: A wrong move on the board

- **WHEN** the user makes a wrong puzzle move on the board
- **THEN** the puzzle is back at the position before it, the board shows a mismatch with the text above, a move made on the screen is still accepted, and the mark is `f`

#### Scenario: The board is unplugged

- **WHEN** the board is unplugged during a puzzle
- **THEN** the puzzle goes on by touch and nothing in the saved game changes

#### Scenario: Back from a puzzle

- **WHEN** the user taps `Back` and the board shows the puzzle's last position
- **THEN** the board is compared with the saved game, not the puzzle, and the saved game is not changed

### Requirement: The screens fit the tablet and the finger

The `Puzzles` screen and the puzzle screen SHALL fit 1404×1872 without scrolling or overlap, every button SHALL be at least 120 px wide and 100 px tall, the chosen option of each group SHALL be white on black, and a tap SHALL redraw only what changes. The puzzle screen SHALL have the board at 1404 px, and `Hint`, `Try again`, `Next puzzle` and `Flip board` in one row.

#### Scenario: Layout of `Puzzles`

- **WHEN** `Puzzles` is rendered at 1404×1872 with a match, with none, and with the bundled file unavailable
- **THEN** all parts are visible, nothing overlaps, no text is cut off, and nothing moves between the three

#### Scenario: Layout of a puzzle

- **WHEN** a puzzle is rendered with a long status text and the longest theme line
- **THEN** the board, the button row, the info line and `Back` are visible, nothing overlaps and no text is cut off

#### Scenario: A hint redraws little

- **WHEN** the user taps `Hint`
- **THEN** only the marked squares and the status line are redrawn, not the whole board
