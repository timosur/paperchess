# Design

## Context

- Stockfish limits itself when `UCI_LimitStrength` is `true`; then it plays at `UCI_Elo` and ignores `Skill Level`. Run against the sandbox's `/usr/games/stockfish` (17.1): `option name UCI_Elo type spin default 1320 min 1320 max 3190` and `option name Skill Level type spin default 20 min 0 max 20`. The `sf_19` documentation was not available in planning, so the range for 18 and 19 is **(unverified)**; task 1.1 checks it, and the code reads the range from the engine (decision 1).
- Calibration (task 1.1, read from `src/search.h` of Stockfish master, 2026): `UCI_Elo` is converted to a skill level "anchored to the Stash engine", by a fit of games between Stockfish at various skill levels and Stash versions; "Skill 0 .. 19 now covers CCRL Blitz Elo from 1320 to 3190, approximately". So the scale is CCRL **Blitz** (not 120 s + 1 s as first recalled), and `UCI_Elo 1320` is `Skill 0`. It is not a Lichess rating. **Unverified:** the same comment in Stockfish 17.1 (the installed one) and in 18/19; only master was read. By the same fit, `Skill Level 2` lies at about 1550 on this scale, not below 1320 (decision 1).
- Today: `Level` in `engine.rs` has five values with `skill()` and `name()`; `save.rs` stores `strength` as the skill number and rejects any other (`Damage::Strength`); the controller's `newGame` takes a `strength` number; the header text comes from `texts::opponent`; `frontend/Texts.js` has the `levels` list that `MenuScreen.qml` draws as five buttons of 236 px.
- The engine process is reused between games (`Engine::new_game` sends `ucinewgame`, the options and `isready`), so an option set for one game stays set for the next unless it is sent again.

## Goals / Non-Goals

**Goals:** strength shown as a number a player understands; an honest label where the number does not exist; no old save lost; the smallest code change.

**Non-Goals:** a rating for the user; a free Elo input; a new save version; Lichess work.

## Decisions

### 1. Below 1320: keep `Skill Level`, label it `Under 1320`

Elo limiting cannot go below `UCI_Elo`'s minimum (1320 in 17.1). Options: (a) drop the weakest level, (b) extrapolate by sending a number outside the range (refused or clamped by the engine, so a lie), (c) keep `Skill Level` for the weakest button and label it for what is known. **Chosen (c)**: the button reads `Under 1320`; it sends `UCI_LimitStrength false` and `Skill Level 2`, as `Gentle` did. It claims no number. Task 1.1 found that by Stockfish's own fit `Skill Level 2` is about 1550, so `Under 1320` very likely needs `Skill Level 0`. Whether the weakest setting really plays below 1320 is **(unverified)**: task 1.3 plays 20 games of `Under 1320` against `1320` with the real engine and records the score; if `Under 1320` does not score under 50 %, the label is wrong and the skill value must be lowered before the change is done (the task says which value to try: 0).

The engine's range is read from the `uci` handshake line `option name UCI_Elo … min A max B`. A numbered strength is clamped into `A..=B`; if the line is missing or unparseable, the defaults 1320 and 3190 apply. So an engine that has a different minimum never gets a value it refuses, and the header shows the number that was asked for (clamping changes only the option sent, logged once to stderr).

UCI sequence for a game (every start and every `new_game`, in this order, then `isready`):

| Strength | `UCI_LimitStrength` | other option |
|---|---|---|
| `Under 1320` | false | `Skill Level` 2 |
| number n | true | `UCI_Elo` n |
| `Max` | false | `Skill Level` 20 |

`UCI_LimitStrength` is always sent, so a reused engine goes from 1800 to `Max` correctly.

### 2. The steps: `Under 1320`, 1500, 1800, 2100, 2500, `Max`

Six buttons fit the menu: the row is 1260 px wide (x 72 to 1332), each button 200 px wide with 12 px gaps (x = 72 + i·212), 140 px tall, the same y as now; the minimum 120 × 100 px holds. The old levels sit on the new ones: Gentle ≈ `Under 1320`, Easy ≈ 1500, Normal ≈ 1800, Strong ≈ 2100, Max = `Max`, and 2500 is new, a step between Strong and Max. Even steps of 300 up to 2100 then 400: a player feels a difference of one step (about 85 % score for the stronger side at 300 points). Labels: the number alone; `Under 1320` on two lines (`Under` / `1320`); `Max`. The chosen one is white on black as before.

