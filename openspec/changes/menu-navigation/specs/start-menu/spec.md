## ADDED Requirements

### Requirement: The home screen has three groups

The home screen SHALL show three buttons, `Play`, `Practice` and `Games`, each 1260 × 300 px at x 72 (y 200, 540, 880), with an icon, the name and one line below it: the saved game for `Play` (or `New game or Lichess`), the puzzle progress for `Practice`, the number of games for `Games`. The notices of the menu SHALL appear in a line at y 60. The screen SHALL show no other button and no Back button, and no button SHALL move when a line changes.

#### Scenario: Three groups

- **WHEN** the app starts with no saved game
- **THEN** the home screen shows `Play` with `New game or Lichess`, `Practice` with `Not tried yet` and `Games` with `0 games`, nothing else, and no Back button

#### Scenario: A game in progress

- **WHEN** the saved game is against Stockfish at `1800`, the user plays White and 26 half-moves were played
- **THEN** `Play` shows `Stockfish · 1800 · You play White · Move 14`

#### Scenario: Nothing moves

- **WHEN** the home screen is rendered with a game, without a game, with a damaged save and with an unreadable archive
- **THEN** the three buttons are at the same places and none overlaps the notice line

#### Scenario: Before the first state

- **WHEN** no state has arrived
- **THEN** the three buttons are drawn inactive and tapping them sends nothing

### Requirement: Play holds the game, the board and Lichess

`Play` SHALL show in fixed slots `Continue` (or `Look at the last game`) at y 190, `Play on Lichess` at y 410, `Play on`, the new-game choices and `Start`, at the places the menu has today. The slot of `Continue` SHALL stay empty without a game. What `start-menu` says of `the menu` for these buttons SHALL apply to Play.

#### Scenario: Start a game from Play

- **WHEN** the user taps `Play`, chooses `Black` and `2100` and taps `Start`
- **THEN** a game against Stockfish at `2100` begins with the user as Black and the game screen is shown

#### Scenario: Continue

- **WHEN** the user taps `Play` and then `Continue`
- **THEN** the game screen shows the saved game

#### Scenario: Preselected choices

- **WHEN** the last game was as Black at `1500` and Play opens
- **THEN** `Black` and `1500` are chosen

#### Scenario: Lichess

- **WHEN** the user taps `Play on Lichess` on Play
- **THEN** the Lichess menu is shown

#### Scenario: Layout of Play

- **WHEN** Play is rendered at 1404×1872 with a game and without
- **THEN** nothing overlaps, no text is cut off, no part moves between the two, every button is at least 120 × 100 px, and the rectangle x 24–224 × y 1722–1872 holds only the Back button

### Requirement: Practice and Games hold the rest

`Practice` SHALL show `Puzzles` (1260 × 200 at y 190, with its progress line or its notice) and `Openings` (1260 × 200 at y 410). `Games` SHALL show `Recent games` (1260 × 200 at y 190, with its count line) and `Export` (1260 × 200 at y 410), which SHALL be drawn inactive, not hidden, when there is no game to export. Both SHALL show the Back button and no other exit.

#### Scenario: Practice

- **WHEN** the user taps `Practice`
- **THEN** `Puzzles` and `Openings` are shown, and tapping `Openings` shows the openings list and tapping `Puzzles` the puzzle choices

#### Scenario: Puzzles during a Lichess game

- **WHEN** a Lichess game is open
- **THEN** `Puzzles` on Practice is inactive and says `Puzzles are not available while a Lichess game is open.`

#### Scenario: Games

- **WHEN** the user taps `Games` with a game in progress
- **THEN** `Recent games` and `Export` are active, and tapping `Export` shows the export screen for the saved game

#### Scenario: Export without a game

- **WHEN** there is no game and the user taps `Games`
- **THEN** `Export` is drawn inactive at the same place, and tapping it sends nothing

#### Scenario: Layout

- **WHEN** Practice and Games are rendered at 1404×1872
- **THEN** every button is at least 120 × 100 px, nothing overlaps or is cut off, and Back is at x 24, y 1722

## MODIFIED Requirements

### Requirement: The menu can be opened during a game

The game screen SHALL have the Back button, which shows `Play` without a question. The game SHALL stay as it is, a pending reply of Stockfish SHALL still be played and saved, and a connected board SHALL stay connected.

#### Scenario: To the menu and back

- **WHEN** the user taps `Back` during a game and then `Continue`
- **THEN** the same position, move list, turn and board orientation are shown

#### Scenario: Stockfish replies while the menu is open

- **WHEN** the user taps `Back` while Stockfish is thinking
- **THEN** the reply is played and saved, Play stays open, and `Continue` shows the game with the reply

#### Scenario: The app is closed in the menu

- **WHEN** the app is closed, or the tablet sleeps, while Play or the home screen is open
- **THEN** the saved game is unchanged and the USB port follows the same rules as during a game

#### Scenario: The engine stops while the menu is open

- **WHEN** the engine crashes while Play is open
- **THEN** Play keeps working, and `Continue` shows the game with `Stockfish stopped.` and `Restart engine`
