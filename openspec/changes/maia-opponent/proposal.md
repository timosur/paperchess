# Proposal

## Why

The only offline opponent today is Stockfish, whose limited-strength play does not feel like a
person: it picks "random-looking" moves by Elo rather than by human habits. Players who want a
human-like sparring partner have no choice. Maia (the lc0 engine with the Maia-1 networks,
levels 1100–1900) plays like a human of that strength, and an Explorer check (PAPER-96) found it
feasible on both tablet CPUs: lc0 v0.32.1 builds statically for armv7 and aarch64 with the
release image's cross gcc-14, the nine Maia-1 weights are 11.6 MB in total, and with
`NNCacheSize 0` the engine uses about 16 MB RSS instead of 105 MB — important on the reMarkable 1
with 256 MB RAM. Both lc0 (GPL-3.0-or-later) and the Maia-1 weights (GPL-3.0) are compatible with
this project's GPL-3.0.

## What Changes

- **`New game` gains a third opponent choice, `Maia`, beside `Stockfish` and `Lichess`** (the
  `menu-navigation` plan's two). Under `Maia` the user picks a colour and one of the levels
  `1100` to `1900` in steps of 100, then `Start`. Nothing else on the screen moves.
- **A second engine binary, lc0, ships next to Stockfish.** Playing against Maia runs lc0 with
  one Maia weight file per level (`WeightsFile`), `NNCacheSize 0`, `Threads 1` and `go nodes 1`
  (no search; Maia's move is deterministic). Analysis, hints, puzzles and the analysis of Maia
  games in the archive keep using Stockfish. At most one engine process exists at a time.
- **The opponent is stored in the save file** as `Maia 1500`-style (`opponent: "maia"` plus the
  level number); saves without an opponent kind load as Stockfish games, and a restart after a
  crash continues against the same Maia level. Recent games, the player bars, Continue, Rematch
  and the PDF/PGN export (`[Black "Maia 1500"]`) show it.
- **The Lichess rule is unchanged and extended to lc0:** no local engine of either kind while a
  Lichess game is open or sought.
- **Packaging:** lc0 v0.32.1, the lczero-common submodule, the meson wrap sources and the nine
  weight files are pinned by sha256 in `scripts/package.sh`, built statically for both CPUs into
  `build/cache/` as Stockfish is, and shipped as `lc0/lc0`, `lc0/Copying.txt`, `lc0/SOURCE` and
  `weights/maia-1100.pb.gz` … `maia-1900.pb.gz`. `scripts/package-test.sh` checks static, right
  architecture, sizes and sha256. The total package grows by about 14.4 MB (armv7) /
  15.9 MB (aarch64): the stripped lc0 binary (2.77 / 4.28 MB) plus 11.6 MB of weights.

Works offline? **Yes, completely.** Maia, its weights and lc0 are local; nothing here uses the
network. The only network paths stay those of `lichess-play` and an enabled rmfakecloud upload.

## Capabilities

### New Capabilities

None. Every behavior lands in an existing capability.

### Modified Capabilities

- `engine`: a second engine kind (lc0) beside Stockfish — `NNCacheSize 0`, `Threads`, the level
  by `WeightsFile`, `go nodes 1`, no UCI_Elo/Skill options, no analysis with lc0, crash/hang
  recovery for lc0, at most one engine process, the Lichess guard for both kinds.
- `start-menu`: `New game` offers `Maia` beside `Stockfish` and `Lichess`, with the levels
  1100–1900.
- `saved-game`: the opponent kind (`stockfish` / `maia`) is saved with the level; old saves
  without it load as Stockfish; a crash-restart continues the same Maia level.
- `game-archive`: archived Maia games are listed as `Maia · 1500 · …`.
- `export`: PDF and PGN name the opponent `Maia 1500` (for example `[Black "Maia 1500"]`).
- `packaging`: the package also holds `lc0/` and `weights/`, pinned by sha256, with the static
  and architecture checks in `package-test.sh`.

## Impact

- Backend: `backend/src/engine.rs` and `backend/src/engine/` (an engine kind, the lc0 option set
  and `go nodes 1`, `PAPERCHESS_LC0_ENGINE` for tests), `controller.rs` and `controller/play.rs`
  (start/stop the right engine, the Lichess guard), `save.rs` (the opponent field), `archive/`,
  `export.rs`/`export/`, `texts.rs`.
- Frontend: the `New game` screen (third choice, the level row), `Texts.js`, the player bars of
  `game-screen-players` (avatar and name `Maia 1500`).
- Build/packaging: `scripts/package.sh` (lc0, lczero-common, wraps, weights; static cross-build),
  `scripts/package-test.sh`, `.dark-factory/Containerfile` (`python3 meson ninja-build` — the
  board member must rebuild the image before the build tasks run).
- Tests: a fake lc0 script driven like the fake Stockfish (`PAPERCHESS_LC0_ENGINE`), Rust tests
  for the wrapper, the save and the guard; QML tests for the New game screen. No network at test
  time.
- Docs: `README.md`, `THIRD_PARTY.md` (lc0 GPL-3.0-or-later, Maia-1 weights GPL-3.0, origins).

## Out of scope

- Any code, QML, Containerfile edit or packaging change: this change is a plan. The
  Containerfile edit exists only as task 1.1.
- Maia-2 (MIT but PyTorch-only, not usable with lc0) and Maia-3 (AGPL-3.0, not compatible).
- Playing Maia on Lichess, Lichess puzzles, and any change to the Lichess flow.
- Engine help of any kind (Stockfish or lc0) while a Lichess game is open — that stays forbidden.

## Open questions

Each has a recommendation; none blocks planning.

1. **How many levels to ship.** Recommendation: all nine, `1100` to `1900` in steps of 100. They
   cost 11.6 MB together and each level is exactly its own net, so fewer levels only remove
   choice.
2. **Where Maia sits in `New game`.** Recommendation: a third choice `Maia` beside `Stockfish`
   and `Lichess`, not a sub-choice under `Stockfish`: Maia is a different engine with its own
   level scale, and a third top-level choice keeps the fixed slots of `menu-navigation` (the
   choice row becomes three buttons, the panel below does not move).
3. **One engine process or two.** Recommendation: at most one, as today. The reMarkable 1 has
   256 MB RAM and even 16 MB (lc0 with `NNCacheSize 0`) beside Stockfish's footprint is waste;
   analysis of a Maia game needs Stockfish anyway, so the app must switch engines regardless.
