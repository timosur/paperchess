# opening-library Specification

## Purpose

An offline catalogue of important chess openings for White and for Black, to read on the tablet: name, ECO code, the main line on a board with stepping, and a short text on the idea.

## Requirements

### Requirement: The catalogue is curated and checked

The app SHALL contain a catalogue of at least 1 and at most 14 openings per side, "for White" and "for Black", compiled into the backend. Each entry SHALL have a unique `id`, a `side`, a `name`, an ECO code, a main line of 1 to 24 half-moves in SAN from the starting position, and a text on the idea of 40 to 300 characters. Every move of every line SHALL be legal in turn. A test SHALL check all of this on the real data and SHALL reject each kind of broken entry.

#### Scenario: The data is valid

- **WHEN** the compiled data is loaded in the test
- **THEN** every entry passes: `id` unique and made of `a-z`, `0-9` and `-`, `side` white or black, ECO matching `[A-E][0-9][0-9]`, name unique, every move legal, the line 1 to 24 half-moves, the text 40 to 300 characters without an address or a line break, and no more than 14 entries per side

#### Scenario: A broken entry is rejected

- **WHEN** the loader is given an entry with an illegal move, a duplicate `id`, an ECO code `Z99`, a text of 301 characters, a side `green` or a line of 25 half-moves
- **THEN** each is rejected with its own message, and the entry is not in the list

#### Scenario: The data file is damaged

- **WHEN** the loader is given text that is not JSON, or JSON of the wrong shape
- **THEN** the list is empty, the app does not panic, and the list screen shows `No openings could be loaded.`

#### Scenario: Credit and origin

- **WHEN** the repository is checked
- **THEN** `THIRD_PARTY.md` names the dataset, its address, the commit the lines were taken from and its licence, and states that the texts were written for this project

### Requirement: The menu opens the list, by side

The `Openings` button of the menu SHALL show the list screen with the title `Openings`, the two buttons `For White` and `For Black`, the entries of the chosen side as rows with the name and the ECO code, and `Back to menu`. `For White` SHALL be chosen when the list is first opened, and the choice SHALL be kept while the app runs. A tap on a side button SHALL change only the two buttons and the list area.

#### Scenario: Open the list

- **WHEN** the user taps `Openings` in the menu
- **THEN** the list screen shows the entries for White, `For White` white on black, and no connection is opened and no file is written

#### Scenario: Switch side

- **WHEN** the user taps `For Black`
- **THEN** the entries for Black are shown, `For Black` is white on black, only the two buttons and the list area are marked for redraw, and going to a detail and back keeps `For Black`

#### Scenario: Back to the menu

- **WHEN** the user taps `Back to menu`
- **THEN** the menu is shown, and the saved game is unchanged

#### Scenario: A bad command

- **WHEN** the command `openingsSide` arrives with a value other than `white` or `black`, or `openOpening` with an unknown or malformed id
- **THEN** nothing changes and nothing panics

### Requirement: An opening is shown on a board and stepped through

Tapping a row SHALL show the detail screen: name, ECO code and side, a board with the starting position (White at the bottom for an opening for White, Black for one for Black), the line as text, `Back`, `Forward` and `Start`, the idea text and `Back to list`. A tap on a square SHALL do nothing.

#### Scenario: Open an opening

- **WHEN** the user taps the row `Italian Game`
- **THEN** the starting position is shown with White at the bottom, the header reads `Italian Game` and `C50 · For White`, the line text reads `Start position`, `Back` and `Start` are grey, and the idea text is shown

### Requirement: Stepping plays the line on the board

`Forward` SHALL play the next move of the line and `Back` take one back, the last move SHALL be marked, and the current move SHALL be white on black in the line text. `Start` SHALL show the starting position. A button that cannot step SHALL be drawn grey and do nothing.

#### Scenario: Step forward and back

- **WHEN** the user taps `Forward` three times and then `Back` once
- **THEN** the board shows the position after two half-moves of the line, the second move is marked, and the line text marks the second move

#### Scenario: Only what changed is redrawn

- **WHEN** the user taps `Forward` for a quiet move
- **THEN** exactly the two squares of the move, the two squares that carried the mark before, the line text and the three step buttons are marked for redraw, and no other part is

#### Scenario: The end of the line

- **WHEN** the user steps to the last move
- **THEN** the line text ends with `· End of the line`, `Forward` is grey and a tap on it changes nothing

#### Scenario: Start

- **WHEN** the user is at the third half-move and taps `Start`
- **THEN** the starting position is shown with no mark

#### Scenario: An opening for Black

- **WHEN** the user opens a row of `For Black`
- **THEN** the board has Black at the bottom and the header reads `· For Black`

#### Scenario: A bad step

- **WHEN** the command `openingPly` arrives with a number below 0 or above the length of the line, or with a value that is not a whole number
- **THEN** a number out of range is set to the nearest end, any other value changes nothing, and nothing panics

#### Scenario: Back to the list

- **WHEN** the user taps `Back to list`
- **THEN** the list screen is shown with the same side chosen

### Requirement: The screens fit 1404×1872 and the finger

The list and the detail screens SHALL fit 1404×1872 without scrolling or overlap. Every button SHALL be at least 120 px wide and 100 px tall, and every list row at least 100 px tall. The idea text SHALL be shown whole, in at most five lines, with no part cut off.

#### Scenario: List layout

- **WHEN** the list is rendered at 1404×1872 with 14 entries
- **THEN** all rows and buttons are visible, nothing overlaps, and the longest name is not cut off

#### Scenario: Detail layout

- **WHEN** the detail is rendered at 1404×1872 for the opening with the longest line and the longest text
- **THEN** header, board, line text, buttons, idea text and `Back to list` are visible and do not overlap, and no text is cut off

### Requirement: The catalogue does not touch the game, the engine or the board

While a catalogue screen is open the saved game SHALL NOT change because of it, a pending reply of Stockfish SHALL still be played and saved, a connected board SHALL stay connected and its moves SHALL be ignored, and the screen SHALL need no network. The app SHALL start on the menu, not on a catalogue screen.

#### Scenario: Stockfish replies while the catalogue is open

- **WHEN** the user plays a move, taps `Openings` while Stockfish is thinking, and the reply arrives
- **THEN** the reply is played and saved, the catalogue stays open, and `Continue` shows the game with the reply

#### Scenario: Continue after the catalogue

- **WHEN** the user opens the catalogue from the menu, steps through an opening, returns to the menu and taps `Continue`
- **THEN** the same position, move list, turn and orientation as before are shown

#### Scenario: Board moves are ignored

- **WHEN** a connected board reports a move while a catalogue screen is open
- **THEN** the game does not change, and after `Continue` the usual mismatch rules apply

#### Scenario: The app is closed in the catalogue

- **WHEN** the app is closed, or the tablet sleeps, while a catalogue screen is open
- **THEN** the saved game is unchanged, the USB port follows the same rules as in the menu, and the next start shows the menu

#### Scenario: Offline

- **WHEN** the catalogue is used with no network
- **THEN** every screen works, and no socket is opened
