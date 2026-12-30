# Tasks

Every section leaves `make check` passing (no warning). Tests use the real engine (`/usr/games/stockfish`; a test that skips because it is missing says so) and the fake engine of the controller tests.

## 1. Verify first

- [x] 1.1 Run `echo uci | /usr/games/stockfish` and record the `UCI_Elo` and `Skill Level` lines in a comment of the engine test. Read the Stockfish source text (`sf_19` if reachable, else the installed version's documentation) for the calibration (anchor, time control) and fix the wording of the note (design 3) and of the `README.md` text; mark in the change what stays unverified. A test asserts that the installed engine reports `UCI_Elo` with min ≤ 1500 and max ≥ 2500 (so the steps are inside the range), and says so when it skips.
- [x] 1.2 Test (real engine): with `UCI_LimitStrength true` and `UCI_Elo 1320` the engine returns a legal move from the start position, and so with `3190`; with `UCI_LimitStrength false` and `Skill Level 2` and `20` likewise.
- [ ] 1.3 Test (real engine, `#[ignore]`d, not part of `make check`; run once by hand): 20 games of `Under 1320` against `1320` at 100 ms per move; record the score in a comment. If `Under 1320` scores 50 % or more, change its skill value (try 0) and repeat, and set the final value in design 1.
  - **Result (2026-12-30, open):** `Skill Level 2` scored 17/20 against `1320`, `Skill Level 0` 13/20 (noise: Elo 1320 is Skill 0 in Stockfish's code). Nothing weaker than skill 0 exists, so the premise of design 1 fails. Question asked: weaken the button to a plain `1320`, or keep the label. Box stays open until it is answered.

## 2. Engine: strength type and UCI options

- [x] 2.1 Replace `Level` by `Strength { Under1320, Elo(u16), Max }` in `engine.rs` with `from_number`, `number`, `label` and the option lines (design 1, 6). Tests: every row of the UCI table (scenarios `engine: Choosing a numbered strength`, `Choosing a weaker level`, `Choosing Max`) on the lines the fake engine receives; `from_number` accepts 2, 20, 1320 and 3190 and refuses 0, 7, 1319, 3191 and 65535.
- [x] 2.2 Read the `UCI_Elo` range from the handshake and clamp (scenarios `engine: The engine's range differs`, `The engine reports no range`). Tests with a fake `uci` answer: min 1400, an unreadable line, no line, a line with `min` after `max`, a huge number (no panic).
- [x] 2.3 `new_game` sends `UCI_LimitStrength` first, every time (scenario `engine: A reused engine changes strength`). Test: 1800 then Max on one fake engine shows `UCI_LimitStrength value false` before the second game's `isready`. Regression: a test that fails if `UCI_LimitStrength` is sent only once.

## 3. Save file and migration

- [ ] 3.1 `save.rs`: `strength` is `u16`; `decode` uses `Strength::from_saved` (6, 11, 16 → 1500, 1800, 2100; 2, 20, 1320..=3190 unchanged); the default game is White at `Elo(1800)` (scenarios `saved-game: An old save with a level`, `A new save round trip`, `An unknown strength`, `Nothing to restore`). Tests: each old level loads and re-encodes as the new number; a round trip at 2, 1320, 2500, 3190, 20; the rejected values 7, 1000, 3191, -1, `"Normal"`, a float, a number above `u16` give `Damage::Strength` or `Damage::Syntax` and fall back to `save.prev`; the lifecycle test in `backend/tests/save_lifecycle.rs` updated to the new default.

## 4. Controller and texts

- [ ] 4.1 `controller.rs`: `newGame` accepts the new number space only (a 6, 11 or 16 is refused as a bad strength and the game stays); the state message's `strength` and the opponent text come from `Strength` (`texts::opponent`), scenarios `game-screen: Opponent line`, `Opponent line at the ends`. Tests: header text for 1800, 2100, 2, 20; `newGame` with 2500 starts the engine with those options; with 11 nothing changes; `backend/tests/controller_flow.rs` calls that send `"strength": 11` updated to 1800.

## 5. Menu

- [ ] 5.1 `Texts.js`: `levels` becomes the six entries with `strength` 2, 1500, 1800, 2100, 2500, 20 and the note text (design 3, 7); `State.js` falls back to 1800 for an unknown value. `MenuScreen.qml`: six buttons 200 × 140 at x = 72 + i·212, y 990, `Under 1320` on two lines, the note at y 1140, `Start` unchanged. QML tests (`tst_menu.qml`, `tst_status.qml`, `tst_dirty.qml`): the button names `level-Under 1320`, `level-1500`, `level-1800`, `level-2100`, `level-2500`, `level-Max` (scenarios `start-menu: Start a game`, `The weakest and the strongest`, `Preselected choices`, `A state arrives while choosing`, `A game from a save of an older version of the app`, `The note is shown`, `Layout of the row`), the strength sent by `newGame` for each button, the fallback to 1800, no overlap and no cut-off at 1404×1872 with a game and without, only the old and the new chosen button redraw, and the existing `Continue` texts with `1800`.

## 6. Documentation

- [ ] 6.1 `README.md`: the engine paragraph (the UCI options instead of `Skill Level` 2/6/11/16/20), the header paragraph (the strengths), the save paragraph (the migration, no new version), and a sentence that the Elo is Stockfish's own scale and at 3 s per move may differ (what M1 found). A check in `make check` is not needed; the section is reviewed.

## 7. Manual checks

- [ ] 7.1 Manual: the menu on a reMarkable 2 shows six buttons and the note readable, `Under 1320` on two lines, and a tap on one button redraws only that button and the old one without ghosting.
- [ ] 7.2 Manual (M1): play at `1500`, `2100` and `2500` for a few games each and note whether they feel like their label; record in `README.md` if 3 s per move seems to make the top steps weaker (open question 3).
- [ ] 7.3 Manual: start the app with a save from the earlier version (`"strength": 16`): the menu shows `Continue` with `2100`, the game plays on.
