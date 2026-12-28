# Spec Delta

## Purpose

The engine side of the game: Stockfish runs as a separate process with adjustable strength,
the app stays fully usable while it thinks, and the app recovers on its own when the engine
crashes or hangs.

## ADDED Requirements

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

The engine strength SHALL be set before each game from the chosen level using Stockfish's
`Skill Level` option, with the five levels Gentle (2), Easy (6), Normal (11), Strong (16) and
Max (20).

#### Scenario: Choosing a weaker level

- **WHEN** the user picks `Gentle` for a new game
- **THEN** the engine is configured with `Skill Level` 2 before the first engine move

### Requirement: The app stays usable while the engine thinks

While the engine computes, the app SHALL keep responding to touch: the user MAY look at the
move list, flip the board, take back or start a new game without waiting for the engine's move.

#### Scenario: Touch during thinking

- **WHEN** the engine is thinking and the user flips the board or scrolls the move list
- **THEN** the interface responds immediately and the status line still reads
  `Stockfish is thinking…`

### Requirement: The engine is restarted after a crash

If the engine process exits without returning a move, the app SHALL show
`Stockfish stopped. Tap to restart it.` and SHALL restart the engine and play a move for the
current position when the user taps the status line or the button appears.

#### Scenario: Engine crashes while thinking

- **WHEN** the engine process dies while computing its move
- **THEN** the status line reads `Stockfish stopped. Tap to restart it.`, the game is
  unchanged, and after the user taps, a new engine plays a legal move for the same position

### Requirement: A hanging engine is killed and replaced

If the engine does not return a move within 20 seconds of being asked, the app SHALL kill the
process and recover as after a crash: show `Stockfish stopped. Tap to restart it.` and restart
on tap.

#### Scenario: Engine hangs

- **WHEN** 20 seconds pass without the engine returning its move
- **THEN** the app kills the engine process, shows `Stockfish stopped. Tap to restart it.`,
  and the game remains playable by touch

### Requirement: No engine while the game is over

When the game is over (checkmate, draw, resignation), the app SHALL stop asking the engine for
moves and SHALL kill the engine process when it is idle.

#### Scenario: Game ends while the engine is thinking

- **WHEN** the user resigns while the engine is computing
- **THEN** the engine's reply is discarded, the engine process is terminated, and no move is
  played