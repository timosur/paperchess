## ADDED Requirements

### Requirement: New game chooses Stockfish, Maia or Lichess

The New game screen SHALL show the choice `Stockfish`, `Maia` or `Lichess` in one row (three
buttons of 400 × 140 px at y 236, `Stockfish` chosen when the screen opens) and one panel of
1260 px width below it (y 416–1076) that swaps with the choice, so nothing moves. The `Maia`
panel SHALL hold the colours, the five levels `1100`, `1300`, `1500`, `1700` and `1900` as five
buttons of 236 × 140 px in one row (touch targets at least 140 px high), a hint line and
`Start`, with the choices of the last game preselected.

#### Scenario: Choosing Maia

- **WHEN** the user taps `New game`, chooses `Maia`, then `White` and `1500`, and taps `Start`
- **THEN** a game against Maia at `1500` begins with the user as White, the game screen's header names `Maia · 1500`, and lc0 is started with `maia-1500.pb.gz`

#### Scenario: Each shipped level is offered

- **WHEN** the `Maia` panel is rendered
- **THEN** it shows exactly the five buttons `1100`, `1300`, `1500`, `1700`, `1900`, each 236 × 140 px, and choosing `1900` starts lc0 with `maia-1900.pb.gz`

#### Scenario: Nothing moves

- **WHEN** the choice changes between `Stockfish`, `Maia` and `Lichess`
- **THEN** the three choice buttons stay at y 236, the panel area stays at y 416–1076, and only the panel's content changes

#### Scenario: The Stockfish and Lichess panels are unchanged

- **WHEN** `Stockfish` or `Lichess` is chosen
- **THEN** the panel is the one `menu-navigation` defines, with the strengths `1320` … `Max` or the Lichess account line
