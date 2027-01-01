## ADDED Requirements

### Requirement: The home screen has three groups

The home screen SHALL show three buttons, `Play`, `Practice` and `Games`, each 1260 × 300 px at x 72 (y 250, 590, 930), with an icon, the name and one line below it: the saved game for `Play` (or `New game`), the puzzle progress for `Practice`, the number of games for `Games`. The notices of the menu SHALL appear in a line at y 60. The screen SHALL show no other button and no Back button, and no button SHALL move when a line changes.

#### Scenario: Three groups

- **WHEN** the app starts with no saved game
- **THEN** the home screen shows `Play` with `New game`, `Practice` with `Not tried yet` and `Games` with `No games yet`, nothing else, and no Back button

#### Scenario: A game in progress

- **WHEN** the saved game is against Stockfish at `1800`, the user plays White and 26 half-moves were played
- **THEN** `Play` shows `Stockfish · 1800 · You play White · Move 14`

#### Scenario: Nothing moves

- **WHEN** the home screen is rendered with a game, without a game, with a damaged save and with an unreadable archive
- **THEN** the three buttons are at the same places and none overlaps the notice line

#### Scenario: Before the first state

- **WHEN** no state has arrived
- **THEN** the three buttons are drawn inactive and tapping them sends nothing

### Requirement: Play holds the saved game, New game and the board

`Play` SHALL show in fixed slots `Continue` (or `Look at the last game`) at y 240, `New game` at y 460 (1260 × 200, with the line `Stockfish or Lichess`), and `Play on` with `Screen` and `Chessnut Air` at y 710. The slot of `Continue` SHALL stay empty without a game. `Play` SHALL have no `Play on Lichess` button. What `start-menu` says of `the menu` for `Continue` and `Look at the last game`, `Screen` and `Chessnut Air` SHALL apply to Play.

#### Scenario: Continue

- **WHEN** the user taps `Play` and then `Continue`
- **THEN** the game screen shows the saved game

#### Scenario: New game

- **WHEN** the user taps `New game` on Play
- **THEN** the New game screen is shown with `Stockfish` chosen

#### Scenario: No Lichess entry outside New game

- **WHEN** the home screen, Play, Practice and Games are rendered
- **THEN** none of them has a button that reads `Play on Lichess` or leads to Lichess directly

#### Scenario: Layout of Play

- **WHEN** Play is rendered at 1404×1872 with a game and without
- **THEN** nothing overlaps, no text is cut off, no part moves between the two, every button is at least 120 × 100 px, and the header holds only the title and the Back button

### Requirement: New game chooses Stockfish or Lichess

The New game screen SHALL show the choice `Stockfish` or `Lichess` (620 × 140 each at y 236; `Stockfish` chosen when the screen opens) and under it one panel of 1260 px width in the same area for both (y 416–1076). The `Stockfish` panel SHALL hold `White`, `Black`, `Random`, the strengths `1320`, `1500`, `1800`, `2100`, `2500` and `Max`, the line `Stockfish's own Elo scale — not a Lichess rating.` and `Start`, with the choices of the last game preselected.

#### Scenario: Start a game from New game

- **WHEN** the user taps `New game`, chooses `Black` and `2100` and taps `Start`
- **THEN** a game against Stockfish at `2100` begins with the user as Black and the game screen is shown

#### Scenario: Preselected choices

- **WHEN** the last game was as Black at `1500` and New game opens
- **THEN** `Stockfish`, `Black` and `1500` are chosen

### Requirement: The Lichess panel sends nothing until the user acts

The `Lichess` panel SHALL hold the account line, one action (`Sign in to Lichess`, `Sign in again` or `Find a game`), a note and `Sign out`. Choosing `Lichess` SHALL send nothing to the network and write no file, except the name fetch that `lichess-play` makes for a signed-in user. The app SHALL work offline until the user signs in.

#### Scenario: Lichess, signed out

