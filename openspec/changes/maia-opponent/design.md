# Design

## Context

The app has one offline engine, Stockfish, driven by `backend/src/engine.rs` over UCI with
`Hash`/`Threads`, `UCI_LimitStrength`/`UCI_Elo`/`Skill Level` for the strength and
`go movetime` for play, `go depth 12 movetime 2000` for analysis (`openspec/specs/engine`). The
`menu-navigation` plan (merged) gives `New game` a fixed choice row of `Stockfish | Lichess`
(620 × 140 each at y 236) and one 1260 px panel below (y 416–1076) whose content swaps with the
choice; nothing moves. Saves carry one `strength` number; the archive, player bars and exports
print `Stockfish · 1800`. The package builds Stockfish statically for armv7/aarch64 from
`build/cache/` in `scripts/package.sh`, with `stockfish/Copying.txt` + `stockfish/SOURCE` and
static/architecture checks in `scripts/package-test.sh`. The release image
(`.dark-factory/Containerfile`) has the cross compilers but no `python3`, `meson` or `ninja`.
An Explorer check (PAPER-96) built lc0 v0.32.1 statically for both targets with the image's
cross gcc-14 (armv7 2.77 MB, aarch64 4.28 MB stripped), measured handshake 0.033 s, first move
with net load ~0.1 s, later moves 5–13 ms, RSS ~105 MB with the default `NNCacheSize` and
~16 MB with `NNCacheSize 0`, and confirmed the wrapper can drive lc0 (`isready`, `stop`,
`ucinewgame`, `quit`; unknown options print `error Unknown option` and are dropped). The tablet
itself is unverified for all of that.

## Goals / Non-Goals

**Goals:** a human-like offline opponent (Maia, levels 1100, 1300, 1500, 1700, 1900) beside Stockfish, chosen in
`New game`, with one engine process at a time, stored in saves and shown everywhere the opponent
is named, shipped in the package under its licence, fully offline.

**Non-Goals:** Maia-2 (PyTorch-only) and Maia-3 (AGPL-3.0); any engine help in a Lichess game;
changing the Lichess flow, the puzzles or the analysis itself; a second engine process; any
network use beyond the existing Lichess and enabled rmfakecloud paths; code changes in this
change (plan only — the Containerfile edit exists only as task 1.1).

## Decisions

1. **Maia is a third choice in `New game`, not a sub-choice under Stockfish.** The choice row
   becomes three buttons of 400 × 140 px at y 236 (`Stockfish`, `Maia`, `Lichess`); the panel
   area y 416–1076 and everything below are untouched, so nothing moves for existing users.
   Maia is a different engine with its own level scale, so it is not a Stockfish strength; a
   top-level choice keeps the `menu-navigation` rule of fixed slots. The `Maia` panel holds
   `White`/`Black`/`Random`, the five shipped levels `1100`, `1300`, `1500`, `1700`, `1900` as five
   buttons of 236 × 140 px in one row (1260 px panel width, touch targets ≥ 140 px high), the
   line `Maia plays like a person of that strength.` and `Start`, mirroring the Stockfish
   panel's layout. Only these five weights ship (about 6.4 MB total; each level is exactly its
   own net).
2. **Two engine binaries, at most one process.** Play against Maia runs lc0; analysis, hints,
   puzzles and the analysis of archived Maia games keep Stockfish (the analysis spec's strict
   `info` parsing is Stockfish-shaped; Maia never analyses). One process at a time, as today:
   the reMarkable 1 has 256 MB RAM, and switching engines is needed anyway for the analysis of
   a Maia game. lc0 is started when a Maia game is started or continued (including after a
   crash), and stopped when that game ends, is replaced, or a Stockfish game/analysis starts;
   Stockfish is stopped symmetrically. Switching = stop one, start the other; the engine spec's
   "one engine at a time" scenarios cover both directions.
