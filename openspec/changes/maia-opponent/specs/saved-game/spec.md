## ADDED Requirements

### Requirement: The opponent kind is saved with the level

The save file SHALL keep the opponent as `opponent`: `"stockfish"` or `"maia"`, next to the
existing `strength` number (for Maia, one of the shipped levels 1100, 1300, 1500, 1700, 1900;
for Stockfish, the number as today). A save without `opponent` SHALL load as `"stockfish"` with
no message. The file version SHALL stay as it is; a save with an unknown `opponent` value SHALL
be damaged, as any damaged save, and a Maia level that is not shipped SHALL map to the nearest
shipped level, ties to the higher one, with no message and no panic.

#### Scenario: An old save without an opponent kind

- **WHEN** the save file holds `"strength": 1800` and no `opponent`, with a legal game
- **THEN** the game loads as against Stockfish at `1800`, the header reads `Stockfish · 1800`, and the next save holds `"opponent": "stockfish"`

#### Scenario: A Maia game is saved and continued

- **WHEN** the user plays against `Maia 1500` and makes a move
- **THEN** the save holds `"opponent": "maia"` and `"strength": 1500`, and `Continue` reads `Maia · 1500 · You play White · Move 2`

#### Scenario: A crash continues the same Maia level

- **WHEN** the app is killed during a game against `Maia 1700` and started again
- **THEN** `Continue` resumes the game against Maia at `1700`, and lc0 is started with `maia-1700.pb.gz`

#### Scenario: An unknown opponent kind

- **WHEN** the save file holds `"opponent": "maia2"`
- **THEN** the file counts as damaged and the app shows the damaged-save message, as for any damaged save

#### Scenario: A saved Maia level that is not shipped

- **WHEN** the save file holds `"opponent": "maia"` and `"strength": 1200`
- **THEN** the game loads against Maia at `1300` (the nearest shipped level, ties to the higher one) with no message, lc0 is started with `maia-1300.pb.gz`, the header shows `1300`, and the next save holds `"strength": 1300`
