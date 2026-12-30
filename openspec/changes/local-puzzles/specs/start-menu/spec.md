# Spec Delta

## ADDED Requirements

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
