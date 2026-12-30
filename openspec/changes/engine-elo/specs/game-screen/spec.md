# Spec Delta

## MODIFIED Requirements

### Requirement: The header always names the opponent

The first line of the game screen's header SHALL name the opponent, the strength (`Under 1320`, a number, or `Max`) and the user's colour for the whole game, also after it ended.

#### Scenario: Opponent line

- **WHEN** the user plays Black against Stockfish at `2100`
- **THEN** the first line reads `Stockfish · 2100 · You play Black`, whatever the status and the notice are

#### Scenario: Opponent line at the ends

- **WHEN** the user plays White at `Under 1320`, and in another game at `Max`
- **THEN** the first lines read `Stockfish · Under 1320 · You play White` and `Stockfish · Max · You play White`
