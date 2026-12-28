# Plan summary — offline-mvp

Planning artifacts for the offline MVP (Stockfish + touch + Chessnut Air on the reMarkable 2).
No code. Files: `proposal.md`, `design.md`, `specs/*/spec.md` (7 capabilities), `tasks.md`
(8 sections, 34 tasks). `design.md` holds the full decision write-ups; this is the index.

## Decisions (one line each: reason + source)

1. **Rules crate: `shakmaty` 0.31.0** — covers every rule we need (castling, en passant,
   promotion, checkmate, stalemate, insufficient material, FEN/SAN, `halfmoves()`) and its
   GPL-3.0-or-later licence fits this GPL-3.0 repo; `cozy-chess` (MIT, last release
   2024-04-05) is the documented fallback. Source:
   `https://crates.io/api/v1/crates/shakmaty` and `.../cozy-chess`, docs.rs `Position` trait
   (2026-12-28).
2. **Repetition and 50-move tracked by the app**, not the crate — `shakmaty` provides
   `zobrist_hash()` and `halfmoves()` but no repetition counter; the app keeps the hash list
   (threefold) and reads `halfmoves() >= 100` (50-move). Source: docs.rs `shakmaty 0.31.0`
   `Position` (no repetition method).
3. **Stockfish 19 (`sf_19`) cross-compiled with `ARCH=armv7`** — the release has no Linux
   armv7 asset (only android-armv7-neon, which needs Bionic), so `make build
   ARCH=armv7 CXX=arm-linux-gnueabihf-g++`; `armv7-neon` only after a `/proc/cpuinfo` check.
   Source: `https://api.github.com/repos/official-stockfish/Stockfish/releases/latest`,
   `src/Makefile` of tag `sf_19`, `.dark-factory/Containerfile`.
4. **One NNUE net, embedded at build time** — SF19 retired the secondary net; the single net
   `nn-1a298aa575a0.nnue` (~94 MiB) is `INCBIN`-ed by `src/nnue/network.cpp`, so the package
   ships only the binary. Source: `sf_19` release notes, `src/evaluate.h`,
   `https://api.github.com/repos/official-stockfish/networks/contents/nn-1a298aa575a0.nnue`
   (98,511,183 bytes).
5. **Engine memory set explicitly: `Hash` 16, `Threads` 1** — defaults are the same today but
   an explicit set survives future default changes on a 1 GB tablet. Source: `src/engine.cpp`
   of `sf_19`.
6. **Strength via `Skill Level` with five labels (Gentle 2, Easy 6, Normal 11, Strong 16,
   Max 20)** — the option exists (0–20) and Elo mapping (1320–3190) is internal; five labels
   are enough for an MVP. Source: `src/engine.cpp`, `src/search.h` (`struct Skill`) of `sf_19`.
7. **Engine watchdog + restart** — SF19 self-exits on invalid input ("info string CRITICAL
   ERROR"), so the app validates moves with `shakmaty` before sending, kills a hung engine
   after 20 s and restarts on tap. Source: `sf_19` release notes.
8. **Ship Stockfish under GPL-3.0 with a source offer** — neither Toltec nor Vellum packages
   Stockfish for the rM2 (only `chessmarkable`, a QTFB app), so we build and ship it with the
   licence text and `stockfish/SOURCE`. Source: listings of `toltec-dev/toltec` `package/`
   and `vellum-dev/vellum` `packages/` (2026-12-28); GPLv3 §6.
9. **AppLoad protocol implemented fresh in our crate with `libc`** — no crates.io crate
   implements it and `std` has no `SOCK_SEQPACKET`; the framing is AppLoad's own (8-byte
   header + contents as sequ packets, system types −1/−2/−3, backend argv[1] = socket path).
   Source: `github.com/asivery/rm-appload` (GPL-3.0) `src/protocol.h`, `src/management.cpp`,
   `src/library.cpp`, rust-backend example. We do not copy its code.
10. **`backend/entry` is a `/bin/sh` wrapper that restores the `gadget` USB role** at start
    and after the backend exits for any reason (panic, kill, close); the backend itself also
    writes `gadget` on board disconnect. Source: `docs/chessnut-air.md` (role file path,
    restart resets to gadget), `AGENTS.md` rule.
11. **Board move recognition = stable-position diff state machine** — stable = identical
    position in 3 consecutive reports (~300 ms at 10/s); the cumulative diff against the last
    *accepted* position is matched to a legal move (simple, capture either order, castle
    either piece first, en passant); unexplained positions never change the game. Source:
    `docs/chessnut-air.md` (report format `01`, 32 bytes, h8…a1, one missed-rook reading).
12. **Board promotion: piece placed down decides; pawn left on the last rank → queen** with
    an on-screen way to change it — blocking the game on a missing piece is worse than a
    reversible default. Source: design decision (reversible; flagged as open question 3).
13. **Screen layout at 1404×1872**: ~90 px status line, 1404×1404 board (175.5 px squares),
    ≥120×100 px button row, scrollable ~230 px move list; only changed areas redrawn after a
    move. Source: `AGENTS.md` resolution; refresh-mode mechanism is unverified (below).
14. **Exact user-facing texts fixed in the specs** (waiting, engine crashed, board
    disconnected, board differs, all game-over texts, damaged save, button labels) so tests
    and the tablet build assert the same strings. Source: spec deltas
    `game-screen`, `chess-game`, `saved-game`, `chessnut-air`.

## "(unverified)" items and what settles them

| Item | Settled by |
| --- | --- |
| Whether the rM2 CPU has NEON (decides `ARCH=armv7` vs `armv7-neon`) | Task 8.1 `Manual:` `/proc/cpuinfo` |
| Whether the sandbox-built Stockfish binary starts on the tablet's older glibc | Task 8.3 `Manual:`; fallback build in `ghcr.io/toltec-dev/rust:v4.0` (task 7.4) |
| Stockfish binary size / memory on the 1 GB tablet | Tasks 8.3–8.4 `Manual:` |
| Whether AppLoad's backend may write the sysfs role file (probe ran as root) | Task 8.10 `Manual:` |
| LED byte/bit order on the board (`0a 08` + 8 bytes) | Task 6.1 decode/encode test + Task 8.5 `Manual:` light-a2-only check |
| Partial-refresh mechanism exposed by AppLoad/xovi (chessmarkable uses QTFB env vars) | Task 8.11 `Manual:` ghosting/refresh check |
| What the tablet does when it sleeps with the board connected | Task 8.9 `Manual:` |

## Open questions for the board member (none blocks the plan)

1. **Strength list** — five levels (Gentle 2, Easy 6, Normal 11, Strong 16, Max 20) or a
   different count/labels? Recommendation: keep five; reversible, engine mapping settled.
2. **Release build path** — if the sandbox-built Stockfish binary does not start on the
   tablet (8.3), rebuild releases in `ghcr.io/toltec-dev/rust:v4.0` (the image Vellum's
   chessmarkable uses)? Recommendation: yes; task 7.4 checks the image carries a C++
   cross-compiler.
3. **Promotion default** — pawn left on the last rank becomes a queen with an on-screen way
   to change it, rather than blocking until a piece is placed? Recommendation: queen default.

## Validation

```
$ openspec validate offline-mvp --strict
Change 'offline-mvp' is valid
```
