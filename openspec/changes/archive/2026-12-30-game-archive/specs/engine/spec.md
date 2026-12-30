## ADDED Requirements

### Requirement: Looking at moves never runs or stops the engine

Looking at earlier positions, in the running game or in an archived game, SHALL NOT start, stop, ask or restart the engine, and SHALL NOT change what the engine is doing. The engine SHALL never run for a viewer of an archived game, and never while a Lichess game is open.

#### Scenario: Engine thinking while the user looks

- **WHEN** Stockfish is computing and the user taps `Moves` and steps back
- **THEN** the engine keeps computing, its reply is played and saved, and the position shown does not change

#### Scenario: Archived game

- **WHEN** the user opens an archived game from `Recent games` while no game is in progress
- **THEN** no engine process is started and none exists after the viewer is left

#### Scenario: Lichess game

- **WHEN** a Lichess game is open and the user looks at an earlier move
- **THEN** no engine process runs and the viewer never asks for one