The first start preselects `1800` (the old `Normal`).

### 3. The note: Stockfish's scale, not Lichess

Under the row, in the smaller text of the menu, one line: `Stockfish's own Elo scale — not a Lichess rating.` It fits 1260 px at the small font. The menu stays fixed: the note is always there, so nothing moves (scenario "Layout" of `start-menu` extended). Task 1.1 confirms the wording: the scale is Stockfish's own (CCRL Blitz anchored), not Lichess.

### 4. `go movetime 3000` stays

The calibration was made at long time controls; at 3 s per move the engine searches less, and with the limit on, Stockfish weakens itself by choosing among moves, so the limit's own effect dominates for low numbers. For high numbers the engine may play below its label **(unverified)**. Options: raise the time (slower games on e-ink, the 20 s hang limit stays above it), or accept it and say so. **Chosen: keep 3000 ms** (the simplest, no new knob; `PAPERCHESS_MOVETIME_MS` stays for tests) and measure: the manual check M1 plays a few games to see if 2500 is believable; the result goes into `README.md`. This is open question 3.

### 5. The header shows the strength

`texts::opponent` takes the strength label: `Stockfish · 1800 · You play Black`, `Stockfish · Under 1320 · You play White`, `Stockfish · Max · You play Black`. The same text is in the `Continue` button of the menu. Open question 5 offers `Elo 1800`.

### 6. Strength in the code and in the save file

`Level` becomes `Strength { Under1320, Elo(u16), Max }` with `from_number(u16) -> Option<Strength>`, `number() -> u16`, `label() -> String`, and `uci_options(range)`. The number is what the save file and the messages carry, in one field `strength`, one number space with no overlap:

| Number | Meaning |
|---|---|
| 2 | `Under 1320` |
| 20 | `Max` |
| 1320 to 3190 | `Elo(n)` |

The save file keeps `version` 1 and the field name `strength`, but its type widens from `u8` to `u16`; `decode` rejects anything else with `Damage::Strength` as today. The accepted Elo range is the fixed 1320..=3190 (not the engine's, so a save is readable without an engine).

**Migration.** Saves that hold an old level are read, not rejected: 6 → `Elo(1500)`, 11 → `Elo(1800)`, 16 → `Elo(2100)`, 2 and 20 stay. The game continues at the new strength; the next save writes the new number. The mapping is one function (`Strength::from_saved`) used only by `decode`; `newGame` accepts only the new space (a 6 from the frontend is a bad strength). The numbers 6, 11 and 16 are thus legacy values that cannot be written again. A downgraded app would reject a new save with an Elo; that is acceptable (the package is replaced as a whole) and said in the task.

*Why not a new file version:* the field is the same, only its values widen; a version bump would make the old app's saves unreadable by the new one for no gain.

### 7. Wire format

`newGame` carries `strength` as that number; the state message's `strength` is the same number; `State.js` falls back to 1800 for an unknown value. The frontend's `levels` list becomes `[{label, strength}]` with `strength` 2, 1500, 1800, 2100, 2500, 20. The backend still ignores a `newGame` with a bad strength (logged, nothing changes).

## UI: the menu at 1404×1872

Only the strength row and the note change. Row: y 990, six buttons 200 × 140 at x = 72 + i·212 (the last ends at 1332). The note: y 1140, height 24, small text, left aligned at x 72. `Start` stays at y 1170 and does not move: it has 30 px above it now, which is tight, so the implementation moves nothing else and checks overlap in the layout test. A tap on a strength button redraws only the old and the new chosen button (as now). Empty state: before the first state the buttons are inactive. There is no error state in the strength choice: a wrong value from the backend is replaced by 1800 in `State.js`.

## Risks / Trade-offs

- The numbers are Stockfish's, not a player's; the note says so. A user may still read 1800 as a Lichess rating: accepted, the note is the mitigation.
- Skill Level 2 may not be below 1320: measured in 1.3.
- 3 s per move may weaken high Elo: measured in M1.
- Old saves play at a slightly different strength than before (Easy ≈ 1500 is a guess): said in `README.md`.

## Migration Plan

None beyond decision 6: no file is rewritten at start; a save is rewritten at the next move. A save with an unknown number is damaged as before and falls back to `save.prev`.
