## ADDED Requirements

### Requirement: The game-over panel offers export

The panel that opens when a game ends SHALL have an `Export` button beside `Rematch`, `Look at the board` and `Menu`. It SHALL open the export screen for the finished game, and `Back` there SHALL return to the panel.

#### Scenario: Export from the panel

- **WHEN** a game ends in checkmate and the user taps `Export`
- **THEN** the export screen opens for that game, and `Back` shows the panel again with the result

#### Scenario: Layout of the panel

- **WHEN** the panel is shown at 1404×1872
- **THEN** all four buttons are at least 120 px wide and 100 px tall and nothing overlaps
