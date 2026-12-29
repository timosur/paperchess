# Spec Delta

## Purpose

The local engine is a feature of offline play. It never runs while a Lichess game, seek or puzzle is open.

## ADDED Requirements

### Requirement: No engine help in a Lichess game, seek or puzzle

The local engine process SHALL NOT run, and SHALL NOT be started, while the controller is in the seek, game or puzzle mode or while a locking `lichess.json` marker exists (its lock has not ended). Entering the seek or the puzzle screen SHALL stop a running engine. The offline game SHALL stay as it was, with its reply still pending, and the engine SHALL be asked again when the user is back in offline play or the lock has ended.

#### Scenario: The engine is stopped when a seek starts

- **WHEN** the engine is thinking in the offline game and the user starts a seek
- **THEN** the fake engine's pid file is gone and `/proc/<pid>` does not exist, no `go` is sent afterwards, and the offline save is unchanged

#### Scenario: The engine stays off for the whole game

- **WHEN** a Lichess game runs through a dropped stream, a restart of the controller with the marker present, and a `401`
- **THEN** the pid file never reappears and the `go` log never grows from the seek until `Done`

#### Scenario: The engine stays off after a restart with a running game

- **WHEN** the app starts with a saved offline game whose reply is pending and with a locking `lichess.json` present
- **THEN** the engine is not started, and the game screen shows `Resuming your Lichess game…`

#### Scenario: A puzzle

- **WHEN** the user opens a puzzle
- **THEN** no engine runs, also not when the board is connected

#### Scenario: Back to offline play

- **WHEN** the user taps `Done` after the game and then `Back to offline game`
- **THEN** the engine is started and asked for the pending reply, as after a restart

#### Scenario: The lock ends

- **WHEN** the lock time of the marker reaches the limit while the app waits for a connection and the deadline check cannot confirm the game is running
- **THEN** the marker is deleted and, after `Done`, the engine is started and asked for the pending reply

#### Scenario: Offline commands are refused

- **WHEN** `newGame`, `takeBack` or `restartEngine` arrive in a Lichess mode
- **THEN** they are refused and no engine is started

#### Scenario: The lock stays while the game is still listed

- **WHEN** the lock time of the marker reaches the limit and `account/playing` still lists the game
- **THEN** the engine is not started and stays off until the server ends the game
