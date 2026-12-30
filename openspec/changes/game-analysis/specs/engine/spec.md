## ADDED Requirements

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