3. **The wrapper gains an engine kind.** `Engine` takes a kind (`Stockfish` | `Lc0`). For lc0:
   `setoption name NNCacheSize value 0` and `setoption name Threads value 1` at every start
   (16 MB instead of 105 MB RSS on the smallest tablet); no `UCI_LimitStrength`, `UCI_Elo` or
   `Skill Level` ever; the level by `setoption name WeightsFile value <package>/weights/maia-<level>.pb.gz`
   followed by `ucinewgame` + `isready` (a hot swap works without a restart); moves with
   `go nodes 1` (Maia's recommended no-search mode; deterministic); the same 20 s hang timeout
   and crash recovery as Stockfish, with the status text `Maia stopped.` and the same
   `Restart engine` button. A missing weight file (no `isready`, or exit) is a failure, not a
   panic. All engine output stays untrusted: lc0's `error Unknown option` lines are dropped by
   the existing reader. Tests get a fake lc0 via `PAPERCHESS_LC0_ENGINE`/`_ARG`, like
   `PAPERCHESS_ENGINE`; no network at test time.
4. **Saves and display.** The save gains `opponent`: `"stockfish"` (default when absent, so old
   saves load unchanged) or `"maia"`, with `strength` holding the Maia level. The file version
   stays; an unknown `opponent` value is a damaged save, but a Maia level that is not shipped
   (for example `1200` in a hand-edited file) maps to the nearest shipped level, ties to the
   higher one (`1200` → `1300`), exactly like the existing old-level migration — never damaged,
   never a panic. The opponent prints as `Maia · 1500` in
   Continue, `Maia 1500` in the player bars/avatar, `Maia · 1500 · …` in Recent games, and
   `[Black "Maia 1500"]` in PGN/PDF. A crash-restart continues the same level.
5. **Lichess guard.** The existing `lichess_open()` guard (no engine while a Lichess game or seek
   is open) is applied to both kinds unchanged, with a test that a saved Maia game starts no lc0
   while Lichess is open.
6. **Packaging.** Pin by sha256 in `scripts/package.sh`: lc0 `v0.32.1`, the `lczero-common`
   submodule commit (clone with `--recurse-submodules`), the wrap sources (eigen 3.4.0, abseil
   20240722.0, zlib 1.2.11, wrapdb) and the five shipped weights (`maia-1100`, `maia-1300`,
   `maia-1500`, `maia-1700`, `maia-1900`) from CSSLab/maia-chess `v1.0`. Downloads
   go once into `build/cache/`; the zlib download stays sha256-pinned like the Stockfish net —
   pinning is what makes the plain-http fetch acceptable, and vendoring would add repo files for
   no safety gain. Static cross-build as measured (eigen backend, the flags in the packaging
   delta). Ship `lc0/lc0`, `lc0/Copying.txt`, `lc0/SOURCE`, the five `weights/maia-*.pb.gz`,
   `weights/SOURCE`; extend `package-test.sh` with the same static/architecture checks as
   Stockfish plus size and sha256 checks for lc0 and the five weights. Growth: ~9.2 MB (armv7:
   lc0 2.77 MB + weights ~6.4 MB) / ~10.7 MB (aarch64: lc0 4.28 MB + ~6.4 MB). The Containerfile
   gains `python3 meson ninja-build` (task 1.1, first; the board member must rebuild the image
   before the build tasks).
7. **Licences.** lc0 is GPL-3.0-or-later (its §7 CUDA extra permission is irrelevant here — the
   eigen backend is used); the Maia-1 weights are GPL-3.0; both are compatible with the app's
   GPL-3.0. `THIRD_PARTY.md` and `README.md` name origin and licence. No code from
   `pengster02/remarkable-lichess`.

## Risks / Trade-offs

- **Tablet speed and RAM are unverified** (all PAPER-96 numbers are native x86). `NNCacheSize 0`
  trades a little speed for 16 MB RSS; the manual checks measure start, move latency and RSS on
  the rM1/rM2/Paper Pro before merge.
- **Deterministic play** (`go nodes 1`) means Maia repeats moves in identical positions; that is
  the intended human-like-but-fixed behaviour, noted in the README.
- **Package growth ~9–11 MB per CPU** for the five shipped levels; the other four Maia nets stay
  unshipped, and a save naming one maps to the nearest shipped level (decision 4).
- **The image rebuild is a hard prerequisite** for the build tasks; task 1.1 is first and says so.
