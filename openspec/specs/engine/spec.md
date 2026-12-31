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

### Requirement: The engine can score one position

For the analysis of a stored game the app SHALL ask the engine for one position at a time with `position fen <fen>` and `go depth 12 movetime 2000`, with `Skill Level` 20 and the same `Hash` and `Threads` as for play. It SHALL take from the answer the best move, the score from the side to move (centipawns or mate in moves) and the first moves of the main line.

#### Scenario: A position is scored

- **WHEN** the analysis asks for the position after `1. e4` with the real engine
- **THEN** the answer holds a legal best move for Black, a centipawn score within ±150 and a main line whose first move is the best move, and the log of a fake engine shows exactly `position fen …` and `go depth 12 movetime 2000` for it

#### Scenario: No strength limit

- **WHEN** the analysis engine starts after a game against `Gentle`
- **THEN** the fake engine's log shows `setoption name Skill Level value 20` before the first `go`

#### Scenario: One engine at a time

- **WHEN** the user starts an analysis while the game's engine is idle
- **THEN** the game's engine process is gone before the analysis engine starts, and at no time do two engine processes of the app exist

### Requirement: The analysis engine has one owner

The engine used for an analysis SHALL be started for it and killed when the analysis ends or stops. The engine of the running game SHALL NOT be asked at the same time, and no two engine processes of the app SHALL exist at once.

#### Scenario: A game command during an analysis

- **WHEN** an analysis is running and a command arrives that would make the game need the engine
- **THEN** the analysis is stopped first or the command is refused, and still only one engine process exists

### Requirement: Engine output for analysis is read strictly

The app SHALL treat every `info` line as untrusted. It SHALL ignore a line that is not ASCII, is longer than 8192 bytes, is `info string`, has an unknown key or a missing or duplicated value, has a bound (`lowerbound`, `upperbound`) or `multipv` other than 1, or has a move that is not in long algebraic notation. Nothing the engine prints SHALL cause a panic.

#### Scenario: Hostile lines

- **WHEN** the engine prints a 10 MB line, `score cp 99999999999`, `score mate 0`, a `pv` of 1000 moves, non-UTF-8 bytes, `info depth 12 score cp 20 pv e2e4 zz`, then a legal `bestmove`
- **THEN** the app does not panic, does not run out of memory, and uses only the lines that pass the checks

#### Scenario: Numbers out of range

- **WHEN** a line has centipawns beyond ±32000, `mate 0`, mate beyond ±999, depth 0 or beyond 127, or a `pv` of more than eight moves
- **THEN** the line is ignored, or for the `pv` only the first eight moves are kept

#### Scenario: Only the last exact line counts

- **WHEN** the engine prints `info depth 11 … score cp 30 lowerbound pv e2e4` and `info depth 12 … score cp 25 pv e2e4 e7e5` before `bestmove e2e4`
- **THEN** the score used is `cp 25` with the line `e2e4 e7e5`

#### Scenario: No usable line

- **WHEN** `bestmove` arrives and no `info` line passed the checks
- **THEN** the position counts as failed, as an engine that did not answer

#### Scenario: Illegal best move

- **WHEN** the engine answers `bestmove e2e5` for the start position
- **THEN** the answer is not stored, the engine is treated as failed and the analysis stops with `Stockfish stopped. Tap Analyse to try again.`

### Requirement: Analysis recovers from a crash or a hang like play

If the engine process exits, or gives no `bestmove` within 20 seconds of being asked a position, during an analysis, the app SHALL kill the process, keep the positions already scored, stop the analysis and show `Stockfish stopped. Tap Analyse to try again.`; tapping `Analyse` SHALL start a new engine and go on at the position that failed.

#### Scenario: Engine crashes during an analysis

- **WHEN** the fake engine exits while the 23rd position is being scored
- **THEN** the notice reads `Stockfish stopped. Tap Analyse to try again.`, the 22 scored positions are in the file, the app still answers touch, and after the tap a new engine scores the 23rd position first

#### Scenario: Engine hangs during an analysis

- **WHEN** the fake engine never answers a `go`
- **THEN** after 20 seconds the process is killed and the screen shows the same notice, and the viewer and the game remain usable by touch

#### Scenario: Backend killed during an analysis

- **WHEN** the backend is killed while the analysis engine runs
- **THEN** the engine process is gone as well, and the file holds the positions saved last
