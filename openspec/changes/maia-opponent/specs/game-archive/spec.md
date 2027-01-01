## ADDED Requirements

### Requirement: Archived Maia games are named with their level

The list of `Recent games` SHALL show a game against Maia as `Maia · 1500 · You played White · 31 moves · 30 Dec`,
where `Maia · 1500` takes the place of `Stockfish · 1800`. The viewer's player bars (the
`game-screen-players` avatar and name) SHALL show `Maia 1500` for such a game, and `Rematch`
SHALL start a new game against the same Maia level.

#### Scenario: A Maia game in the list

- **WHEN** a game against `Maia 1500` as White was won by checkmate on 28 Dec of this year with 31 plies
- **THEN** the row reads `You won — checkmate` and `Maia · 1500 · You played White · 16 moves · 28 Dec`

#### Scenario: Rematch against Maia

- **WHEN** the game over panel of a game against `Maia 1900` is shown and the user taps `Rematch`
- **THEN** the new game is against Maia at `1900` with lc0 started at `maia-1900.pb.gz`
