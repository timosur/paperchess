## ADDED Requirements

### Requirement: The menu opens the list of recent games

The menu SHALL have a `Recent games` button, shown with and without a saved game, that names the number of archived games (`12 games`, `1 game`, `No games yet`) and opens the list of `game-archive`. It SHALL be at least 120 px wide and 100 px tall, and the menu SHALL still fit 1404×1872 without scrolling or overlap. Before the first state it SHALL do nothing.

#### Scenario: Button with games

- **WHEN** 12 games are archived and the menu is shown
- **THEN** `Recent games` and `12 games` are shown, and tapping it opens the list

#### Scenario: No games

- **WHEN** nothing is archived
- **THEN** the button reads `Recent games` and `No games yet`, and tapping it shows `No games yet.`

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** tapping `Recent games` sends nothing

#### Scenario: Layout with the new button

- **WHEN** the menu is rendered at 1404×1872 with a game in progress and with none
- **THEN** all its parts are visible, nothing overlaps, no text is cut off, and no part moves between the two

## MODIFIED Requirements

### Requirement: A new game is started from the menu

Under `New game against Stockfish` the menu SHALL offer `White`, `Black` and `Random`, the strengths `1320`, `1500`, `1800`, `2100`, `2500` and `Max`, and `Start`. One colour and one strength SHALL always be chosen. `Start` SHALL begin the game with them and show the game screen. A game in progress that is replaced SHALL be kept in the archive as `Not finished` (`game-archive`).

#### Scenario: Start a game

- **WHEN** the user chooses `Black` and `2100` and taps `Start`, with no game in progress
- **THEN** a game against Stockfish at `2100` begins with the user as Black, and the game screen is shown

#### Scenario: The weakest and the strongest

- **WHEN** the user chooses `1320` and taps `Start`, and later chooses `Max` and taps `Start`
- **THEN** the games begin at those strengths and the header names `1320` and `Max`

#### Scenario: Random colour

- **WHEN** the user chooses `Random` and taps `Start`
- **THEN** the game begins with the user as White or Black, both of which occur over many games, and the header names the colour

#### Scenario: Start while a game is in progress

- **WHEN** a game is in progress and the user taps `Start`
- **THEN** a dialog asks `Start a new game? The current game goes to Recent games.` with `New game` and `Cancel`, and the saved game changes only on `New game`

#### Scenario: The replaced game is in the list

- **WHEN** the user confirms `New game` over a game with 12 moves
- **THEN** `Recent games` lists that game as `Not finished`
