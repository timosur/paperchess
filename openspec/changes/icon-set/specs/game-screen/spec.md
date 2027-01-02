# Delta: game-screen

## ADDED Requirements

### Requirement: Button rows have integer widths that fill the row

The game screen's button row, the step row, the marks row and the Lichess game screen's row SHALL split x 24–1380 (1356 px, 12 px gaps) into integer widths via one function in `GameGeometry.js`: every button gets `floor(w)` and the first `remainder` buttons 1 px more, so widths plus gaps fill 1356 px exactly, for 4 to 8 buttons.

#### Scenario: Four to eight buttons fill the row

- **WHEN** a button row is rendered with 4 to 8 visible buttons
- **THEN** every button's x and width is an integer and the last button ends at x 1380 (four buttons 330 each, five buttons 262, 262, 262, 261, 261, six buttons 216 each, seven buttons 184, 184, 184, 183, 183, 183, 183, eight buttons 159 each), all 152 px tall, and no label is cut off

### Requirement: One border width of 3 px

Every border that is not a board mark SHALL be 3 px: buttons (also inactive, grey `#909090` on `#e8e8e8`), list rows, dialogs, the game-over panel, the promotion picker, the clock box, the eval bar, the export area and the avatar frame. The board's marks stay as they are (selected 10, last move 5, check 8, hint 12, unselected 1).

#### Scenario: Borders are 3 px

- **WHEN** a `ScreenButton`, a dialog, the game-over panel, the promotion picker or a Recent row is rendered
- **THEN** its border width is 3 px, and an inactive button keeps grey `#909090` on `#e8e8e8` with the same 3 px

### Requirement: Icons and outlines sit on whole pixels

The icon in a `ScreenButton` SHALL be centred with `Math.round((width - iconWidth) / 2)`; the move outline in `MoveList` and the eval bar's fill, right edge and number box SHALL `Math.round` every x and width.

#### Scenario: Centred icon and rounded outline

- **WHEN** a button with an icon, the move list with a current move and the eval bar are rendered
- **THEN** the icon's x, the outline's x and width, and the eval bar's fill width and number box x are integers
