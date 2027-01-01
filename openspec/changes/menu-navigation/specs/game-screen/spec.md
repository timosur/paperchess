## ADDED Requirements

### Requirement: The game screen is laid out under the header

The game screen SHALL be laid out at 1404×1872 in six regions under the header, whose status and notice lines are in the header. The button row SHALL hold no `Menu` button, and its buttons SHALL share x 24–1380 equally with a gap of 12 px. `Back` SHALL leave the look at earlier moves and show the running game; there SHALL be no `Close` button.

#### Scenario: The regions

- **WHEN** the game is rendered at 1404×1872
- **THEN** the header is y 0–148 (status line y 6–92 and notice line y 96–140 in x 248–1380), the top bar y 148–244, the board y 244–1524, the bottom bar y 1524–1620, the strip (the move list) y 1620–1720 and the button row y 1720–1872, they add up to 1872, the board is 1280 px with squares of 160 px, and nothing overlaps

#### Scenario: Three to five buttons

- **WHEN** the game is shown with `Take back`, `Resign` and `Flip board`, then also with `Connect board`, then also with `Restart engine`
- **THEN** the buttons are 444, 330 and 261 px wide, all 152 px tall, and no label is cut off

#### Scenario: The longest status texts

- **WHEN** the status line shows the mismatch text with eight squares, with two notices, and a 40-character name is in a bar
- **THEN** the status line shrinks to at most 34 px and is then elided, and nothing overlaps the header's Back button

#### Scenario: Back in the game

- **WHEN** the user taps `Back` in the game
- **THEN** Play is shown and the game is unchanged

#### Scenario: Back while looking at earlier moves

- **WHEN** the user taps `Moves`, steps back twice and taps `Back`
- **THEN** the running game is shown at the latest position with its buttons, and the game screen, not Play, is shown

## MODIFIED Requirements

### Requirement: A finished game offers what comes next

When a game ends while the game screen is shown, a panel SHALL show the result with `Rematch`, `Look at the board` and, where there is something to export, `Export`. The panel SHALL cover the board only, not the Back button, and Back SHALL lead to Play. `Rematch` SHALL start a game with the same colour and strength without a question. `Look at the board` SHALL close the panel for this game.

#### Scenario: Rematch

- **WHEN** the user lost as White at `1500` and taps `Rematch`
- **THEN** a new game as White at `1500` begins and the panel is gone

#### Scenario: Look at the board

- **WHEN** the user taps `Look at the board`
- **THEN** the final position and the move list are visible, and the panel does not come back with later states of this game

#### Scenario: Back from the panel

- **WHEN** the game ended by checkmate and the user taps `Back`
- **THEN** Play is shown with `Look at the last game` and `Checkmate — Stockfish wins.`, and the game is unchanged

#### Scenario: Taking back a finished game

- **WHEN** the user closes the panel after a checkmate, takes back, and the game ends again
- **THEN** the panel is shown again

#### Scenario: The game ends while the menu is open

- **WHEN** Stockfish gives checkmate while Play is open
- **THEN** no panel is shown, and Play shows `Look at the last game` with `Checkmate — Stockfish wins.`

#### Scenario: The last move could not be saved

- **WHEN** the game ends and saving it fails
- **THEN** the panel shows the result, and the notice line `The game could not be saved. Play continues.` stays visible
