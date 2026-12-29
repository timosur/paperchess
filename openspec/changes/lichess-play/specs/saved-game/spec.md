# Spec Delta

## Purpose

Lichess play keeps its own small state file and never changes the offline saved game.

## ADDED Requirements

### Requirement: A Lichess game never changes the offline save

The files `save`, `save.prev`, `save.tmp` and `save.damaged` SHALL NOT be read for, or written by, any Lichess
function. Lichess state SHALL live in `lichess.json`, written through a temporary file, `fsync` and rename.

#### Scenario: Offline game and a Lichess game

- **WHEN** the user plays offline moves, then a whole Lichess game, then returns to offline play
- **THEN** the bytes and modification times of `save` and `save.prev` are unchanged by the Lichess game, and the offline game continues from the same position

#### Scenario: A move in a Lichess game saves nothing offline

- **WHEN** a move is made in a Lichess game
- **THEN** no offline save is written

### Requirement: The Lichess marker keeps a running game findable

`lichess.json` SHALL hold `{"version":1,"phase":"seeking","time":<n>,"increment":<n>}` before the seek request is sent and
`{"version":1,"phase":"game","gameId":"<id>"}` from the moment the game starts. It SHALL be deleted when a seek is cancelled or ends, and when a game ends. It SHALL be read strictly: at most 4 KiB, known fields only, a game id of 8 letters or digits; anything else
is no marker.

#### Scenario: The marker follows the game

- **WHEN** a seek starts, matches, and the game ends
- **THEN** `lichess.json` holds `seeking` first, then `game` with the id, and is gone after the final `gameState`

#### Scenario: A damaged marker

- **WHEN** `lichess.json` is truncated, not JSON, 10 KiB, or has a game id of `../../x`
- **THEN** the app starts as if there were none, shows the offline game, and does not panic

#### Scenario: A crash while writing the marker

- **WHEN** the backend is killed between writing `lichess.json.tmp` and the rename
- **THEN** the old marker (or none) is read, and the temporary file is overwritten by the next write
