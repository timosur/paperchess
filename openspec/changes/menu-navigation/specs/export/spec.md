## MODIFIED Requirements


## MODIFIED Requirements

### Requirement: Export is possible from the places the user finds a game

The export screen SHALL open from `Export` on the Games and on the game-over panel, and from the archive viewer and the puzzle screen where they exist. It SHALL offer `Game as PDF`, `Game as PGN` and `Position as PDF`, fit 1404×1872 with buttons at least 140 px high, have a `Back` button at all times, and refresh only its result area. A running Lichess game, seek or puzzle SHALL not offer it.

#### Scenario: From the start menu

- **WHEN** a game exists and the user taps `Export` in the menu
- **THEN** the export screen opens with the subject line `Game against Stockfish · 1800 · Move 14` and the three buttons

#### Scenario: Back leaves everything as it was

- **WHEN** the user taps `Back` on the export screen, with or without an export done
- **THEN** the menu or panel it came from is shown and the game, the saved file and the board connection are unchanged

#### Scenario: The engine and the board

- **WHEN** the export screen is open during a game with Stockfish thinking
- **THEN** the reply is still played and saved, and no move is read from a connected board until the screen is closed and the board matches the game

#### Scenario: Not during a Lichess game

- **WHEN** a Lichess game is running
- **THEN** the `Export` button is not shown and the export commands are refused
