## ADDED Requirements

### Requirement: The menu opens the export

The start menu SHALL have an `Export` button, shown when a game exists, that opens the export screen for that game without changing it. It SHALL fit the menu's layout rules without moving other parts.

#### Scenario: A game exists

- **WHEN** the menu is shown with a saved game
- **THEN** `Export` is shown at least 120 px wide and 100 px tall, and tapping it opens the export screen

#### Scenario: No game

- **WHEN** no game was ever played
- **THEN** `Export` is not shown and nothing else in the menu moves
