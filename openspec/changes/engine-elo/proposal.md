# Proposal

## Why

The start menu offers five named strengths (`Gentle`, `Easy`, `Normal`, `Strong`, `Max`) that map to Stockfish's `Skill Level` 2, 6, 11, 16 and 20. The names say nothing about how strong the opponent is, and `Skill Level` has no calibration. Stockfish can limit its own strength to an Elo number (`UCI_LimitStrength` + `UCI_Elo`), and a chess player knows what 1800 means. The menu should offer Elo numbers.

## What Changes

- **Menu**: the five strength buttons become six: `1320`, `1500`, `1800`, `2100`, `2500` and `Max`, with a one-line note under them that the numbers are Stockfish's own scale and not a Lichess rating (design 2, 3).
- **Engine**: a numbered button sends `UCI_LimitStrength true` and `UCI_Elo <n>`; `Max` sends `UCI_LimitStrength false` and `Skill Level 20`. Every game start sets `UCI_LimitStrength` explicitly, so a reused engine never keeps the setting of the previous game. The engine's own `UCI_Elo` range is read at start and the value is clamped to it.
- **Header**: the first line shows the strength: `Stockfish · 1800 · You play Black`, `Stockfish · Max · …` (design 5).
- **Saved game**: the `strength` field of the save file takes the new values; a save with an old level (2, 6, 11, 16, 20) still loads and plays at the closest new level: 2 → 1320, 6 → 1500, 11 → 1800, 16 → 2100 (design 6). No new file version.
- First start preselects `1800` instead of `Normal`.
- `README.md` is updated by the last implementation section.

**Out of scope**: a rating for the user; Lichess (`lichess-play` is unchanged, it has no engine); a free Elo input or slider; changing `go movetime 3000` (design 4); any change to the Chessnut Air.

**Offline**: unchanged, the change needs no network.

## Capabilities

### Modified Capabilities

- `engine`: strength is set by Elo, `Skill Level` stays for `Max`.
- `start-menu`: the strength buttons, the note, the preselection, the `Continue` text.
- `saved-game`: the strength values a save may hold and the migration.
- `game-screen`: the opponent line names the new strength.

## Impact

- `backend/src/engine.rs` (`Level` becomes a strength type, UCI options, reading the `UCI_Elo` range), `backend/src/save.rs` (decode, migration, default game), `backend/src/controller.rs` (`newGame`, opponent text), `backend/src/texts.rs`.
- `frontend/Texts.js`, `frontend/MenuScreen.qml`, their QML tests; Rust tests in `engine/tests.rs`, `save/tests.rs`, `controller/tests.rs`, `backend/tests/`.
- Wire format: the `strength` number of `newGame` and of the state message. Backend and frontend ship together in one package, so there is no mixed version.

## Open questions

1. **Which steps?** Recommended: `1320`, 1500, 1800, 2100, 2500, `Max`. Alternative: add 2800 (seven buttons, 160 px wide each; still above the 120 px minimum but the labels get tight). **DECIDED (board member): six steps, 1320 (was `Under 1320`, see 2), 1500, 1800, 2100, 2500, `Max`.**
2. **The weakest button.** Recommended: keep it, as `Under 1320` with `Skill Level` 2 (the old `Gentle`), honest about having no number. Alternative: drop it, so the weakest opponent is 1320 and absolute beginners lose their opponent. Open: whether Skill Level 2 plays clearly below 1320 (unverified, design 1; a test plays games to check it). **DECIDED first: keep `Under 1320`. REVISED 2026-12-30 (board member), after task 1.3: the weakest button is a plain `1320`.** Task 1.3 showed that Stockfish has nothing below its Elo minimum: `UCI_Elo` 1320 is skill 0, `Skill Level` 2 is about 1550 (17/20 against 1320 in 20 games) and skill 0 scored 13/20, the same player. `Under 1320` could not be true, so the weakest opponent is 1320 (design 1).
3. **Time per move.** Recommended: keep `go movetime 3000` and say nothing more. Open: whether top Elo values play weaker than their label at 3 s (unverified, design 4); a manual check measures it. If it is clearly weaker, the alternative is to drop 2500 or to give higher steps more time. **DECIDED: keep `go movetime 3000`.**
4. **The old `Max`.** Recommended: it stays `Max` (unlimited, no Elo); the highest Elo button 2500 is below Stockfish's own maximum so that `Max` is a real step up. Alternative: replace `Max` by the engine's maximum (3190 in Stockfish 17.1). **DECIDED: `Max` stays unlimited.**
5. **Header text.** Recommended: the bare number (`Stockfish · 1800 · …`). Alternative: `Stockfish · Elo 1800 · …`, which is longer but clearer. **DECIDED: the bare number.**
