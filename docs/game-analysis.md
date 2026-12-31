# Analysis files (for `local-puzzles` and other readers)

The analysis of an archived game is `analysis/<id>.json` in the data directory
(`/home/root/.local/share/paperchess/` on the tablet), next to `games/`, with the same `<id>`
(16 hex characters) as the game. The decisions behind it are in
`openspec/changes/archive/2026-12-31-game-analysis/design.md` (decisions 2, 3, 8 and 10).

```json
{"version":1,"id":"9f2c41d07ab3e655","plies":62,"movesFnv":"00f1a8c3d2e45b17",
 "engine":"Stockfish","depth":12,"movetimeMs":2000,
 "positions":[
  {"cp":28,"best":"e2e4","pv":["e2e4","e7e5","g1f3"]},
  {"mate":-3,"best":"d8h4","pv":["d8h4"]},
  {"over":"mate"}
 ]}
```

- `positions[i]` is the evaluation of the position after `i` plies, from the side to move: `cp`,
  or `mate` (negative: the side to move is mated), or `over` (`mate`, `stalemate`, `draw`) with no
  `best`. `best` is Stockfish's best move in UCI; `pv` has at most 8 moves, all legal.
- `movesFnv` is the FNV-1a 64-bit digest of the game's `startFen` and moves joined by spaces
  (16 hex characters); a file whose digest or settings do not match the game is stale and marks
  nothing. A file with fewer than `plies + 1` positions is partial.
- A reader of version 1 refuses any other `version`, unknown fields, more than 256 KiB, an illegal
  move and anything out of range; it sets such a file aside as `<id>.json.damaged` and never
  panics (`backend/src/analysis/store.rs`).
- The public function `analysis::marks::marks(entry, file, colour)` gives the user's marked moves:
  `ply`, `number`, `san`, `best_san`, `class`, the evaluations from the user's side, `played_uci`,
  `best_uci` and `fen`, the position before the move. `backend/tests/analysis_handoff.rs` reads
  them the way a later change would.
- The file has no second-best line, so "only move" puzzles need a later optional field (open
  question 5 of the design). Nothing about puzzles is shown or stored by this change.
