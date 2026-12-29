# Spec Delta

## Purpose

Lichess play keeps its own small state file and never changes the offline saved game.

## ADDED Requirements

### Requirement: A Lichess game never changes the offline save

The files `save`, `save.prev`, `save.tmp` and `save.damaged` SHALL NOT be read for, or written by, any Lichess function. Lichess state SHALL live in `lichess.json`, written through a temporary file, `fsync` and rename. `shutdown()` and the final save SHALL write the offline save only in offline mode and only when the offline game changed since its last successful save.

#### Scenario: Offline game and a Lichess game

- **WHEN** the user plays offline moves, then a whole Lichess game, then returns to offline play
- **THEN** the bytes and modification times of `save` and `save.prev` are unchanged by the Lichess game, and the offline game continues from the same position

#### Scenario: A move in a Lichess game saves nothing offline

- **WHEN** a move is made in a Lichess game
- **THEN** no offline save is written

#### Scenario: Closing the app during a Lichess game

- **WHEN** the socket closes, or SIGTERM arrives, while a Lichess game, seek or puzzle is open
- **THEN** the `save` and `save.prev` files are byte- and mtime-identical to before, `gadget` is written, and `lichess.json` is left as it was

#### Scenario: A failed offline save is still retried

- **WHEN** the last offline save failed and the app is closed in offline mode
- **THEN** the final save is attempted as before

### Requirement: The Lichess marker keeps a running game findable

`lichess.json` SHALL hold the phase (`seeking` before the seek request is sent, `game` from the start of the game), the time control, `rated` and `startedAt`, `lockedFor` and `seenAt` (and the game id), be deleted when the seek or game or its lock ends, and be read strictly (at most 4 KiB, known fields, an 8-character game id); anything else is no marker.

#### Scenario: The marker follows the game

- **WHEN** a seek starts, matches, and the game ends
- **THEN** `lichess.json` holds `seeking` first, then `game` with the id, the time control, `rated` and `startedAt`, and is gone after the final `gameState`

#### Scenario: A damaged marker

- **WHEN** `lichess.json` is truncated, not JSON, 10 KiB, or has a game id of `../../x`
- **THEN** the app starts as if there were none, shows the offline game, and does not panic

#### Scenario: A crash while writing the marker

- **WHEN** the backend is killed between writing `lichess.json.tmp` and the rename
- **THEN** the old marker (or none) is read, and the temporary file is overwritten by the next write

#### Scenario: A lock that has ended

- **WHEN** the marker's `lockedFor` has reached its limit and the deadline check cannot confirm the game is running
- **THEN** the marker is deleted and the offline save and the engine behave as without a marker
