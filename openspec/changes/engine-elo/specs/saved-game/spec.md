# Spec Delta

## ADDED Requirements

### Requirement: The strength is saved as a number and old levels are migrated

The save file SHALL keep the strength in `strength` as one number: 2 for `Under 1320`, 20 for `Max`, and an Elo from 1320 to 3190. The file version SHALL stay as it is. A save written by an earlier version with the level numbers 6, 11 or 16 SHALL be read as `1500`, `1800` or `2100`, and one with 2 or 20 as `Under 1320` or `Max`; the next save SHALL write the new number. Any other number SHALL make the file damaged, as for any damaged save.

#### Scenario: An old save with a level

- **WHEN** the save file holds `"strength": 11` and a legal game
- **THEN** the game loads without a message, plays at `1800`, and the next save holds `"strength": 1800`

#### Scenario: A new save round trip

- **WHEN** a game at `2500` is saved and read again
- **THEN** it has the strength `2500`

#### Scenario: An unknown strength

- **WHEN** the save file holds `"strength": 7`, `"strength": 1000`, `"strength": 3191`, `"strength": -1` or `"strength": "Normal"`
- **THEN** the file is treated as damaged and the fallback of a damaged save applies, without a panic

### Requirement: The save of a new game has the default strength

A new game started when no save can be read SHALL be played at `1800` with the user as White.

#### Scenario: Nothing to restore

- **WHEN** the app starts with no save files
- **THEN** the game it holds is White against `1800`, and the menu shows no `Continue`
