# Spec Delta

## MODIFIED Requirements

### Requirement: The menu describes the saved game

While a game is in progress the menu SHALL show a `Continue` button that names the opponent, the strength, the user's colour and the move number. For a finished game it SHALL read `Look at the last game` with the result. Without a move played and with no engine move pending, no such button SHALL be shown.

#### Scenario: Continue

- **WHEN** the saved game is against Stockfish at `1800`, the user plays White, and 26 half-moves were played
- **THEN** the button reads `Continue` and `Stockfish · 1800 · You play White · Move 14`, and tapping it shows the game screen with that game

#### Scenario: A finished game

- **WHEN** the saved game was resigned
- **THEN** the button reads `Look at the last game` and `You resigned — Stockfish wins.`, and tapping it shows the final position without the game-over panel

#### Scenario: First start

- **WHEN** the app starts with no saved game
- **THEN** neither `Continue` nor `Look at the last game` is shown, and no message is shown

#### Scenario: Damaged save

- **WHEN** the saved game could not be read at start
- **THEN** the menu shows `The saved game could not be read. Started the previous save.` or `The saved game could not be read. Started a new game.`

### Requirement: A new game is started from the menu

Under `New game against Stockfish` the menu SHALL offer `White`, `Black` and `Random`, the strengths `Under 1320`, `1500`, `1800`, `2100`, `2500` and `Max`, and `Start`. One colour and one strength SHALL always be chosen. `Start` SHALL begin the game with them and show the game screen.

#### Scenario: Start a game

- **WHEN** the user chooses `Black` and `2100` and taps `Start`, with no game in progress
- **THEN** a game against Stockfish at `2100` begins with the user as Black, and the game screen is shown

#### Scenario: The weakest and the strongest

- **WHEN** the user chooses `Under 1320` and taps `Start`, and later chooses `Max` and taps `Start`
- **THEN** the games begin at those strengths and the header names `Under 1320` and `Max`

#### Scenario: Random colour

- **WHEN** the user chooses `Random` and taps `Start`
- **THEN** the game begins with the user as White or Black, both of which occur over many games, and the header names the colour

#### Scenario: Start while a game is in progress

- **WHEN** a game is in progress and the user taps `Start`
- **THEN** a dialog asks `Start a new game? The current game will be lost.` with `New game` and `Cancel`, and the saved game changes only on `New game`

### Requirement: The last game's choices are preselected

When the menu opens, the colour and the strength of the current game SHALL be chosen; at the first start these are White and `1800`. A state that arrives while the menu is open SHALL NOT change what the user has chosen since. A strength in the state that is not one of the six SHALL show `1800` as chosen.

#### Scenario: Preselected choices

- **WHEN** the last game was as Black at `1500` and the menu opens
- **THEN** `Black` and `1500` are chosen, and `Start` can be tapped at once

#### Scenario: A state arrives while choosing

- **WHEN** the user has chosen `Random` and `Max` and Stockfish's reply in the saved game arrives
- **THEN** `Random` and `Max` are still chosen

#### Scenario: A game from a save of an older version of the app

- **WHEN** the saved game was started at `Strong` by an earlier version and the menu opens
- **THEN** `2100` is chosen and `Continue` reads `Stockfish · 2100 · You play White · Move 14` for that game

## ADDED Requirements

### Requirement: The menu says what the numbers are

Under the strength buttons the menu SHALL show the line `Stockfish's own Elo scale — not a Lichess rating.`, always, so that nothing moves.

#### Scenario: The note is shown

- **WHEN** the menu is rendered, with a game in progress and with none
- **THEN** the line is visible below the strength buttons, does not overlap `Start`, and is not cut off

### Requirement: Six strength buttons fit the row

The six strength buttons SHALL be in one row within 1404 px, each at least 120 px wide and 100 px tall, with `Under 1320` on two lines.

#### Scenario: Layout of the row

- **WHEN** the menu is rendered at 1404×1872
- **THEN** the six buttons do not overlap, no label is cut off, and exactly the chosen one is white on black
