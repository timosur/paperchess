## ADDED Requirements

### Requirement: A stored Lichess game is analysed only when no Lichess game is open

A stored game with source `lichess` SHALL be analysed like any other only while no Lichess game, seek or puzzle is open and no lock marker exists. A game that has just ended SHALL count as open until the user leaves it with `Done`. The engine SHALL NOT be started, and SHALL NOT run, in any other case.

#### Scenario: The game has just ended

- **WHEN** a Lichess game ended, the result is on the screen and `analyse` arrives for its entry
- **THEN** no engine process is started, no `go` is logged, and the notice reads `Analysis is not available while a Lichess game is open.`

#### Scenario: After Done

- **WHEN** the user taps `Done`, opens `Recent games`, opens that game and taps `Analyse`
- **THEN** it is analysed like an offline game, with `go depth 12 movetime 2000` for each position that is not decided

> After `menu-navigation`: `Back` (to New game) replaces `Done`; the game counts as open until it is left, as before.

#### Scenario: A Lichess game is found again during an analysis

- **WHEN** an analysis is running and a game marker appears (a seek was matched, or the game is adopted or resumed)
- **THEN** the analysis stops, the scored positions are saved, the engine process is gone before the game goes on, and no `go` is logged until the game and the marker have ended

#### Scenario: A seek starts during an analysis of a Lichess game

- **WHEN** the analysis of a stored Lichess game runs and a seek is started
- **THEN** the analysis stops as for any game and its result is kept

#### Scenario: An analysed game is shown without the engine

- **WHEN** a Lichess game that was analysed completely is opened while a Lichess game is open
- **THEN** the marks are shown and no engine is started

### Requirement: An analysis of a Lichess game holds no name and leaves with its entry

The analysis file of a Lichess game SHALL hold only the digest, the scores and the marks, as for any game, and SHALL be removed when its game leaves the archive.

#### Scenario: The analysis file has no name

- **WHEN** a Lichess game is analysed completely
- **THEN** `analysis/<id>.json` holds no opponent name and no Lichess game id

#### Scenario: The game leaves the archive

- **WHEN** the 51st game pushes a Lichess game out of the archive
- **THEN** its analysis file is removed at the next start, and a puzzle made from it stays

#### Scenario: A name edited in the entry

- **WHEN** only the opponent name in a game file changes
- **THEN** the analysis is still valid, because the digest covers the start position and the moves only
