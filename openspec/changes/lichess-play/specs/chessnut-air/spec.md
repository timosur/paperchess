# Spec Delta

## Purpose

The move recognition of the Chessnut Air gets parameters per mode, so Lichess play can be stricter than offline play.

## ADDED Requirements

### Requirement: Recognition parameters per mode

The recognizer SHALL take its stable reports, a minimum wall time and its promotion rule as parameters. Offline keeps 3 reports, no minimum and a queen by default. A Lichess game uses 8 reports and a puzzle 5, both with at least 700 ms and never a default queen. The other rules (pieces in the air, castle hold, one-second mismatch delay, LED encoding) are the same everywhere.

#### Scenario: Offline behaviour is unchanged

- **WHEN** the existing offline report streams are replayed with the offline parameters
- **THEN** every earlier result is the same, including the queen by default and its correction on the screen

#### Scenario: Stricter in a game

- **WHEN** the same stream with a move held for 5 reports is replayed with the game parameters
- **THEN** no move is found; with 8 reports it is found

#### Scenario: Reports in a burst

- **WHEN** 8 identical reports arrive within 200 ms with the game parameters
- **THEN** no move is found until 700 ms of wall time have passed since the first of them

#### Scenario: A pawn on the last rank

- **WHEN** a pawn rests on the last rank with the game or puzzle parameters
- **THEN** the recognizer reports `promotion needed` for that move and no move

### Requirement: One position to compare with

The board SHALL be compared with the position of the mode it is in (the offline game, the Lichess game or the puzzle) and re-anchored when the mode or the game changes.

#### Scenario: Entering a Lichess game with a board connected

- **WHEN** a board that shows the offline position is connected and a Lichess game starts
- **THEN** the board is a mismatch against the Lichess start position until it shows it, and the offline position is never read as a move

#### Scenario: Back to offline play

- **WHEN** the user leaves the Lichess game with the board connected and taps `Continue` in the start menu
- **THEN** the board is a mismatch against the offline game until it matches, and no move is read from the old position
