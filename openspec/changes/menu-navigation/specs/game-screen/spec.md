## ADDED Requirements

### Requirement: The button row starts with the Back slot

The button row of the game SHALL leave x 24–224 to the Back button, and its other buttons SHALL share x 236–1380 equally with a gap of 12 px. The game SHALL have no `Menu` button. Looking at earlier moves SHALL have no `Close` button: `Back` SHALL leave it and show the running game.

#### Scenario: Three to five buttons beside Back

- **WHEN** the game is shown with `Take back`, `Resign` and `Flip board`, then also with `Connect board`, then also with `Restart engine`
- **THEN** the buttons are 373, 277 and 219 px wide, all 150 px tall, none overlaps Back, and no label is cut off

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
