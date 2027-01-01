# start-menu Specification

## Purpose

The first screen of the app: it says which game is saved, lets the user choose between the screen and the Chessnut Air, and starts a new game, so that the user always knows what they are playing.

## Requirements

### Requirement: The app opens on the menu

Every start of the app SHALL show the menu, whether or not a game is saved. The backend SHALL decide which screen is shown, and the frontend SHALL show the menu for an unknown screen and before the first state arrives. Before the first state, no button of the menu SHALL do anything.

#### Scenario: Start with a game in progress

- **WHEN** the app starts with an unfinished saved game
- **THEN** the menu is shown, not the chess board, and the saved game is unchanged

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** the menu is shown with its buttons inactive, and tapping them sends nothing

#### Scenario: Unknown screen

- **WHEN** a state arrives whose `screen` is missing, not a text or unknown
- **THEN** the menu is shown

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

### Requirement: Screen or board is chosen in the menu

The menu SHALL offer `Screen` and `Chessnut Air` under `Play on`. `Screen` SHALL be chosen at every start. Tapping `Chessnut Air` SHALL connect the board at once, and tapping `Screen` SHALL disconnect it. The choice SHALL apply to a continued and to a new game, and a board that is not connected SHALL NOT keep the user from either.

#### Scenario: Start does not touch the USB port

- **WHEN** the app starts and the user has not tapped `Chessnut Air`
- **THEN** `Screen` is chosen and the USB port is in `gadget`

#### Scenario: The board connects

- **WHEN** the user taps `Chessnut Air` and the board answers
- **THEN** the button is chosen and reads `Chessnut Air` and `Connecting…`, then `Chessnut Air` and `Connected`

#### Scenario: The board is not found

- **WHEN** the user taps `Chessnut Air` and no board answers in time
- **THEN** `Screen` is chosen again, the menu shows `Board not found. Check the cable. Touch play works.`, the port is in `gadget`, and `Continue` and `Start` work

#### Scenario: The USB port cannot be switched

- **WHEN** the user taps `Chessnut Air` and the port cannot be switched
- **THEN** `Screen` stays chosen and the menu shows `The USB port could not be switched.`

#### Scenario: Back to the screen

- **WHEN** a board is connected and the user taps `Screen`
- **THEN** the board is disconnected and the port is in `gadget`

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

### Requirement: The menu can be opened during a game

The game screen SHALL have a `Menu` button that shows the menu without a question. The game SHALL stay as it is, a pending reply of Stockfish SHALL still be played and saved, and a connected board SHALL stay connected.

#### Scenario: To the menu and back

- **WHEN** the user taps `Menu` during a game and then `Continue`
- **THEN** the same position, move list, turn and board orientation are shown

#### Scenario: Stockfish replies while the menu is open

- **WHEN** the user taps `Menu` while Stockfish is thinking
- **THEN** the reply is played and saved, the menu stays open, and `Continue` shows the game with the reply

#### Scenario: The app is closed in the menu

- **WHEN** the app is closed, or the tablet sleeps, while the menu is open
- **THEN** the saved game is unchanged and the USB port follows the same rules as during a game

#### Scenario: The engine stops while the menu is open

- **WHEN** the engine crashes while the menu is open
- **THEN** the menu keeps working, and `Continue` shows the game with `Stockfish stopped.` and `Restart engine`

### Requirement: The menu fits the screen and the finger

The menu SHALL fit 1404×1872 without scrolling or overlap, every button SHALL be at least 120 px wide and 100 px tall, and the chosen option of each group SHALL be drawn white on black. A tap on an option SHALL redraw only the buttons that change.

#### Scenario: Layout

- **WHEN** the menu is rendered at 1404×1872 with a game in progress and with none
- **THEN** all its parts are visible, nothing overlaps, no text is cut off, and no part moves between the two

### Requirement: The menu says what the numbers are

Under the strength buttons the menu SHALL show the line `Stockfish's own Elo scale — not a Lichess rating.`, always, so that nothing moves.

#### Scenario: The note is shown

- **WHEN** the menu is rendered, with a game in progress and with none
- **THEN** the line is visible below the strength buttons, does not overlap `Start`, and is not cut off

### Requirement: Six strength buttons fit the row

The six strength buttons SHALL be in one row within 1404 px, each at least 120 px wide and 100 px tall.

#### Scenario: Layout of the row

- **WHEN** the menu is rendered at 1404×1872
- **THEN** the six buttons do not overlap, no label is cut off, and exactly the chosen one is white on black

### Requirement: The menu leads to the opening catalogue

The menu SHALL show the button `Openings` (1260×140 px) below the new game against Stockfish, and below `Play on Lichess` where that button exists. It SHALL open the list of the opening catalogue without a question, also while a game is in progress, and that game SHALL stay saved as it is.

#### Scenario: The Openings button

- **WHEN** the menu is rendered at 1404×1872 and the user taps `Openings`
- **THEN** the button overlaps nothing, no other part of the menu has moved, and the opening list is shown

#### Scenario: A game in progress

- **WHEN** a game is in progress and the user taps `Openings`
- **THEN** no dialog is shown, the list is shown, and the saved game is unchanged

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** `Openings` is inactive, and tapping it sends nothing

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

### Requirement: The menu opens the puzzles

The menu SHALL have a `Puzzles` button that opens the `Puzzles` screen of `local-puzzles` and shows the counts of solved and failed puzzles (`Solved 41 · Failed 7`, or `Not tried yet`). It SHALL be at least 120×100 px, SHALL do nothing before the first state, and SHALL be inactive while a Lichess seek, game or puzzle is open.

#### Scenario: Button with counts

- **WHEN** 41 puzzles are marked solved and 7 failed and the menu is shown
- **THEN** `Puzzles` and `Solved 41 · Failed 7` are shown, and tapping it opens `Puzzles`

#### Scenario: Not tried

- **WHEN** no puzzle is marked
- **THEN** the button reads `Puzzles` and `Not tried yet`

#### Scenario: Before the first state

- **WHEN** the frontend is loaded and no state has arrived
- **THEN** tapping `Puzzles` sends nothing

#### Scenario: A Lichess game is open

- **WHEN** a Lichess game is open
- **THEN** the button is inactive and the notice reads `Puzzles are not available while a Lichess game is open.`

#### Scenario: Layout with the new button

- **WHEN** the menu is rendered at 1404×1872 with a game in progress and with none, together with `Recent games` of `game-archive` and `Play on Lichess` of `lichess-play`
- **THEN** all its parts are visible, nothing overlaps, no text is cut off, and no part moves between the two

### Requirement: The menu opens the export

The start menu SHALL have an `Export` button, shown when a game exists, that opens the export screen for that game without changing it. It SHALL fit the menu's layout rules without moving other parts.

#### Scenario: A game exists

- **WHEN** the menu is shown with a saved game
- **THEN** `Export` is shown at least 120 px wide and 100 px tall, and tapping it opens the export screen

#### Scenario: No game

- **WHEN** no game was ever played
- **THEN** `Export` is not shown and nothing else in the menu moves
