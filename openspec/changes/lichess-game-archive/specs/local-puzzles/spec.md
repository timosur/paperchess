## ADDED Requirements

### Requirement: Mistakes in a Lichess game become puzzles the same way

After a complete analysis of a stored Lichess game the app SHALL make puzzles from the user's mistakes with the rules of `Mistakes from analysed games become puzzles`, and only while no Lichess game, seek or puzzle is open and no lock marker exists. A puzzle from such a game SHALL hold the FEN, moves, game id and ply as any other, and no name, rating or Lichess game id.

#### Scenario: A blunder in a Lichess game

- **WHEN** a Lichess game is analysed after `Done` and has a blunder with an only move
- **THEN** one puzzle is stored, the notice reads `1 puzzle from this game.`, and it appears under `My mistakes`

> After `menu-navigation`: after leaving the game with `Back`.

#### Scenario: Not while a Lichess game is open

- **WHEN** a Lichess game is open and the analysis of an older Lichess game is complete
- **THEN** no engine process starts for puzzle making and no puzzle is made

#### Scenario: A Lichess game starts while puzzles are being made

- **WHEN** puzzle making runs and a game marker appears
- **THEN** it stops, the puzzles already made are kept, the game is not marked as processed, and the engine is gone before the game goes on

#### Scenario: No name in the puzzle file

- **WHEN** puzzles were made from a game against `Bob`
- **THEN** `puzzles/mine.json` contains neither `Bob` nor the Lichess game id

#### Scenario: The game leaves the archive

- **WHEN** the Lichess game is removed by the 50-game limit
- **THEN** its puzzles stay
