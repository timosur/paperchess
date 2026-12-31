# engine Specification

## Purpose

The engine side of the game: Stockfish runs as a separate process with adjustable strength,
the app stays fully usable while it thinks, and the app recovers on its own when the engine
crashes or hangs.

## Requirements

### Requirement: Stockfish plays as a separate process

The engine SHALL run as its own process, started by the app, communicating with standard UCI
commands, and SHALL be started with the transposition table and thread count set explicitly
(`Hash` 16 MB, `Threads` 1) on every start.

#### Scenario: Engine move is requested and played

- **WHEN** it is the engine's turn
- **THEN** the app sends the current position to the engine and plays the move it returns
  after it has been checked as legal in the game

#### Scenario: Illegal engine move is refused

- **WHEN** the engine returns a move that is not legal in the current game position
- **THEN** the app does not play it, treats the engine as failed, and the game stays on the
  user's turn

### Requirement: Strength is adjustable

The engine strength SHALL be set before each game from the chosen strength, with six strengths: `1320`, `1500`, `1800`, `2100`, `2500` and `Max`. A numbered strength SHALL be set with `UCI_LimitStrength` `true` and `UCI_Elo` of that number; `Max` with `UCI_LimitStrength` `false` and `Skill Level` 20.

#### Scenario: Choosing a numbered strength

- **WHEN** the user picks `1800` for a new game
- **THEN** the engine is sent `setoption name UCI_LimitStrength value true` and `setoption name UCI_Elo value 1800` before the first engine move

#### Scenario: Choosing a weaker level

- **WHEN** the user picks `1320` for a new game
- **THEN** the engine is sent `UCI_LimitStrength` `true` and `UCI_Elo` 1320, and no `Skill Level`

#### Scenario: Choosing Max

- **WHEN** the user picks `Max` for a new game
- **THEN** the engine is sent `UCI_LimitStrength` `false` and `Skill Level` 20

### Requirement: The app stays usable while the engine thinks

While the engine computes, the app SHALL keep responding to touch: the user MAY look at the
move list, flip the board, take back or start a new game without waiting for the engine's
move, and requests for the game state SHALL be answered while the search runs.

#### Scenario: Touch during thinking

- **WHEN** the engine is thinking and the user flips the board or scrolls the move list
- **THEN** the interface responds immediately and the status line still reads
  `Stockfish is thinking…`

#### Scenario: Commands are answered during search

- **WHEN** a search is running and the frontend requests the game state
- **THEN** the response arrives without waiting for the engine's move

### Requirement: The engine is restarted after a crash

If the engine process exits without returning a move, the app SHALL show `Stockfish stopped.`
on the status line and a button `Restart engine`; tapping that button SHALL restart the engine
and play a move for the current position.

#### Scenario: Engine crashes while thinking

- **WHEN** the engine process dies while computing its move
- **THEN** the status line reads `Stockfish stopped.`, a `Restart engine` button appears, the
  game is unchanged, and after the tap a new engine plays a legal move for the same position

### Requirement: A hanging engine is killed and replaced

If the engine does not return a move within 20 seconds of being asked, the app SHALL kill the
process and recover as after a crash: show `Stockfish stopped.` with a `Restart engine`
button, and restart on tap.

#### Scenario: Engine hangs

- **WHEN** 20 seconds pass without the engine returning its move
- **THEN** the app kills the engine process, shows `Stockfish stopped.` with a
  `Restart engine` button, and the game remains playable by touch

### Requirement: No engine while the game is over

When the game is over (checkmate, draw, resignation), the app SHALL stop asking the engine for
moves and SHALL kill the engine process when it is idle.

#### Scenario: Game ends while the engine is thinking

- **WHEN** the user resigns while the engine is computing
- **THEN** the engine's reply is discarded, the engine process is terminated, and no move is
  played

### Requirement: No engine process survives the app

When the app closes or the backend exits for any reason — cleanly, by crash or by kill — no
Stockfish process SHALL be left running: the engine is configured to die with the backend.

#### Scenario: Backend killed

- **WHEN** the backend process is killed while the engine is running
- **THEN** the engine process is gone as well, because it dies with its parent

### Requirement: The strength options never leak between games

`UCI_LimitStrength` SHALL be sent before every game, also to an engine that is reused, so no setting of the previous game stays. A number outside the `UCI_Elo` range the engine reports (1320 to 3190 when it reports none) SHALL be clamped into that range before it is sent.

#### Scenario: A reused engine changes strength

- **WHEN** a game at `1800` ends and the user starts a game at `Max` with the same engine process
- **THEN** `UCI_LimitStrength` `false` is sent before the first move of the new game

#### Scenario: The engine's range differs

- **WHEN** the engine reports `UCI_Elo` with `min 1400` and a game restored from a save has the strength `1320`
- **THEN** `UCI_Elo` 1400 is sent, and the header still shows `1320`

#### Scenario: The engine reports no range

- **WHEN** the `uci` answer has no `UCI_Elo` line or an unreadable one
- **THEN** the range 1320 to 3190 is used and no panic occurs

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
