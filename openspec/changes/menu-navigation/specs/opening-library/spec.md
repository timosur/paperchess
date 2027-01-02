## MODIFIED Requirements

### Requirement: The menu opens the list, by side

The `Openings` button of Practice SHALL show the list screen with the title `Openings`, the two buttons `For White` and `For Black`, the entries of the chosen side as rows with the name and the ECO code, and the Back button. `For White` SHALL be chosen when the list is first opened, and the choice SHALL be kept while the app runs. A tap on a side button SHALL change only the two buttons and the list area.

#### Scenario: Open the list

- **WHEN** the user taps `Openings` on Practice
- **THEN** the list screen shows the entries for White, `For White` white on black, and no connection is opened and no file is written

#### Scenario: Switch side

- **WHEN** the user taps `For Black`
- **THEN** the entries for Black are shown, `For Black` is white on black, only the two buttons and the list area are marked for redraw, and going to a detail and back keeps `For Black`

#### Scenario: Back to the menu

- **WHEN** the user taps `Back` on the list
- **THEN** Practice is shown, and the saved game is unchanged

#### Scenario: A bad command

- **WHEN** the command `openingsSide` arrives with a value other than `white` or `black`, or `openOpening` with an unknown or malformed id
- **THEN** nothing changes and nothing panics

### Requirement: An opening is shown on a board and stepped through

Tapping a row SHALL show the detail screen: name, ECO code and side, a board with the starting position (White at the bottom for an opening for White, Black for one for Black), the line as text, `Previous`, `Next` and `Start`, the idea text and the Back button. A tap on a square SHALL do nothing.

#### Scenario: Open an opening

- **WHEN** the user taps the row `Italian Game`
- **THEN** the starting position is shown with White at the bottom, the header reads `Italian Game` and `C50 · For White`, the line text reads `Start position`, `Previous` and `Start` are grey, and the idea text is shown

### Requirement: Stepping plays the line on the board

`Next` SHALL play the next move of the line and `Previous` take one back, the last move SHALL be marked, and the current move SHALL be white on black in the line text. `Start` SHALL show the starting position. A button that cannot step SHALL be drawn grey and do nothing.

#### Scenario: Step forward and back

- **WHEN** the user taps `Next` three times and then `Previous` once
- **THEN** the board shows the position after two half-moves of the line, the second move is marked, and the line text marks the second move

#### Scenario: Only what changed is redrawn

- **WHEN** the user taps `Next` for a quiet move
- **THEN** exactly the two squares of the move, the two squares that carried the mark before, the line text and the three step buttons are marked for redraw, and no other part is

#### Scenario: The end of the line

- **WHEN** the user steps to the last move
- **THEN** the line text ends with `· End of the line`, `Next` is grey and a tap on it changes nothing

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

- **WHEN** the user taps `Back` on the detail screen
- **THEN** the list screen is shown with the same side chosen
### Requirement: The screens fit 1404×1872 and the finger

The list and the detail screens SHALL fit 1404×1872 without scrolling or overlap. Every button SHALL be at least 120 px wide and 100 px tall, and every list row at least 100 px tall. The idea text SHALL be shown whole, in at most five lines, with no part cut off.

#### Scenario: List layout

- **WHEN** the list is rendered at 1404×1872 with 14 entries
- **THEN** all rows and buttons are visible, nothing overlaps, and the longest name is not cut off

#### Scenario: Detail layout

- **WHEN** the detail is rendered at 1404×1872 for the opening with the longest line and the longest text
- **THEN** header, board, line text, buttons, idea text and `Back` are visible and do not overlap, and no text is cut off