- **WHEN** the user has never signed in and taps `Lichess`
- **THEN** the panel shows `Not signed in. Needs Wi-Fi.`, the action `Sign in to Lichess`, `Sign out` inactive, no `Find a game`, and no network connection was opened and no file written

#### Scenario: Sign in from New game

- **WHEN** the user taps `Sign in to Lichess`
- **THEN** the sign-in screen is shown (`lichess-auth`), and after a successful sign-in New game is shown with `Lichess` chosen, `Signed in as <name>` and `Find a game`

#### Scenario: Lichess, signed in

- **WHEN** the user is signed in and taps `Lichess`
- **THEN** the panel shows `Signed in as <name>`, `Find a game` and `Sign out` active, and tapping `Find a game` shows the seek screen

#### Scenario: The sign-in has expired

- **WHEN** the stored token was refused by Lichess
- **THEN** the panel shows `Your sign-in has expired.` and `Sign in again` in place of `Find a game`

#### Scenario: The tablet is offline

- **WHEN** Wi-Fi is off and the user taps `Sign in to Lichess`
- **THEN** the sign-in screen shows its error and `Try again`, `Back` is active, and Stockfish and every other screen work as before

#### Scenario: Sign out

- **WHEN** the user is signed in and taps `Sign out`
- **THEN** the token is deleted, the panel shows `Not signed in. Needs Wi-Fi.` and `Sign in to Lichess`, and the saved game is unchanged

#### Scenario: Sign out is not possible during a game

- **WHEN** a seek request or a Lichess game is open
- **THEN** `Sign out` is inactive (and New game is not reachable while a game runs)

#### Scenario: Nothing moves

- **WHEN** New game is rendered with Stockfish and with Lichess chosen, signed in, signed out and expired
- **THEN** the opponent choice is at the same place, each panel fills the same area, no button overlaps another, and every button is at least 120 × 100 px

#### Scenario: A running Lichess game is continued by the resume

- **WHEN** the app starts with a running Lichess game (`lichess-play`)
- **THEN** the game screen is shown, Back is inactive, and `Continue` on Play still names the offline game

#### Scenario: The engine while choosing Lichess

- **WHEN** the user chooses `Lichess` while the saved game waits for a reply of Stockfish
- **THEN** the engine is not stopped, and it is stopped only when the seek screen is entered

### Requirement: Practice and Games hold the rest

`Practice` SHALL show `Puzzles` (1260 × 200 at y 240, with its progress line or its notice) and `Openings` (1260 × 200 at y 460). `Games` SHALL show `Recent games` (1260 × 200 at y 240, with its count line) and `Export` (1260 × 200 at y 460), which SHALL be drawn inactive, not hidden, when there is no game to export. Both SHALL show the Back button and no other exit.

#### Scenario: Practice

- **WHEN** the user taps `Practice`
- **THEN** `Puzzles` and `Openings` are shown, and tapping `Openings` shows the openings list and tapping `Puzzles` the puzzle choices

#### Scenario: Puzzles during a Lichess game

- **WHEN** a Lichess game is open
- **THEN** `Puzzles` on Practice is inactive and says `Puzzles are not available while a Lichess game is open.`

#### Scenario: Games

- **WHEN** the user taps `Games` with a game in progress
- **THEN** `Recent games` and `Export` are active, and tapping `Export` shows the export screen for the saved game

#### Scenario: Games from another source

- **WHEN** Recent games holds games that were not played against Stockfish (a later change)
- **THEN** `Games`, its count line, `Recent games`, `Export` and Back work as for any game, and nothing in the group says `Stockfish`

#### Scenario: Export without a game

- **WHEN** there is no game and the user taps `Games`
- **THEN** `Export` is drawn inactive at the same place, and tapping it sends nothing

#### Scenario: Layout

- **WHEN** Practice and Games are rendered at 1404×1872
- **THEN** every button is at least 120 × 100 px, nothing overlaps or is cut off, and Back is at x 24, y 4 in the header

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
