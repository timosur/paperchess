# Spec Delta

## MODIFIED Requirements

### Requirement: Strength is adjustable

The engine strength SHALL be set before each game from the chosen strength, with six strengths: `Under 1320`, `1500`, `1800`, `2100`, `2500` and `Max`. A numbered strength SHALL be set with `UCI_LimitStrength` `true` and `UCI_Elo` of that number; `Under 1320` with `UCI_LimitStrength` `false` and `Skill Level` 2; `Max` with `UCI_LimitStrength` `false` and `Skill Level` 20.

#### Scenario: Choosing a numbered strength

- **WHEN** the user picks `1800` for a new game
- **THEN** the engine is sent `setoption name UCI_LimitStrength value true` and `setoption name UCI_Elo value 1800` before the first engine move

#### Scenario: Choosing a weaker level

- **WHEN** the user picks `Under 1320` for a new game
- **THEN** the engine is sent `UCI_LimitStrength` `false` and `Skill Level` 2, and no `UCI_Elo`

#### Scenario: Choosing Max

- **WHEN** the user picks `Max` for a new game
- **THEN** the engine is sent `UCI_LimitStrength` `false` and `Skill Level` 20

## ADDED Requirements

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
