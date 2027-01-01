## ADDED Requirements

### Requirement: The engine has a kind, Stockfish or lc0

Every engine process the app starts SHALL have a kind, `stockfish` or `lc0`, chosen by the
opponent and the purpose. At most one engine process SHALL exist at any time. The engine program
for tests SHALL be set by `PAPERCHESS_ENGINE` (Stockfish) and `PAPERCHESS_LC0_ENGINE` +
`PAPERCHESS_LC0_ENGINE_ARG` (lc0), so tests need no network and no real lc0.

#### Scenario: Play against Maia starts lc0

- **WHEN** the user starts a new game against `Maia 1500`
- **THEN** the lc0 binary is started with `setoption name WeightsFile value <package>/weights/maia-1500.pb.gz`, and no Stockfish process exists

#### Scenario: Analysis of a Maia game uses Stockfish

- **WHEN** the user opens the analysis of an archived game against `Maia 1500` and taps `Analyse`
- **THEN** Stockfish runs (not lc0), with the analysis options of `engine` (`go depth 12 movetime 2000`), and no lc0 process exists

#### Scenario: Switching Stockfish to Maia

- **WHEN** a game against Stockfish is in progress and the user starts a new game against `Maia 1100`
- **THEN** the Stockfish process is stopped before lc0 starts, and at no time do two engine processes exist

#### Scenario: Switching Maia to Stockfish

- **WHEN** a game against `Maia 1900` is in progress and the user starts a new game against Stockfish
- **THEN** the lc0 process is stopped before Stockfish starts, and the fake engines' logs show the lc0 `quit` before the Stockfish `uci`

### Requirement: lc0 is configured for Maia play

An lc0 process SHALL be started with `NNCacheSize 0` and `Threads 1` before the first game, and
SHALL NOT be sent `UCI_LimitStrength`, `UCI_Elo` or `Skill Level`. The level SHALL be set by
`WeightsFile` followed by `ucinewgame` and `isready`; a level switch SHALL hot-swap `WeightsFile`
without a restart. Unknown-option error lines SHALL be dropped without stopping the engine.

#### Scenario: Each shipped level is its net

- **WHEN** the user starts games at `1100`, `1500` and `1900`
- **THEN** the fake lc0's log shows `WeightsFile` `maia-1100.pb.gz`, `maia-1500.pb.gz` and `maia-1900.pb.gz` respectively, each followed by `ucinewgame` and `isready` before the first `go`

#### Scenario: A level that is not shipped

- **WHEN** a saved game names Maia level `1200`, which is not shipped
- **THEN** the game loads against Maia at the nearest shipped level `1300` with no message, lc0 gets `maia-1300.pb.gz`, and nothing panics

#### Scenario: Maia moves with no search

- **WHEN** it is Maia's turn
- **THEN** the app sends `go nodes 1` (never `go movetime` or `go depth`), plays the returned `bestmove` after checking it legal, and the fake lc0's log shows exactly `go nodes 1`

#### Scenario: A missing weight file

- **WHEN** the weight file of the chosen level does not exist (the `isready` after `WeightsFile` never comes, or lc0 exits)
- **THEN** the app treats lc0 as failed: the status line reads `Maia stopped.` with a `Restart engine` button, the game is unchanged and saved, and the tap starts lc0 again with the same level

#### Scenario: A corrupt weight file

- **WHEN** the weight file exists but cannot be parsed: lc0 answers `isready`, then the first `go nodes 1` with an `error …` line and no `bestmove`
- **THEN** the missing `bestmove` within the hang timeout makes the app treat lc0 as failed, exactly as in "A missing weight file": `Maia stopped.`, `Restart engine`, the game unchanged, no panic

#### Scenario: Unknown options are dropped

- **WHEN** the engine answers `error Unknown option` to a line
- **THEN** the engine keeps running, the line is not treated as a failure, and the next `bestmove` is still played

### Requirement: lc0 recovers from a crash or hang like Stockfish

If the lc0 process exits without returning a move, or gives no `bestmove` within 20 seconds of
`go nodes 1`, the app SHALL kill it and show `Maia stopped.` with a `Restart engine` button; the
tap SHALL start lc0 again with the same weight file and ask for the current position. The game
SHALL stay on the user's turn and saved. No lc0 process SHALL survive the backend, as for
Stockfish. Every line lc0 prints SHALL be untrusted, with no panic, as for Stockfish.

#### Scenario: lc0 crashes during a Maia game

- **WHEN** the lc0 process dies while computing its move in a game against `Maia 1600`
- **THEN** the status line reads `Maia stopped.`, a `Restart engine` button appears, the game is unchanged, and after the tap a new lc0 with `maia-1600.pb.gz` plays a legal move for the same position

#### Scenario: lc0 hangs

- **WHEN** 20 seconds pass without a `bestmove` after `go nodes 1`
- **THEN** the lc0 process is killed, `Maia stopped.` and `Restart engine` are shown, and the game remains playable by touch

### Requirement: No engine of either kind while a Lichess game is open

While a Lichess game or seek is open, neither Stockfish nor lc0 SHALL run, be started or be
asked; the existing guard SHALL cover both kinds.

#### Scenario: No lc0 during a Lichess game

- **WHEN** a Lichess game is open and the saved game is against `Maia 1400`
- **THEN** no lc0 and no Stockfish process exists, and looking at an archived Maia game starts none either
